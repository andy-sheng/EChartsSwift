// Ported from echarts/src/chart/line/LineView.ts — keep in sync with upstream
//!
//! FIXME step not support polar

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::f64::consts::PI;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str, Value};
use zrender::core::jsMath::{max as mathMax, round as mathRound};
use zrender::core::platform::log;
use zrender::graphic::shape::{FlatPoints, RectShape};
use zrender::graphic::{Group, Path, ZRText};
use zrender::tool::color::lerp;
use zrender::{El, ElementAnimateConfig};

use super::helper::{getStackedOnPoint, isPointIllegal, prepareDataCoordInfo, CoordInfo};
use super::lineAnimationDiff::lineAnimationDiff;
use super::poly::{getPointOn, ECPolygonShape, ECPolylineShape};
use crate::animation::basicTransition::{initProps, updateProps};
use crate::chart::helper::createClipPathFromCoordSys::{createGridClipPath, createPolarClipPath, ClipDone, ClipDuring};
use crate::chart::helper::labelHelper::{getDefaultInterpolatedLabel, getDefaultLabel};
use crate::chart::helper::{Symbol, SymbolDraw, SymbolDrawUpdateOpt, SymbolOpts};
use crate::coord::axisHelper::getTickValueOutermost;
use crate::coord::cartesian::Cartesian2D;
use crate::coord::polar::Polar;
use crate::coord::{downcast, Axis, CoordinateSystem, CoordinateSystemClipArea};
use crate::core::Api;
use crate::data::SeriesData;
use crate::label::labelStyle::{
    getLabelStatesModels, labelInner, seriesLabelFetcher, setInterpolatedLabelText, setLabelStyle, DefaultText,
    SetLabelStyleOpt, TextCommonParams,
};
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};
use crate::util::format::convertToColorString;
use crate::util::innerStore::getECData;
use crate::util::model::{
    getOrdinalDims, initExtentForUnion, interpolateRawValues, queryDataIndex, unionExtentFromNumber,
};
use crate::util::states::{setStatesFlag, setStatesStylesFromModel, toggleHoverEmphasis, SPECIAL_STATES};
use crate::util::types::getECElement;
use crate::util::vendor::float32;
use crate::view::{View, ViewHooks};

/// upstream: `SymbolExtended`
#[derive(Default)]
struct SymbolExtended {
    __temp: Cell<bool>,
}

fn isTemp(el: &El) -> bool {
    el.tryInner::<SymbolExtended>().is_some_and(|symbol| symbol.__temp.get())
}

#[derive(Clone)]
struct ColorStop {
    offset: f64,
    coord: f64,
    color: Str,
}

fn xyExtentFromPoints(points: &[f64]) -> [[f64; 2]; 2] {
    let mut xExtent = initExtentForUnion();
    let mut yExtent = initExtentForUnion();

    for point in points.chunks_exact(2) {
        if !isPointIllegal(point[0], point[1]) {
            unionExtentFromNumber(&mut xExtent, point[0]);
            unionExtentFromNumber(&mut yExtent, point[1]);
        }
    }
    [xExtent, yExtent]
}

fn getBoundingDiff(points1: &[f64], points2: &[f64]) -> f64 {
    let [xExtent1, yExtent1] = xyExtentFromPoints(points1);
    let [xExtent2, yExtent2] = xyExtentFromPoints(points2);

    // Get a max value from each corner of two boundings.
    [
        (xExtent1[0] - xExtent2[0]).abs(),
        (yExtent1[0] - yExtent2[0]).abs(),
        (xExtent1[1] - xExtent2[1]).abs(),
        (yExtent1[1] - yExtent2[1]).abs(),
    ]
    .into_iter()
    .fold(f64::NEG_INFINITY, mathMax)
}

fn getSmooth(smooth: &Value) -> f64 {
    smooth.as_f64().unwrap_or(if smooth.truthy() { 0.5 } else { 0.0 })
}

fn getStackedOnPoints(coordSys: &dyn CoordinateSystem, data: &SeriesData, dataCoordInfo: &CoordInfo) -> FlatPoints {
    if dataCoordInfo.valueDim.is_none() {
        return FlatPoints::default();
    }
    Rc::new((0..data.count()).flat_map(|idx| getStackedOnPoint(dataCoordInfo, coordSys, data, idx).map(float32)).collect())
}

/// Filter the null data and extend data for step considering `stepTurnAt`
///
/// @param points data to convert, that may containing null
/// @param basePoints base data to reference, used only for areaStyle points
/// @param coordSys coordinate system
/// @param stepTurnAt 'start' | 'end' | 'middle' | true
/// @param connectNulls whether to connect nulls
/// @returns converted point positions
fn turnPointsIntoStep(
    points: &[f64], basePoints: Option<&[f64]>, coordSys: &dyn CoordinateSystem, stepTurnAt: &Value, connectNulls: bool,
) -> FlatPoints {
    let baseAxis = coordSys.getBaseAxis();
    let baseIndex = if baseAxis.is_none_or(|baseAxis| baseAxis.dim == "x" || baseAxis.dim == "radius") { 0 } else { 1 };

    let mut stepPoints = Vec::with_capacity(points.len() * 2);
    let mut push = |point: [f64; 2]| stepPoints.extend(point);
    let mut points: Vec<[f64; 2]> = points.chunks_exact(2).map(|point| [point[0], point[1]]).collect();
    if connectNulls {
        // For areaStyle of stepped lines, `stackedOnPoints` should be
        // filtered the same as `points` so that the base axis values
        // should stay the same as the lines above. See #20021
        match basePoints {
            Some(reference) => {
                let mut reference = reference.chunks_exact(2);
                points.retain(|_| reference.next().is_some_and(|point| !isPointIllegal(point[0], point[1])));
            }
            None => points.retain(|point| !isPointIllegal(point[0], point[1])),
        }
    }
    // A point with the coordinate on the base axis of the first one, and the other of the second one
    let corner = |base: [f64; 2], other: [f64; 2]| {
        let mut stepPt = other;
        stepPt[baseIndex] = base[baseIndex];
        stepPt
    };
    for pair in points.windows(2) {
        let [pt, nextPt] = [pair[0], pair[1]];
        push(pt);

        match stepTurnAt.as_str() {
            Some("end") => push(corner(nextPt, pt)),
            Some("middle") => {
                let middle = [(pt[baseIndex] + nextPt[baseIndex]) / 2.0; 2];
                push(corner(middle, pt));
                push(corner(middle, nextPt));
            }
            // default is start
            _ => push(corner(pt, nextPt)),
        }
    }
    // Last points
    push(points.last().copied().unwrap_or([f64::NAN; 2]));
    Rc::new(stepPoints)
}

/// Clip color stops to edge. Avoid creating too large gradients.
/// Which may lead to blurry when GPU acceleration is enabled. See #15680
///
/// The stops has been sorted from small to large.
fn clipColorStops(colorStops: &[ColorStop], maxSize: f64) -> Vec<ColorStop> {
    let mut newColorStops = Vec::new();
    // coord will always < 0 in prevOutOfRangeColorStop.
    let mut prevOutOfRangeColorStop: Option<&ColorStop> = None;
    let mut prevInRangeColorStop: Option<&ColorStop> = None;

    fn lerpStop(stop0: &ColorStop, stop1: &ColorStop, clippedCoord: f64) -> ColorStop {
        let coord0 = stop0.coord;
        let p = (clippedCoord - coord0) / (stop1.coord - coord0);
        let color = lerp(p, &[&stop0.color, &stop1.color]).unwrap_or_default();
        ColorStop { coord: clippedCoord, color: color.into(), offset: 0.0 }
    }

    for stop in colorStops {
        let coord = stop.coord;
        if coord < 0.0 {
            prevOutOfRangeColorStop = Some(stop);
        } else if coord > maxSize {
            if let Some(prevInRangeColorStop) = prevInRangeColorStop {
                newColorStops.push(lerpStop(prevInRangeColorStop, stop, maxSize));
            } else if let Some(prevOutOfRangeColorStop) = prevOutOfRangeColorStop {
                // If there are two stops and coord range is between these two stops
                newColorStops.push(lerpStop(prevOutOfRangeColorStop, stop, 0.0));
                newColorStops.push(lerpStop(prevOutOfRangeColorStop, stop, maxSize));
            }
            // All following stop will be out of range. So just ignore them.
            break;
        } else {
            // Reset
            if let Some(prevOutOfRangeColorStop) = prevOutOfRangeColorStop.take() {
                newColorStops.push(lerpStop(prevOutOfRangeColorStop, stop, 0.0));
            }
            newColorStops.push(stop.clone());
            prevInRangeColorStop = Some(stop);
        }
    }
    newColorStops
}

fn getVisualGradient(data: &SeriesData, coordSys: &dyn CoordinateSystem, api: &Api) -> Value {
    let visualMetaList = data.getVisual("visualMeta");
    let visualMetaList = visualMetaList.as_array().unwrap_or(&[]);
    if visualMetaList.is_empty() || data.count() == 0 {
        // When data.count() is 0, gradient range can not be calculated.
        return Value::Undefined;
    }

    // Visual map on line style is only supported on cartesian2d.
    if coordSys.type_() != "cartesian2d" {
        return Value::Undefined;
    }

    // Visual map on line style only support x or y dimension.
    let found = visualMetaList.iter().rev().find_map(|visualMeta| {
        let dimension = visualMeta.get("dimension");
        let dimInfo = match dimension {
            Value::Str(dimension) => data.getDimensionInfo(dimension),
            _ => data.getDimensionInfo(dimension.as_f64()? as usize),
        }?;
        let coordDim = dimInfo.coordDim.clone()?;
        // Can only be x or y
        (coordDim == "x" || coordDim == "y").then_some((visualMeta, coordDim))
    });
    let Some((visualMeta, coordDim)) = found else { return Value::Undefined };

    // If the area to be rendered is bigger than area defined by LinearGradient,
    // the canvas spec prescribes that the color of the first stop and the last
    // stop should be used. But if two stops are added at offset 0, in effect
    // browsers use the color of the second stop to render area outside
    // LinearGradient. So we can only infinitesimally extend area defined in
    // LinearGradient to render `outerColors`.

    let Some(axis) = coordSys.getAxis(&coordDim) else { return Value::Undefined };

    // dataToCoord mapping may not be linear, but must be monotonic.
    let mut colorStops: Vec<ColorStop> = visualMeta.get("stops").as_array().unwrap_or(&[]).iter().map(|stop| {
        // offset will be calculated later.
        ColorStop {
            offset: 0.0,
            coord: axis.toGlobalCoord(axis.dataToCoord(stop.get("value").clone(), false)),
            color: convertToColorString(stop.get("color"), None),
        }
    }).collect();
    let mut outerColors = [0, 1].map(|i| visualMeta.get("outerColors").at(i).clone());

    if colorStops.first().zip(colorStops.last()).is_some_and(|(first, last)| first.coord > last.coord) {
        colorStops.reverse();
        outerColors.reverse();
    }
    let mut colorStopsInRange =
        clipColorStops(&colorStops, if coordDim == "x" { api.getWidth() } else { api.getHeight() });
    let [Some(first), Some(last)] = [colorStopsInRange.first(), colorStopsInRange.last()].map(Option::<&ColorStop>::cloned)
    else {
        let [Some(first), Some(last)] = [colorStops.first(), colorStops.last()] else { return Value::Undefined };
        // All stops are out of range. All will be the same color.
        let [outer, stop] = if first.coord < 0.0 { [&outerColors[1], &last.color.clone().into()] } else { [&outerColors[0], &first.color.clone().into()] };
        return outer.clone().or_falsy(stop.clone());
    };

    let tinyExtent = 10.0; // Arbitrary value: 10px
    let minCoord = first.coord - tinyExtent;
    let maxCoord = last.coord + tinyExtent;
    let coordSpan = maxCoord - minCoord;

    if coordSpan < 1e-3 {
        return "transparent".into();
    }

    for stop in &mut colorStopsInRange {
        stop.offset = (stop.coord - minCoord) / coordSpan;
    }
    let outerStop = |offset: f64, color: Value| Value::from(obj! { offset: offset, color: color });
    let offsetOf = |stop: &ColorStop| (stop.coord - minCoord) / coordSpan;
    let mut stops = vec![outerStop(offsetOf(&first), outerColors[0].clone().or_falsy("transparent"))];
    let stopObject = |stop: ColorStop| obj! { coord: stop.coord, color: stop.color, offset: stop.offset }.into();
    stops.extend(colorStopsInRange.into_iter().map(stopObject));
    stops.push(outerStop(offsetOf(&last), outerColors[1].clone().or_falsy("transparent")));

    let mut gradient = obj! { type: "linear", x: 0.0, y: 0.0, x2: 0.0, y2: 0.0, colorStops: stops, global: true };
    let isX = coordDim == "x";
    gradient.set(if isX { "x" } else { "y" }, minCoord);
    gradient.set(if isX { "x2" } else { "y2" }, maxCoord);

    gradient.into()
}

type IsIgnore = Rc<dyn Fn(usize) -> bool>;

fn getIsIgnoreFunc(seriesModel: &SeriesModel, data: &Rc<SeriesData>, coordSys: &dyn CoordinateSystem) -> Option<IsIgnore> {
    let showAllSymbol = seriesModel.get("showAllSymbol");
    let isAuto = showAllSymbol.is("auto");

    if showAllSymbol.truthy() && !isAuto {
        return None;
    }

    let categoryAxis = coordSys.getAxesByScale("ordinal").into_iter().next()?;

    // Note that category label interval strategy might bring some weird effect
    // in some scenario: users may wonder why some of the symbols are not
    // displayed. So we show all symbols as possible as we can.
    if isAuto
        // Simplify the logic, do not determine label overlap here.
        && canShowAllSymbolForCategory(&categoryAxis, data)
    {
        return None;
    }

    // Otherwise follow the label interval strategy on category axis.
    let categoryDataDim = data.mapDimension(&categoryAxis.dim)?;
    let labelMap: HashSet<u64> = (categoryAxis.getViewLabels(None).iter())
        .filter(|labelItem| !labelItem.tick.offInterval)
        .map(|labelItem| getTickValueOutermost(&categoryAxis.scale, &labelItem.tick).to_bits())
        .collect();

    let data = Rc::downgrade(data);
    Some(Rc::new(move |dataIndex| {
        data.upgrade().is_some_and(|data| !labelMap.contains(&data.get(&categoryDataDim, dataIndex).to_bits()))
    }))
}

fn canShowAllSymbolForCategory(categoryAxis: &Axis, data: &SeriesData) -> bool {
    // In most cases, line is monotonous on category axis, and the label size
    // is close with each other. So we check the symbol size and some of the
    // label size alone with the category axis to estimate whether all symbol
    // can be shown without overlap.
    let axisExtent = categoryAxis.getExtent();
    let count = categoryAxis.scale.ordinal().map_or(0.0, |scale| scale.count());
    let mut availSize = (axisExtent[1] - axisExtent[0]).abs() / count;
    if availSize.is_nan() {
        availSize = 0.0; // 0/0 is NaN.
    }

    // Sampling some points, max 5.
    let dataLen = data.count();
    let step = mathMax(1.0, mathRound(dataLen as f64 / 5.0)) as usize;
    // Only for cartesian, where `isHorizontal` exists.
    let sizeIndex = if categoryAxis.isHorizontal() { 1 } else { 0 };
    !(0..dataLen).step_by(step).any(|dataIndex| {
        Symbol::getSymbolSize(data, dataIndex)[sizeIndex]
            // Empirical number
            * 1.5 > availSize
    })
}

fn getLastIndexNotNull(points: &[f64]) -> Option<usize> {
    points.chunks_exact(2).rposition(|point| !isPointIllegal(point[0], point[1]))
}

fn getPointAtIndex(points: &[f64], idx: usize) -> [f64; 2] {
    [idx * 2, idx * 2 + 1].map(|i| points.get(i).copied().unwrap_or(f64::NAN))
}

struct IndexRange {
    /// The second one is `None` if there is no point behind `xOrY`. (-1 in upstream)
    range: (usize, Option<usize>),
    t: f64,
}

fn getIndexRange(points: &[f64], xOrY: f64, isDimX: bool) -> IndexRange {
    let dimIdx = if isDimX { 0 } else { 1 };
    let mut a = f64::NAN;
    let mut b = f64::NAN;
    let mut prevIndex = 0;
    let mut nextIndex = None;
    for (i, point) in points.chunks_exact(2).enumerate() {
        b = point[dimIdx];
        if isPointIllegal(b, point[1 - dimIdx]) {
            continue;
        }
        if i == 0 {
            a = b;
            continue;
        }
        if a <= xOrY && b >= xOrY || a >= xOrY && b <= xOrY {
            nextIndex = Some(i);
            break;
        }

        prevIndex = i;
        a = b;
    }

    IndexRange { range: (prevIndex, nextIndex), t: (xOrY - a) / (b - a) }
}

fn anyStateShowEndLabel(seriesModel: &SeriesModel) -> bool {
    seriesModel.get(["endLabel", "show"]).truthy()
        || SPECIAL_STATES.iter().any(|state| seriesModel.get([state, "endLabel", "show"]).truthy())
}

#[derive(Default)]
struct EndLabelAnimationRecord {
    lastFrameIndex: Cell<usize>,
    original: Cell<Option<[f64; 2]>>,
}

fn setPosition(el: &El, x: f64, y: f64) {
    el.attr(&obj! { x: x, y: y });
}

fn getEndLabelStateSpecified(endLabelModel: &Model, coordSys: &dyn CoordinateSystem) -> [Object; 4] {
    let baseAxis = coordSys.getBaseAxis();
    let isHorizontal = baseAxis.as_ref().is_some_and(|baseAxis| baseAxis.isHorizontal());
    let isBaseInversed = baseAxis.is_some_and(|baseAxis| baseAxis.inverse.get());
    let align = if !isHorizontal {
        "center"
    } else if isBaseInversed {
        "right"
    } else {
        "left"
    };
    let verticalAlign = if isHorizontal {
        "middle"
    } else if isBaseInversed {
        "top"
    } else {
        "bottom"
    };

    let normal = obj! {
        align: endLabelModel.get("align").or_falsy(align),
        verticalAlign: endLabelModel.get("verticalAlign").or_falsy(verticalAlign)
    };
    [normal, Object::new(), Object::new(), Object::new()]
}

/// The members of upstream's `LineView`
#[derive(Default)]
struct Members {
    _symbolDraw: SymbolDraw,

    _lineGroup: RefCell<Option<El>>,
    _coordSys: RefCell<Option<Rc<dyn CoordinateSystem>>>,

    _endLabel: RefCell<Option<El>>,

    _polyline: RefCell<Option<El>>,
    _polygon: RefCell<Option<El>>,

    _stackedOnPoints: RefCell<Option<FlatPoints>>,
    _points: RefCell<FlatPoints>,

    _step: RefCell<Value>,
    _valueOrigin: RefCell<Value>,

    _clipShapeForSymbol: Cell<Option<CoordinateSystemClipArea>>,

    _data: RefCell<Option<Rc<SeriesData>>>,
}

#[derive(Default)]
pub struct LineView(Rc<Members>);

impl Members {
    fn lineGroup(&self) -> El {
        self._lineGroup.borrow_mut().get_or_insert_with(Group::new).clone()
    }

    fn createLineClipPath(
        self: &Rc<Self>, coordSys: &Rc<dyn CoordinateSystem>, hasAnimation: bool, seriesModel: &Rc<SeriesModel>,
    ) -> Option<El> {
        if let Some(polar) = downcast::<Polar>(coordSys.clone()) {
            if seriesModel.get(["endLabel", "show"]).truthy() {
                log("endLabel is not supported for lines in polar systems.");
            }
            return Some(createPolarClipPath(&polar, hasAnimation, seriesModel));
        }
        let coordSys = downcast::<Cartesian2D>(coordSys.clone())?;
        let endLabelModel = seriesModel.getModel("endLabel");
        let valueAnimation = endLabelModel.get("valueAnimation").truthy();
        let data = seriesModel.getData();

        let labelAnimationRecord = Rc::new(EndLabelAnimationRecord::default());

        let during = anyStateShowEndLabel(seriesModel).then(|| -> ClipDuring {
            let lineView = Rc::downgrade(self);
            let labelAnimationRecord = labelAnimationRecord.clone();
            let coordSys = coordSys.clone();
            Rc::new(move |percent, clipRect| {
                if let Some(lineView) = lineView.upgrade() {
                    lineView._endLabelOnDuring(
                        percent,
                        clipRect,
                        &data,
                        &labelAnimationRecord,
                        valueAnimation,
                        &endLabelModel,
                        &*coordSys,
                    );
                }
            })
        });

        let isHorizontal = coordSys.getBaseAxis().is_some_and(|baseAxis| baseAxis.isHorizontal());
        let done: ClipDone = {
            let lineView = Rc::downgrade(self);
            Rc::new(move || {
                let endLabel = lineView.upgrade().and_then(|lineView| lineView._endLabel.borrow().clone());
                if let (Some(endLabel), true, Some([x, y])) = (endLabel, hasAnimation, labelAnimationRecord.original.get()) {
                    setPosition(&endLabel, x, y);
                }
            })
        };
        let clipPath = createGridClipPath(&coordSys, hasAnimation, seriesModel, Some(done), during.clone());
        // Expand clip shape to avoid clipping when line value exceeds axis
        if !seriesModel.getShallowIgnoreParent("clip", true).truthy() {
            if let Some(mut rectShape) = clipPath.shapeMut::<RectShape>() {
                let expandSize = mathMax(rectShape.width, rectShape.height);
                if isHorizontal {
                    rectShape.y -= expandSize;
                    rectShape.height += expandSize * 2.0;
                } else {
                    rectShape.x -= expandSize;
                    rectShape.width += expandSize * 2.0;
                }
            }
        }

        // Set to the final frame. To make sure label layout is right.
        if let Some(during) = during {
            during(1.0, &clipPath);
        }
        Some(clipPath)
    }

    /// `_changePolyState` bound to the view
    fn changePolyState(self: &Rc<Self>) -> Rc<dyn Fn(&El, &'static str)> {
        let lineView = Rc::downgrade(self);
        Rc::new(move |_, toState| {
            if let Some(lineView) = lineView.upgrade() {
                lineView._changePolyState(toState);
            }
        })
    }

    fn _changePolyState(&self, toState: &'static str) {
        for el in [&self._polyline, &self._polygon].iter().filter_map(|el| el.borrow().clone()) {
            setStatesFlag(&el, toState);
        }
    }

    fn _newPolyline(&self, points: &FlatPoints) -> El {
        let lineGroup = self.lineGroup();
        // Remove previous created polyline
        if let Some(polyline) = &*self._polyline.borrow() {
            lineGroup.remove(polyline);
        }

        let polyline = Path::new(ECPolylineShape { points: points.clone(), ..Default::default() });
        polyline.asPath().unwrap().segmentIgnoreThreshold.set(2.0);
        polyline.z2.set(10.0);

        lineGroup.add(&polyline);

        *self._polyline.borrow_mut() = Some(polyline.clone());

        polyline
    }

    fn _newPolygon(&self, points: &FlatPoints, stackedOnPoints: &FlatPoints) -> El {
        let lineGroup = self.lineGroup();
        // Remove previous created polygon
        if let Some(polygon) = &*self._polygon.borrow() {
            lineGroup.remove(polygon);
        }

        let polygon = Path::new(ECPolygonShape {
            points: points.clone(),
            stackedOnPoints: stackedOnPoints.clone(),
            ..Default::default()
        });
        polygon.asPath().unwrap().segmentIgnoreThreshold.set(2.0);

        lineGroup.add(&polygon);

        *self._polygon.borrow_mut() = Some(polygon.clone());
        polygon
    }

    fn removePolygon(&self) {
        if let Some(polygon) = self._polygon.borrow_mut().take() {
            self.lineGroup().remove(&polygon);
        }
    }

    fn _initSymbolLabelAnimation(
        &self, data: &SeriesData, coordSys: &Rc<dyn CoordinateSystem>, clipShape: Option<CoordinateSystemClipArea>,
    ) {
        let Some(baseAxis) = coordSys.getBaseAxis() else { return };
        let isAxisInverse = baseAxis.inverse.get();
        let polar = downcast::<Polar>(coordSys.clone());
        let isHorizontalOrRadial = if polar.is_some() { baseAxis.dim == "angle" } else { baseAxis.isHorizontal() };

        let Some(seriesModel) = data.hostModel.upgrade() else { return };
        let seriesDuration = match seriesModel.get("animationDuration") {
            Value::Func(seriesDuration) => (seriesDuration.0)(&[Value::Null]),
            seriesDuration => seriesDuration,
        }
        .to_number();
        let seriesDelay = seriesModel.get("animationDelay").or_falsy(0.0);
        let seriesDelayValue = match &seriesDelay {
            Value::Func(seriesDelay) => (seriesDelay.0)(&[Value::Null]),
            seriesDelay => seriesDelay.clone(),
        }
        .to_number();

        data.eachItemGraphicEl(|el, idx| {
            let [symbolX, symbolY] = [el.tf().x, el.tf().y];
            let [mut start, mut end, mut current] = [f64::NAN; 3];
            match clipShape {
                Some(CoordinateSystemClipArea::Polar(polarClip)) => {
                    let coord = polar.as_ref().map_or([f64::NAN; 2], |polar| polar.pointToCoord([symbolX, symbolY]));
                    if isHorizontalOrRadial {
                        start = polarClip.startAngle;
                        end = polarClip.endAngle;
                        current = -coord[1] / 180.0 * PI;
                    } else {
                        start = polarClip.r0;
                        end = polarClip.r;
                        current = coord[0];
                    }
                }
                Some(CoordinateSystemClipArea::Rect(gridClip)) => {
                    if isHorizontalOrRadial {
                        start = gridClip.x;
                        end = gridClip.x + gridClip.width;
                        current = symbolX;
                    } else {
                        start = gridClip.y + gridClip.height;
                        end = gridClip.y;
                        current = symbolY;
                    }
                }
                None => {}
            }
            // (Both ends are undefined without a clip shape.)
            let mut ratio = if clipShape.is_none() || end == start { 0.0 } else { (current - start) / (end - start) };
            if isAxisInverse {
                ratio = 1.0 - ratio;
            }

            let delay = match &seriesDelay {
                Value::Func(seriesDelay) => (seriesDelay.0)(&[(idx as f64).into()]).to_number(),
                _ => (seriesDuration * ratio) + seriesDelayValue,
            };

            let symbolPath = Symbol::getSymbolPath(el);
            let text = symbolPath.getTextContent();

            el.attr(&obj! { scaleX: 0.0, scaleY: 0.0 });
            el.animateTo(
                &obj! { scaleX: 1.0, scaleY: 1.0 },
                &ElementAnimateConfig {
                    duration: Some(200.0),
                    setToFinal: true,
                    delay: Some(delay),
                    ..Default::default()
                },
                None,
            );

            if let Some(text) = text {
                text.animateFrom(
                    &obj! { style: obj! { opacity: 0.0 } },
                    &ElementAnimateConfig { duration: Some(300.0), delay: Some(delay), ..Default::default() },
                    None,
                );
            }

            getECElement(&symbolPath).disableLabelAnimation.set(true);
        });
    }

    fn _initOrUpdateEndLabel(&self, seriesModel: &Rc<SeriesModel>, coordSys: &dyn CoordinateSystem, inheritColor: Str) {
        let endLabelModel = seriesModel.getModel("endLabel");
        let Some(polyline) = self._polyline.borrow().clone() else { return };

        if anyStateShowEndLabel(seriesModel) {
            let data = seriesModel.getData();
            // series may be filtered.
            let Some(points) = data.getLayout("points").native::<Vec<f64>>() else {
                polyline.removeTextContent();
                *self._endLabel.borrow_mut() = None;
                return;
            };
            if self._endLabel.borrow().is_none() {
                let endLabel = ZRText::new(Object::new());
                endLabel.z2.set(200.0); // should be higher than item symbol
                endLabel.ignoreClip.set(true);
                polyline.setTextContent(&endLabel);
                getECElement(&polyline).disableLabelAnimation.set(true);
                *self._endLabel.borrow_mut() = Some(endLabel);
            }

            // Find last non-NaN data to display data
            if let Some(dataIndex) = getLastIndexNotNull(&points) {
                let defaultLabel = getDefaultLabel(&data, dataIndex);
                let defaultInterpolatedLabel = getDefaultInterpolatedLabel(&data);
                let defaultText = move |interpolatedValue: Option<&Value>| match interpolatedValue {
                    Some(interpolatedValue) => defaultInterpolatedLabel(interpolatedValue),
                    None => defaultLabel.clone(),
                };
                setLabelStyle(
                    &polyline,
                    &getLabelStatesModels(seriesModel, "endLabel"),
                    &SetLabelStyleOpt {
                        common: TextCommonParams { inheritColor: inheritColor.into(), ..Default::default() },
                        labelFetcher: Some(seriesLabelFetcher(seriesModel)),
                        labelDataIndex: dataIndex,
                        defaultText: DefaultText::Func(Rc::new(defaultText)),
                        enableTextSetter: true,
                        ..Default::default()
                    },
                    Some(&getEndLabelStateSpecified(&endLabelModel, coordSys)),
                );
                polyline.setTextConfig(&obj! { position: Value::Null });
            }
        } else if self._endLabel.borrow_mut().take().is_some() {
            polyline.removeTextContent();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn _endLabelOnDuring(
        &self, percent: f64, clipRect: &El, data: &SeriesData, animationRecord: &EndLabelAnimationRecord,
        valueAnimation: bool, endLabelModel: &Model, coordSys: &dyn CoordinateSystem,
    ) {
        let (Some(endLabel), Some(polyline)) = (self._endLabel.borrow().clone(), self._polyline.borrow().clone()) else {
            return;
        };
        // NOTE: Don't remove percent < 1. percent === 1 means the first frame during render.
        // The label is not prepared at this time.
        if percent < 1.0 && animationRecord.original.get().is_none() {
            animationRecord.original.set(Some([endLabel.tf().x, endLabel.tf().y]));
        }

        let points = data.getLayout("points").native::<Vec<f64>>().unwrap_or_default();

        let Some(seriesModel) = data.hostModel.upgrade() else { return };
        let Some(baseAxis) = coordSys.getBaseAxis() else { return };
        let connectNulls = seriesModel.get("connectNulls").truthy();
        let precision = endLabelModel.get("precision");
        let distance = endLabelModel.get("distance").or_falsy(0.0).to_number();

        let isHorizontal = baseAxis.isHorizontal();
        let isBaseInversed = baseAxis.inverse.get();
        let clipShape = clipRect.shape::<RectShape>().map(|shape| (*shape).clone()).unwrap_or_default();

        let xOrY = match (isBaseInversed, isHorizontal) {
            (true, true) => clipShape.x,
            (true, false) => clipShape.y + clipShape.height,
            (false, true) => clipShape.x + clipShape.width,
            (false, false) => clipShape.y,
        };
        let direction = if isBaseInversed { -1.0 } else { 1.0 };
        let distanceX = if isHorizontal { distance } else { 0.0 } * direction;
        let distanceY = if isHorizontal { 0.0 } else { -distance } * direction;
        let moveTo = |pt: [f64; 2]| setPosition(&endLabel, pt[0] + distanceX, pt[1] + distanceY);

        let IndexRange { range: (from, to), t } = getIndexRange(&points, xOrY, isHorizontal);

        let mut value = Value::Undefined;
        if let Some(to) = to.filter(|to| *to > from) {
            // diff > 1 && connectNulls, which is on the null data.
            if to - from > 1 && !connectNulls {
                moveTo(getPointAtIndex(&points, from));
                if valueAnimation {
                    value = seriesModel.getRawValue(from, None);
                }
            } else {
                if let Some(pt) = getPointOn(&polyline, xOrY, isHorizontal) {
                    moveTo(pt);
                }

                if valueAnimation {
                    let startValue = seriesModel.getRawValue(from, None);
                    let endValue = seriesModel.getRawValue(to, None);
                    value = interpolateRawValues(&getOrdinalDims(data), &precision, &startValue, &endValue, t);
                }
            }
            animationRecord.lastFrameIndex.set(from);
        } else {
            // If diff <= 0, which is the range is not found(Include NaN)
            // Choose the first point or last point.
            let idx = if percent == 1.0 || animationRecord.lastFrameIndex.get() > 0 { from } else { 0 };
            if valueAnimation {
                value = seriesModel.getRawValue(idx, None);
            }
            moveTo(getPointAtIndex(&points, idx));
        }
        if valueAnimation && labelInner(&endLabel).borrow().setLabelText.is_some() {
            setInterpolatedLabelText(&endLabel, &value);
        }
    }

    // FIXME Two value axis
    fn _doUpdateAnimation(
        &self, data: &Rc<SeriesData>, stackedOnPoints: Option<&FlatPoints>, coordSys: &dyn CoordinateSystem,
        step: &Value, connectNulls: bool,
    ) {
        let (Some(polyline), Some(oldData), Some(oldCoordSys)) =
            (self._polyline.borrow().clone(), self._data.borrow().clone(), self._coordSys.borrow().clone())
        else {
            return;
        };
        let polygon = self._polygon.borrow().clone();
        let Some(seriesModel) = data.hostModel.upgrade() else { return };

        let empty = FlatPoints::default();
        let diff = lineAnimationDiff(
            &oldData,
            data,
            self._stackedOnPoints.borrow().as_ref().unwrap_or(&empty),
            stackedOnPoints.unwrap_or(&empty),
            &*oldCoordSys,
            &self._valueOrigin.borrow(),
        );

        let mut current = diff.current.clone();
        let mut stackedOnCurrent = diff.stackedOnCurrent;
        let mut next = diff.next.clone();
        let mut stackedOnNext = diff.stackedOnNext;
        let isStep = step.truthy();
        if isStep {
            // TODO If stacked series is not step
            let turn = |points: &FlatPoints, basePoints: Option<&[f64]>| {
                turnPointsIntoStep(points, basePoints, coordSys, step, connectNulls)
            };
            stackedOnCurrent = turn(&stackedOnCurrent, Some(&diff.current));
            current = turn(&diff.current, None);
            stackedOnNext = turn(&stackedOnNext, Some(&diff.next));
            next = turn(&diff.next, None);
        }
        let native = |points: &FlatPoints| Value::Native(points.clone());
        // Don't apply animation if diff is large.
        // For better result and avoid memory explosion problems like
        // https://github.com/apache/incubator-echarts/issues/12229
        if getBoundingDiff(&current, &next) > 3000.0
            || (polygon.is_some() && getBoundingDiff(&stackedOnCurrent, &stackedOnNext) > 3000.0)
        {
            polyline.stopAnimation(None, false);
            polyline.setShape(&obj! { points: native(&next) });
            if let Some(polygon) = polygon {
                polygon.stopAnimation(None, false);
                polygon.setShape(&obj! { points: native(&next), stackedOnPoints: native(&stackedOnNext) });
            }
            return;
        }

        if let Some(mut shape) = polyline.shapeMut::<ECPolylineShape>() {
            // Only used if it is not the same as `points`.
            shape.__points = isStep.then(|| diff.current.clone());
            shape.points = current.clone();
        }

        let mut target = obj! { points: native(&next) };
        // Also animate the original points.
        // If points reference is changed when turning into step line.
        if isStep {
            target.set("__points", native(&diff.next));
        }

        // Stop previous animation.
        polyline.stopAnimation(None, false);
        updateProps(&polyline, &obj! { shape: target }, &seriesModel, None);

        if let Some(polygon) = &polygon {
            // Reuse the points with polyline.
            polygon.setShape(&obj! { points: native(&current), stackedOnPoints: native(&stackedOnCurrent) });
            polygon.stopAnimation(None, false);
            updateProps(polygon, &obj! { shape: obj! { stackedOnPoints: native(&stackedOnNext) } }, &seriesModel, None);
            // If use attr directly in updateProps.
            copyPoints(&polyline, polygon);
        }

        // The symbols, and the indices of their points
        let updatedDataInfo: Vec<(Weak<_>, usize)> = (diff.updated.iter().enumerate())
            .filter_map(|(ptIdx, dataIndex)| Some((Rc::downgrade(&data.getItemGraphicEl((*dataIndex)?)?), ptIdx)))
            .collect();
        let animator = polyline.animators.borrow().first().cloned();
        if let Some(animator) = animator {
            let polyline = Rc::downgrade(&polyline);
            let polygon = polygon.as_ref().map(Rc::downgrade);
            animator.during(move |_| {
                let Some(polyline) = polyline.upgrade() else { return };
                if let Some(polygon) = polygon.as_ref().and_then(Weak::upgrade) {
                    // Both have the same array in upstream.
                    copyPoints(&polyline, &polygon);
                    polygon.dirtyShape();
                }
                let points = polyline
                    .shape::<ECPolylineShape>()
                    .map(|shape| shape.__points.clone().unwrap_or_else(|| shape.points.clone()))
                    .unwrap_or_default();
                for (el, ptIdx) in &updatedDataInfo {
                    let Some(el) = el.upgrade() else { continue };
                    let [x, y] = getPointAtIndex(&points, *ptIdx);
                    {
                        let mut transformable = el.tfMut();
                        transformable.x = x;
                        transformable.y = y;
                    }
                    el.markRedraw();
                }
            });
        }
    }

    fn removeTemporarySymbols(&self, group: &El) {
        if let Some(oldData) = &*self._data.borrow() {
            oldData.eachItemGraphicEl(|el, idx| {
                if isTemp(el) {
                    group.remove(el);
                    oldData.setItemGraphicEl(idx, None);
                }
            });
        }
    }
}

/// `polygon.shape.points = polyline.shape.points`
fn copyPoints(polyline: &El, polygon: &El) {
    let points = polyline.shape::<ECPolylineShape>().map(|shape| shape.points.clone());
    if let (Some(points), Some(mut shape)) = (points, polygon.shapeMut::<ECPolygonShape>()) {
        shape.points = points;
    }
}

fn packEventData(seriesModel: &SeriesModel, el: &El, enable: bool, selfType: &'static str) {
    getECData(el).borrow_mut().eventData = enable.then(|| {
        obj! {
            componentType: "series",
            componentSubType: "line",
            componentIndex: seriesModel.componentIndex as f64,
            seriesIndex: seriesModel.seriesIndex() as f64,
            seriesName: seriesModel.name(),
            seriesType: "line",
            // for determining this event is triggered by area or line
            selfType: selfType
        }
    });
}

impl ViewHooks for LineView {
    fn init(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        this.group.add(&self.0._symbolDraw.group);
    }

    fn render(
        &self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, _: &Value,
    ) {
        let me = &self.0;
        let Some(coordSys) = seriesModel.coordinateSystem() else { return };
        let isCoordSysPolar = match coordSys.type_() {
            "cartesian2d" => false,
            "polar" => true,
            // (Upstream throws an error.)
            _ => return,
        };
        let group = &this.group;
        let data = seriesModel.getData();
        let lineStyleModel = seriesModel.getModel("lineStyle");
        let areaStyleModel = seriesModel.getModel("areaStyle");

        let mut points: FlatPoints = data.getLayout("points").native().unwrap_or_default();

        let symbolDraw = &me._symbolDraw;
        let lineGroup = me.lineGroup();

        let hasAnimation = !ecModel.ssr.get() && seriesModel.get("animation").truthy();

        let isAreaChart = !areaStyleModel.isEmpty();

        let valueOrigin = areaStyleModel.get("origin");
        let Some(dataCoordInfo) = prepareDataCoordInfo(&*coordSys, &data, &valueOrigin) else { return };

        let mut stackedOnPoints = isAreaChart.then(|| getStackedOnPoints(&*coordSys, &data, &dataCoordInfo));

        let showSymbol = seriesModel.get("showSymbol").truthy();

        let connectNulls = seriesModel.get("connectNulls").truthy();

        let isIgnoreFunc =
            if showSymbol && !isCoordSysPolar { getIsIgnoreFunc(seriesModel, &data, &*coordSys) } else { None };

        // Remove temporary symbols
        me.removeTemporarySymbols(group);

        // Remove previous created symbols if showSymbol changed to false
        if !showSymbol {
            symbolDraw.remove(false);
        }

        group.add(&lineGroup);

        // FIXME step not support polar
        let step = if isCoordSysPolar { false.into() } else { seriesModel.get("step") };
        let mut clipShapeForSymbol = None;
        if seriesModel.getShallowIgnoreParent("clip", true).truthy() {
            // Avoid float number rounding error for symbol on the edge of axis extent.
            // See #7913 and `test/dataZoom-clip.html`.
            clipShapeForSymbol = coordSys.getArea(0.0);
            // (Upstream has a branch that expands `r0` and `r` of a polar, but never gets there because the area
            // of a polar has a `width` too.)
            if let Some(CoordinateSystemClipArea::Rect(area)) = &mut clipShapeForSymbol {
                area.x -= 0.1;
                area.y -= 0.1;
                area.width += 0.2;
                area.height += 0.2;
            }
        }
        me._clipShapeForSymbol.set(clipShapeForSymbol);
        let visualColor = getVisualGradient(&data, &*coordSys, api)
            .or_falsy(data.getVisual("style").get(&data.getVisual("drawType").to_js_string()).clone());

        let updateSymbols = || {
            if showSymbol {
                let points: FlatPoints = points.clone();
                symbolDraw.updateData(
                    &data,
                    SymbolDrawUpdateOpt {
                        isIgnore: isIgnoreFunc.clone(),
                        clipShape: clipShapeForSymbol,
                        disableAnimation: true,
                        getSymbolPoint: Some(Rc::new(move |idx| Some(getPointAtIndex(&points, idx)))),
                    },
                );
            }
        };
        let turnIntoStep = |points: &mut FlatPoints, stackedOnPoints: &mut Option<FlatPoints>| {
            if step.truthy() {
                if let Some(stackedOnPoints) = stackedOnPoints {
                    *stackedOnPoints =
                        turnPointsIntoStep(stackedOnPoints, Some(points), &*coordSys, &step, connectNulls);
                }
                // TODO If stacked series is not step
                *points = turnPointsIntoStep(points, None, &*coordSys, &step, connectNulls);
            }
        };

        let prevCoordSysType = me._coordSys.borrow().as_ref().map(|coordSys| coordSys.type_());
        let canUpdate = me._polyline.borrow().is_some()
            && prevCoordSysType == Some(coordSys.type_())
            && step.strict_eq(&me._step.borrow());
        // Initialization animation or coordinate system changed
        if !canUpdate {
            updateSymbols();

            if hasAnimation {
                me._initSymbolLabelAnimation(&data, &coordSys, clipShapeForSymbol);
            }

            turnIntoStep(&mut points, &mut stackedOnPoints);

            me._newPolyline(&points);
            match &stackedOnPoints {
                Some(stackedOnPoints) => {
                    me._newPolygon(&points, stackedOnPoints);
                }
                // If areaStyle is removed
                None => me.removePolygon(),
            }

            // NOTE: Must update _endLabel before setClipPath.
            if !isCoordSysPolar {
                me._initOrUpdateEndLabel(seriesModel, &*coordSys, convertToColorString(&visualColor, None));
            }

            if let Some(clipPath) = me.createLineClipPath(&coordSys, true, seriesModel) {
                lineGroup.setClipPath(&clipPath);
            }
        } else {
            match &stackedOnPoints {
                // If areaStyle is added
                Some(stackedOnPoints) if me._polygon.borrow().is_none() => {
                    me._newPolygon(&points, stackedOnPoints);
                }
                Some(_) => {}
                // If areaStyle is removed
                None => me.removePolygon(),
            }

            // NOTE: Must update _endLabel before setClipPath.
            if !isCoordSysPolar {
                me._initOrUpdateEndLabel(seriesModel, &*coordSys, convertToColorString(&visualColor, None));
            }

            // Update clipPath
            if let Some(oldClipPath) = lineGroup.getClipPath() {
                if let Some(newClipPath) = me.createLineClipPath(&coordSys, false, seriesModel) {
                    initProps(&oldClipPath, &obj! { shape: newClipPath.shapeObject() }, seriesModel, None);
                }
            } else if let Some(clipPath) = me.createLineClipPath(&coordSys, true, seriesModel) {
                lineGroup.setClipPath(&clipPath);
            }

            // Always update, or it is wrong in the case turning on legend
            // because points are not changed.
            updateSymbols();

            // In the case data zoom triggered refreshing frequently
            // Data may not change if line has a category axis. So it should animate nothing.
            if *me._stackedOnPoints.borrow() != stackedOnPoints || *me._points.borrow() != points {
                if hasAnimation {
                    me._doUpdateAnimation(&data, stackedOnPoints.as_ref(), &*coordSys, &step, connectNulls);
                } else {
                    // Not do it in update with animation
                    turnIntoStep(&mut points, &mut stackedOnPoints);

                    let mut shape = obj! { points: Value::Native(points.clone()) };
                    me._polyline.borrow().as_ref().unwrap().setShape(&shape);
                    if let (Some(polygon), Some(stackedOnPoints)) = (&*me._polygon.borrow(), &stackedOnPoints) {
                        shape.set("stackedOnPoints", Value::Native(stackedOnPoints.clone()));
                        polygon.setShape(&shape);
                    }
                }
            }
        }
        let polyline = me._polyline.borrow().clone().expect("the polyline has been created");
        let polygon = me._polygon.borrow().clone();

        let emphasisModel = seriesModel.getModel("emphasis");
        let focus = emphasisModel.get("focus");
        let blurScope = emphasisModel.get("blurScope");
        let emphasisDisabled = emphasisModel.get("disabled").truthy();

        // Use color in lineStyle first
        let mut lineStyle = lineStyleModel.getLineStyle(&[]);
        lineStyle.defaults(&obj! { fill: "none", stroke: visualColor.clone(), lineJoin: "bevel" });
        polyline.useStyle(lineStyle);

        setStatesStylesFromModel(&polyline, seriesModel, "lineStyle", None);

        let lineWidth = polyline.styleNumber("lineWidth");
        if lineWidth > 0.0 && seriesModel.get(["emphasis", "lineStyle", "width"]).is("bolder") {
            polyline.ensureState("emphasis", |state| {
                if let Some(emphasisLineStyle) = state.get_mut("style").and_then(Value::object_mut) {
                    emphasisLineStyle.set("lineWidth", lineWidth + 1.0);
                }
            });
        }

        // Needs seriesIndex for focus
        getECData(&polyline).borrow_mut().seriesIndex = Some(seriesModel.seriesIndex());
        toggleHoverEmphasis(&polyline, &focus, &blurScope, emphasisDisabled);

        let smooth = getSmooth(&seriesModel.get("smooth"));
        let smoothMonotone = seriesModel.get("smoothMonotone");

        polyline
            .setShape(&obj! { smooth: smooth, smoothMonotone: smoothMonotone.clone(), connectNulls: connectNulls });

        if let Some(polygon) = &polygon {
            let stackedOnSeries = data.getCalculationInfo().stackedOnSeries.as_ref().and_then(Weak::upgrade);

            let mut areaStyle = areaStyleModel.getAreaStyle(&[], None);
            areaStyle.defaults(&obj! {
                fill: visualColor.clone(),
                opacity: 0.7,
                lineJoin: "bevel",
                decal: data.getVisual("style").get("decal").clone()
            });
            polygon.useStyle(areaStyle);

            let stackedOnSmooth = stackedOnSeries.map_or(0.0, |stackedOnSeries| getSmooth(&stackedOnSeries.get("smooth")));

            polygon.setShape(&obj! {
                smooth: smooth,
                stackedOnSmooth: stackedOnSmooth,
                smoothMonotone: smoothMonotone,
                connectNulls: connectNulls
            });

            setStatesStylesFromModel(polygon, seriesModel, "areaStyle", None);
            // Needs seriesIndex for focus
            getECData(polygon).borrow_mut().seriesIndex = Some(seriesModel.seriesIndex());
            toggleHoverEmphasis(polygon, &focus, &blurScope, emphasisDisabled);
        }

        let changePolyState = me.changePolyState();

        data.eachItemGraphicEl(|el, _| {
            // Switch polyline / polygon state if element changed its state.
            *getECElement(el).onHoverStateChange.borrow_mut() = Some(changePolyState.clone());
        });

        *getECElement(&polyline).onHoverStateChange.borrow_mut() = Some(changePolyState);

        *me._data.borrow_mut() = Some(data);
        // Save the coordinate system for transition animation when data changed
        *me._coordSys.borrow_mut() = Some(coordSys.clone());
        *me._stackedOnPoints.borrow_mut() = stackedOnPoints;
        *me._points.borrow_mut() = points;
        *me._step.borrow_mut() = step.clone();
        *me._valueOrigin.borrow_mut() = valueOrigin;

        let triggerEvent = seriesModel.get("triggerEvent");
        // `triggerLineEvent` is deprecated. Use the `triggerEvent` option instead.
        let all = seriesModel.get("triggerLineEvent").as_bool() == Some(true) || triggerEvent.as_bool() == Some(true);

        packEventData(seriesModel, &polyline, all || triggerEvent.is("line"), "line");
        if let Some(polygon) = &polygon {
            packEventData(seriesModel, polygon, all || triggerEvent.is("area"), "area");
        }
    }

    fn highlight(&self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api, payload: &Value) {
        let me = &self.0;
        let data = seriesModel.getData();
        let dataIndex = queryDataIndex(&data, payload);

        me._changePolyState("emphasis");

        if let (false, [Some(dataIndex)]) = (isQueryOfList(payload), &dataIndex[..]) {
            let dataIndex = *dataIndex;
            let symbol = data.getItemGraphicEl(dataIndex).or_else(|| {
                // Create a temporary symbol if it is not exists
                let points = data.getLayout("points").native::<Vec<f64>>()?;
                let [x, y] = getPointAtIndex(&points, dataIndex);
                if isPointIllegal(x, y) {
                    // Null data
                    return None;
                }
                // fix #11360: shouldn't draw symbol outside clipShapeForSymbol
                if me._clipShapeForSymbol.get().is_some_and(|clipShape| !clipShape.contain(x, y)) {
                    return None;
                }
                let zlevel = seriesModel.get("zlevel").or_falsy(0.0).to_number();
                let z = seriesModel.get("z").or_falsy(0.0).to_number();
                let symbol = Symbol::new(&data, dataIndex, None, &SymbolOpts::default());
                {
                    let mut transformable = symbol.tfMut();
                    transformable.x = x;
                    transformable.y = y;
                }
                Symbol::setZ(&symbol, zlevel, z);

                // ensure label text of the temporary symbol is in front of line and area polygon
                if let Some(symbolLabel) = Symbol::getSymbolPath(&symbol).getTextContent() {
                    symbolLabel.zlevel.set(zlevel);
                    symbolLabel.z.set(z);
                    let z2 = me._polyline.borrow().as_ref().map_or(0.0, |polyline| polyline.z2.get());
                    symbolLabel.z2.set(z2 + 1.0);
                }

                symbol.inner::<SymbolExtended>().__temp.set(true);
                data.setItemGraphicEl(dataIndex, Some(&symbol));

                // Stop scale animation
                Symbol::stopSymbolAnimation(&symbol, true);

                this.group.add(&symbol);
                Some(symbol)
            });
            if let Some(symbol) = symbol {
                Symbol::highlight(&symbol);
            }
        } else {
            // Highlight whole series
            this.superHighlight(seriesModel, payload);
        }
    }

    fn downplay(&self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api, payload: &Value) {
        let me = &self.0;
        let data = seriesModel.getData();
        let dataIndex = queryDataIndex(&data, payload);

        me._changePolyState("normal");

        if let (false, [Some(dataIndex)]) = (isQueryOfList(payload), &dataIndex[..]) {
            if let Some(symbol) = data.getItemGraphicEl(*dataIndex) {
                if isTemp(&symbol) {
                    data.setItemGraphicEl(*dataIndex, None);
                    this.group.remove(&symbol);
                } else {
                    Symbol::downplay(&symbol);
                }
            }
        } else {
            // FIXME
            // can not downplay completely.
            // Downplay whole series
            this.superDownplay(seriesModel, payload);
        }
    }

    fn remove(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        let me = &self.0;
        me.lineGroup().removeAll();
        me._symbolDraw.remove(true);
        // Remove temporary created elements when highlighting
        me.removeTemporarySymbols(&this.group);

        *me._polyline.borrow_mut() = None;
        *me._polygon.borrow_mut() = None;
        *me._coordSys.borrow_mut() = None;
        *me._points.borrow_mut() = FlatPoints::default();
        *me._stackedOnPoints.borrow_mut() = None;
        *me._endLabel.borrow_mut() = None;
        *me._data.borrow_mut() = None;
    }
}

/// `queryDataIndex(data, payload) instanceof Array`
fn isQueryOfList(payload: &Value) -> bool {
    ["dataIndexInside", "dataIndex", "name"]
        .into_iter()
        .map(|key| payload.get(key))
        .find(|value| !value.is_nullish())
        .is_some_and(Value::is_array)
}
