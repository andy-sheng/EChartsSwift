// Ported from echarts/src/component/axis/axisBreakHelperImpl.ts — keep in sync with upstream
//!
//! \[caution]
//!  Must not export anything except `installAxisBreakHelper`

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin, sort};
use zrender::core::matrix::{self, MatrixArray};
use zrender::core::platform::random;
use zrender::core::vector::applyTransform;
use zrender::core::{BoundingRect, BoundingRectIntersectOpt, Point};
use zrender::graphic::helper::subPixelOptimize::subPixelOptimizeLine;
use zrender::graphic::shape::{PolygonShape, PolylineShape};
use zrender::graphic::{Group, Path};
use zrender::El;

use super::axisAction::*;
use super::axisBreakHelper::{registerAxisBreakHelperImpl, AxisBreakHelper};
use crate::core::Api;
use crate::label::labelLayoutHelper::{
    ensureLabelLayoutWithGeometry, labelIntersect, labelLayoutApplyTranslation, LabelLayoutData,
};
use crate::model::ComponentModel;
use crate::scale::break_::{getScaleBreakHelper, ParsedAxisBreak, VisualAxisBreak};
use crate::scale::{BreakTicks, Scale, ScaleGetTicksOpt};
use crate::util::types::getECElement;
use crate::view::View;

/// The zigzag shapes for axis breaks are generated according to some random
/// factors. It should persist as much as possible to avoid constantly
/// changing by every user operation.
///
/// upstream: `viewCache`
#[derive(Default)]
struct ViewCache {
    visualList: RefCell<Vec<CacheBreakVisual>>,
}

struct CacheBreakVisual {
    /// upstream: `parsedBreak`, of which only the identifier is used
    brkId: String,
    zigzagRandomList: Vec<f64>,
}

/// The breaks of the ticks that are a pair
fn breaksOfScale(scale: &Scale) -> Vec<Rc<VisualAxisBreak>> {
    let Some(helper) = getScaleBreakHelper() else { return Vec::new() };
    let ticks = scale.getTicks(ScaleGetTicksOpt { breakTicks: BreakTicks::OnlyBreak, ..Default::default() });
    let ticks: Vec<_> = ticks.into_iter().map(|tick| tick.break_).collect();
    let breakPairs = (helper.retrieveAxisBreakPairs)(&ticks);
    breakPairs.iter().filter_map(|breakPair| ticks[breakPair[0]].clone()).collect()
}

fn brkIdOf(parsedBreak: &ParsedAxisBreak) -> String {
    getScaleBreakHelper()
        .map_or_else(String::new, |helper| (helper.serializeAxisBreakIdentifier)(&parsedBreak.breakOption))
}

fn rectCoordBuildBreakAxis(
    axisGroup: &El, axisView: &View, axisModel: &ComponentModel, coordSysRect: BoundingRect, api: &Api,
) {
    let Some(axis) = axisModel.axis().filter(|axis| !axis.scale.isBlank()) else { return };

    let breaks = breaksOfScale(&axis.scale);
    if breaks.is_empty() {
        return;
    }

    let breakAreaModel = axisModel.getModel("breakArea");
    let zigzagAmplitude = breakAreaModel.get("zigzagAmplitude").to_number();
    // Use arbitrary value to avoid dead loop if user gives inappropriate settings.
    let zigzagMinSpan = mathMax(2.0, breakAreaModel.get("zigzagMinSpan").or_falsy(0.0).to_number());
    let zigzagMaxSpan = mathMax(zigzagMinSpan, breakAreaModel.get("zigzagMaxSpan").or_falsy(0.0).to_number());
    let expandOnClick = breakAreaModel.get("expandOnClick").truthy();
    let zigzagZ = breakAreaModel.get("zigzagZ").to_number();

    let itemStyleModel = breakAreaModel.getModel("itemStyle");
    let itemStyle = itemStyleModel.getItemStyle(&[], None);

    let group = Group::new();
    getECElement(&group).ignoreModelZ.set(true);

    let isAxisHorizontal = axis.isHorizontal();

    // The visuals of the breaks that are not there any more are removed.
    let cache = axisView.inner::<ViewCache>();
    let mut cachedVisualList = cache.visualList.take();
    let mut usedVisualList = Vec::new();

    for vBreak in &breaks {
        let parsedBreak = &vBreak.parsedBreak;

        // Even if brk.gap is 0, we should also draw the breakArea because
        // border is sometimes required to be visible (as a line)
        let mut coords =
            [parsedBreak.vmin, parsedBreak.vmax].map(|value| axis.toGlobalCoord(axis.dataToCoord(value, true)));
        if coords[1] < coords[0] {
            coords.reverse();
        }

        let brkId = brkIdOf(parsedBreak);
        // upstream: `ensureVisualInCache`
        let mut cachedVisual = match cachedVisualList.iter().position(|visual| visual.brkId == brkId) {
            Some(idx) => cachedVisualList.swap_remove(idx),
            None => CacheBreakVisual { brkId: brkId.clone(), zigzagRandomList: Vec::new() },
        };
        let breakGroup = Group::new();

        addZigzagShapes(
            &mut cachedVisual.zigzagRandomList,
            &breakGroup,
            coords,
            parsedBreak,
            &ZigzagOpt {
                brkId: &brkId,
                isAxisHorizontal,
                coordSysRect,
                zigzagAmplitude,
                zigzagMinSpan,
                zigzagMaxSpan,
                zigzagZ,
                itemStyle: &itemStyle,
            },
        );
        usedVisualList.push(cachedVisual);

        if expandOnClick {
            let payload = expandPayload(&axis.dim, axisModel.componentIndex, parsedBreak);
            let api = api.clone();
            breakGroup.events.on("click", move |_| api.dispatchAction(payload.clone()));
        }
        breakGroup.silent.set(!expandOnClick);

        group.add(&breakGroup);
    }
    axisGroup.add(&group);

    cache.visualList.replace(usedVisualList);
}

/// The action that expands a break
pub(super) fn expandPayload(axisDim: &str, componentIndex: usize, parsedBreak: &ParsedAxisBreak) -> Value {
    let breakOption = &parsedBreak.breakOption;
    let brk = obj! { start: breakOption.get("start").clone(), end: breakOption.get("end").clone() };
    let mut payload = obj! { type: AXIS_BREAK_EXPAND_ACTION_TYPE, breaks: vec![Value::from(brk)] };
    payload.set(format!("{axisDim}AxisIndex"), componentIndex);
    payload.into()
}

struct ZigzagOpt<'a> {
    brkId: &'a str,
    isAxisHorizontal: bool,
    coordSysRect: BoundingRect,
    zigzagAmplitude: f64,
    zigzagMinSpan: f64,
    zigzagMaxSpan: f64,
    zigzagZ: f64,
    itemStyle: &'a Object,
}

fn addZigzagShapes(
    zigzagRandomList: &mut Vec<f64>, breakGroup: &El, breakCoords: [f64; 2], trimmedBreak: &ParsedAxisBreak,
    opt: &ZigzagOpt,
) {
    let ZigzagOpt { brkId, zigzagAmplitude, zigzagMinSpan, zigzagMaxSpan, itemStyle, .. } = *opt;
    let polylineStyle = obj! {
        stroke: itemStyle.at("stroke").clone(),
        lineWidth: itemStyle.at("lineWidth").clone(),
        lineDash: itemStyle.at("lineDash").clone(),
        fill: "none",
    };

    let rect = opt.coordSysRect;
    let dimBrk = if opt.isAxisHorizontal { 0 } else { 1 };
    let dimZigzag = 1 - dimBrk;
    let [zigzagCoordMin, zigzagSpan] = if opt.isAxisHorizontal { [rect.y, rect.height] } else { [rect.x, rect.width] };
    let zigzagCoordMax = zigzagCoordMin + zigzagSpan;

    // Apply `subPixelOptimizeLine` for alignning with break ticks.
    let [startCoord, endCoord] = breakCoords.map(|brkCoord| {
        let mut line = [brkCoord; 4];
        line[dimZigzag] = zigzagCoordMin;
        line[2 + dimZigzag] = zigzagCoordMax;
        subPixelOptimizeLine(line, 1.0)[dimBrk]
    });

    let mut pointsA = Vec::new();
    let mut pointsB = Vec::new();

    let mut isSwap = true;
    let mut current = zigzagCoordMin;
    for idx in 0.. {
        // Use `isFirstPoint` `isLastPoint` to ensure the intersections between zigzag
        // and axis are precise, thus it can join its axis tick correctly.
        let isFirstPoint = current == zigzagCoordMin;
        // (Also if the size or a span is NaN, with which upstream never ends)
        let isLastPoint = current >= zigzagCoordMax || (current + zigzagCoordMax).is_nan();
        if isLastPoint {
            current = zigzagCoordMax;
        }

        let mut pA = [current; 2];
        let mut pB = [current; 2];
        pA[dimBrk] = startCoord;
        pB[dimBrk] = endCoord;
        if !isFirstPoint && !isLastPoint {
            pA[dimBrk] += if isSwap { -zigzagAmplitude } else { zigzagAmplitude };
            pB[dimBrk] -= if !isSwap { -zigzagAmplitude } else { zigzagAmplitude };
        }
        pointsA.push(pA);
        pointsB.push(pB);

        if idx >= zigzagRandomList.len() {
            zigzagRandomList.push(random());
        }
        current += zigzagRandomList[idx] * (zigzagMaxSpan - zigzagMinSpan) + zigzagMinSpan;
        isSwap = !isSwap;

        if isLastPoint {
            break;
        }
    }

    let add = |el: El, anidPrefix: &str, style: &Object| {
        el.anid.replace(Some(format!("{anidPrefix}_{brkId}").into()));
        el.setStyle(style);
        el.z.set(opt.zigzagZ);
        breakGroup.add(&el);
    };

    // Create two polylines and add them to the breakGroup
    let polyline = |points: &[[f64; 2]]| {
        Path::new(PolylineShape { points: Some(Rc::new(points.to_vec())), ..Default::default() })
    };
    add(polyline(&pointsA), "break_a", &polylineStyle);

    /* Add the second polyline and a polygon only if the gap is not zero
     * Otherwise if the polyline is with dashed line or being opaque,
     * it may not be constant with breaks with non-zero gaps. */
    if trimmedBreak.gapReal.get() != 0.0 {
        // Not reverse to keep the dash stable when dragging resizing.
        add(polyline(&pointsB), "break_b", &polylineStyle);

        // Creating the polygon that fills the area between the polylines
        // From end to start for polygon.
        let mut points = pointsA;
        points.extend(pointsB.into_iter().rev());
        let polygonStyle = obj! { fill: itemStyle.at("fill").clone(), opacity: itemStyle.at("opacity").clone() };
        add(Path::new(PolygonShape { points: Some(Rc::new(points)), ..Default::default() }), "break_c", &polygonStyle);
    }
}

fn buildAxisBreakLine(
    axisModel: &ComponentModel, group: &El, transformGroup: &El, lineWidth: f64,
    createSegment: &dyn Fn([f64; 4]) -> El,
) {
    let Some(axis) = axisModel.axis() else { return };
    let transform = transformGroup.transform();
    let mut extent = axis.getExtent();

    if axis.inverse.get() {
        extent.reverse();
    }

    let mut brkLayoutList: Vec<([f64; 2], String)> = breaksOfScale(&axis.scale)
        .iter()
        .map(|vBreak| {
            let parsedBreak = &vBreak.parsedBreak;
            let mut coordPair = [parsedBreak.vmin, parsedBreak.vmax].map(|value| axis.dataToCoord(value, true));
            if coordPair[0] > coordPair[1] {
                coordPair.reverse();
            }
            (coordPair, brkIdOf(parsedBreak))
        })
        .collect();
    sort(&mut brkLayoutList, |layout1, layout2| layout1.0[0] - layout2.0[0]);

    let addSeg = |min: f64, max: f64, layout1: Option<&str>, layout2: Option<&str>| {
        let trans = |p: [f64; 2]| transform.as_ref().map_or(p, |transform| applyTransform(p, transform));
        let subPixelOptimizePP = |p1: [f64; 2], p2: [f64; 2]| {
            let [x1, y1, x2, y2] = subPixelOptimizeLine([p1[0], p1[1], p2[0], p2[1]], lineWidth);
            [[x1, y1], [x2, y2]]
        };

        // dummy tick is used to align the line segment ends with axis ticks
        // after `subPixelOptimizeLine` being applied.
        let [lineP1, _] = subPixelOptimizePP(trans([min, 0.0]), trans([min, 5.0]));
        let [lineP2, _] = subPixelOptimizePP(trans([max, 0.0]), trans([max, 5.0]));
        // Apply it keeping the same as the normal axis line.
        let [lineP1, lineP2] = subPixelOptimizePP(lineP1, lineP2);

        let seg = createSegment([lineP1[0], lineP1[1], lineP2[0], lineP2[1]]);

        group.add(&seg);
        // Animation should be precise to be consistent with tick and split line animation.
        let anid = format!("breakLine_{}_\0_{}", layout1.unwrap_or("\0"), layout2.unwrap_or("\0"));
        seg.anid.replace(Some(anid.into()));
    };

    let mut ySegMin = extent[0];
    let mut lastLayout = None;
    for (coordPair, brkId) in &brkLayoutList {
        let brkTirmmedMin = mathMax(coordPair[0], extent[0]);
        let brkTirmmedMax = mathMin(coordPair[1], extent[1]);
        if ySegMin <= brkTirmmedMin {
            addSeg(ySegMin, brkTirmmedMin, lastLayout, Some(brkId));
        }
        ySegMin = brkTirmmedMax;
        lastLayout = Some(brkId);
    }
    if ySegMin <= extent[1] {
        addSeg(ySegMin, extent[1], lastLayout, None);
    }
}

/// Resolve the overlap of a pair of labels.
///
/// \[CAUTION] Only label.x/y are allowed to change.
///
/// @param labelIdxPair Means [brk_min_label, brk_max_label]
fn adjustBreakLabelPair(
    axisInverse: bool, axisRotation: f64, labelLayoutList: &mut [LabelLayoutData], labelIdxPair: [usize; 2],
) {
    for idx in labelIdxPair {
        ensureLabelLayoutWithGeometry(&mut labelLayoutList[idx]);
    }
    let layoutPair = labelIdxPair.map(|idx| &labelLayoutList[idx]);

    let mut mtv = Point::default();
    let opt = BoundingRectIntersectOpt {
        // Assert `labelPair` is `[break_min, break_max]`.
        // `axis.inverse: true` means a smaller scale value corresponds to a bigger value in axis.extent.
        // The axisRotation indicates mtv direction of OBB intersecting.
        direction: Some(-(if axisInverse { axisRotation + PI } else { axisRotation })),
        touchThreshold: Some(0.0),
        // If need to resovle intersection align axis by moving labels according to MTV,
        // the direction must not be opposite, otherwise cause misleading.
        bidirectional: Some(false),
        ..Default::default()
    };
    if !labelIntersect(&layoutPair[0].geometry, &layoutPair[1].geometry, Some(&mut mtv), &opt) {
        return;
    }
    // Labels without a text have no size, so there is nothing to move. Upstream divides by 0 below and moves them to NaN,
    // which also moves the grid.
    if mtv.x == 0.0 && mtv.y == 0.0 {
        return;
    }

    // Rotate axis back to (1, 0) direction, to be a standard axis.
    let axisStTrans = matrix::rotate(&matrix::create(), -axisRotation, [0.0, 0.0]);

    let labelPairStTrans: [MatrixArray; 2] = layoutPair.map(|layout| {
        layout.geometry.transform.as_ref().map_or(axisStTrans, |transform| matrix::mul(&axisStTrans, transform))
    });

    let isParallelToAxis = |whIdx: usize| {
        // Assert label[0] and label[1] has the same rotation, so only use [0].
        let localRect = layoutPair[0].geometry.localRect;
        let wh = [localRect.width, localRect.height][whIdx];
        // (Upstream looks at the first two numbers of the transform for the width and for the height.)
        let labelVec0 = Point::new(wh * labelPairStTrans[0][0], wh * labelPairStTrans[0][1]);
        labelVec0.y.abs() < 1e-5
    };

    // If overlapping, move pair[0] pair[1] apart a little. We need to calculate a ratio k to
    // distribute mtv to pair[0] and pair[1]. This is to place the text gap as close as possible
    // to the center of the break ticks, otherwise it might looks weird or misleading.

    // - When labels' width/height are not parallel to axis (usually by rotation),
    //  we can simply treat the k as `0.5`.
    let mut k = 0.5;

    // - When labels' width/height are parallel to axis, the width/height need to be considered,
    //  since they may differ significantly. In this case we keep textAlign as 'center' rather
    //  than 'left'/'right', due to considerations of space utilization for wide break.gap.
    //  A sample case: break on xAxis(no inverse) is [200, 300000].
    //  We calculate k based on the formula below:
    //      Rotated axis and labels to the direction of (1, 0).
    //      uval = ( (pair[0].insidePt - mtv*k) + (pair[1].insidePt + mtv*(1-k)) ) / 2 - brkCenter
    //      0 <= k <= 1
    //      |uval| should be as small as possible.
    //  Derived as follows:
    //      qval = (pair[0].insidePt + pair[1].insidePt + mtv) / 2 - brkCenter
    //      k = (qval - uval) / mtv
    //      min(qval, qval-mtv) <= uval <= max(qval, qval-mtv)
    if isParallelToAxis(0) || isParallelToAxis(1) {
        let rectSt = [0, 1].map(|idx| {
            let mut rect = layoutPair[idx].geometry.localRect;
            rect.applyTransform(Some(&labelPairStTrans[idx]));
            rect
        });

        let labelPos = layoutPair.map(|layout| {
            let tf = layout.base.label.tf();
            Point::new(tf.x, tf.y)
        });
        let brkCenterSt = labelPos[0].add(labelPos[1]).scale(0.5).transform(&axisStTrans);

        let mtvSt = mtv.transform(&axisStTrans);
        let insidePtSum =
            rectSt[0].x + rectSt[1].x + if mtvSt.x >= 0.0 { rectSt[0].width } else { rectSt[1].width };
        let qval = (insidePtSum + mtvSt.x) / 2.0 - brkCenterSt.x;
        let uvalMin = mathMin(qval, qval - mtvSt.x);
        let uvalMax = mathMax(qval, qval - mtvSt.x);
        let uval = if uvalMax < 0.0 {
            uvalMax
        } else if uvalMin > 0.0 {
            uvalMin
        } else {
            0.0
        };
        k = (qval - uval) / mtvSt.x;
    }

    let [idx0, idx1] = labelIdxPair;
    labelLayoutApplyTranslation(&mut labelLayoutList[idx0], mtv.scale(-k));
    labelLayoutApplyTranslation(&mut labelLayoutList[idx1], mtv.scale(1.0 - k));
}

fn updateModelAxisBreak(model: &ComponentModel, payload: &Value) -> Vec<Object> {
    let Some(helper) = getScaleBreakHelper() else { return Vec::new() };
    let actionType = payload.get("type");

    let update = |option: &mut Object| {
        let mut breaks = Vec::new();
        for inputBrk in payload.get("breaks").as_array().unwrap_or_default() {
            if !inputBrk.truthy() {
                continue;
            }
            let brkOptions = option.get_mut("breaks").and_then(Value::array_mut);
            let breakOption = brkOptions
                .and_then(|options| options.iter_mut().find(|brkOption| (helper.identifyAxisBreak)(brkOption, inputBrk)))
                .and_then(Value::object_mut);
            // Can not find axis break by start and end
            let Some(breakOption) = breakOption else { continue };
            let old = breakOption.at("isExpanded").truthy();
            let isExpanded = match actionType.as_str() {
                Some(AXIS_BREAK_EXPAND_ACTION_TYPE) => true,
                Some(AXIS_BREAK_COLLAPSE_ACTION_TYPE) => false,
                Some(AXIS_BREAK_TOGGLE_ACTION_TYPE) => !old,
                _ => old,
            };
            breakOption.set("isExpanded", isExpanded);
            breaks.push(obj! {
                start: breakOption.at("start").clone(),
                end: breakOption.at("end").clone(),
                isExpanded: isExpanded,
                old: obj! { isExpanded: old },
            });
        }
        breaks
    };
    model.updateOption(update)
}

pub fn installAxisBreakHelper() {
    registerAxisBreakHelperImpl(AxisBreakHelper {
        adjustBreakLabelPair,
        buildAxisBreakLine,
        rectCoordBuildBreakAxis,
        updateModelAxisBreak,
    });
}
