// Ported from echarts/src/component/axis/AngleAxisView.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, undefined, Object, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::graphic::shape::{ArcShape, CircleShape, LineShape, RingShape, SectorShape};
use zrender::graphic::{Path, ZRText};
use zrender::tool::path::mergePath;
use zrender::El;

use super::{AxisBuilder, AxisView};
use crate::coord::axisHelper::getTickValueOutermost;
use crate::coord::polar::{polarOf, Polar};
use crate::core::Api;
use crate::label::labelStyle::{createTextStyle, TextCommonParams};
use crate::model::{ComponentModel, GlobalModel, Model};
use crate::scale::{BreakTicks, ScaleGetTicksOpt};
use crate::util::graphic::setTooltipConfig;
use crate::util::innerStore::getECData;
use crate::view::{View, ViewHooks};

const elementList: [(&str, AngleAxisElementBuilder); 7] = [
    ("axisLine", axisLine),
    ("axisLabel", axisLabel),
    ("axisTick", axisTick),
    ("minorTick", minorTick),
    ("splitLine", splitLine),
    ("minorSplitLine", minorSplitLine),
    ("splitArea", splitArea),
];

fn getAxisLineShape(polar: &Polar, mut rExtent: [f64; 2], angle: f64) -> LineShape {
    if rExtent[1] > rExtent[0] {
        rExtent.reverse();
    }
    let start = polar.coordToPoint([rExtent[0], angle]);
    let end = polar.coordToPoint([rExtent[1], angle]);

    LineShape { x1: start[0], y1: start[1], x2: end[0], y2: end[1], ..LineShape::default() }
}

fn getRadiusIdx(polar: &Polar) -> usize {
    let radiusAxis = polar.getRadiusAxis();
    if radiusAxis.inverse.get() { 0 } else { 1 }
}

// Remove the last tick which will overlap the first tick
fn fixAngleOverlap<T>(list: &mut Vec<T>, coord: impl Fn(&T) -> f64) {
    if let (Some(firstItem), Some(lastItem)) = (list.first(), list.last()) {
        if ((coord(firstItem) - coord(lastItem)).abs() - 360.0).abs() < 1e-4 {
            list.pop();
        }
    }
}

/// upstream: `labelItem` with its `coord`
struct TickLabel {
    formattedLabel: jsvalue::Str,
    rawLabel: jsvalue::Str,
    tickValue: f64,
    coord: f64,
}

pub struct AngleAxisView {
    /// The embedded base class, see `AxisView`
    axisView: AxisView,
}

impl Default for AngleAxisView {
    fn default() -> Self {
        // upstream: `axisPointerClass = 'PolarAxisPointer'`
        AngleAxisView { axisView: AxisView::new("PolarAxisPointer") }
    }
}

impl ViewHooks for AngleAxisView {
    fn render(
        &self, this: &Rc<View>, angleAxisModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value,
    ) {
        this.group.removeAll();
        if !angleAxisModel.get("show").truthy() {
            return;
        }

        let Some(angleAxis) = angleAxisModel.axis() else { return };
        let Some(polar) = polarOf(angleAxisModel) else { return };
        let radiusExtent = polar.getRadiusAxis().getExtent();

        let opt = ScaleGetTicksOpt { breakTicks: BreakTicks::None, ..Default::default() };
        let ticksCoords = angleAxis.getTicksCoordsWithBreaks(None, opt);
        let mut ticksAngles: Vec<f64> = ticksCoords.iter().map(|tick| tick.coord).collect();
        let minorTickAngles: Vec<f64> = angleAxis.getMinorTicksCoords().iter().flatten().map(|tick| tick.coord).collect();

        let mut labels: Vec<TickLabel> = angleAxis
            .getViewLabels(None)
            .iter()
            .filter(|labelItem| !labelItem.tick.offInterval)
            .map(|labelItem| TickLabel {
                formattedLabel: labelItem.formattedLabel.clone(),
                rawLabel: labelItem.rawLabel.clone(),
                tickValue: labelItem.tick.value,
                coord: angleAxis.dataToCoord(getTickValueOutermost(&angleAxis.scale, &labelItem.tick), false),
            })
            .collect();

        fixAngleOverlap(&mut labels, |label| label.coord);
        fixAngleOverlap(&mut ticksAngles, |angle| *angle);

        for (name, build) in elementList {
            if angleAxisModel.get([name, "show"]).truthy() && (!angleAxis.scale.isBlank() || name == "axisLine") {
                build(&BuilderParams {
                    group: &this.group,
                    angleAxisModel,
                    polar: &polar,
                    ticksAngles: &ticksAngles,
                    minorTickAngles: &minorTickAngles,
                    radiusExtent,
                    labels: &labels,
                });
            }
        }
    }

    /// The methods that actions can call: `updateAxisPointer` renders the axis pointer of this axis.
    ///
    /// upstream: `render` does not call that of `AxisView`, so only the action renders it.
    fn callMethod(
        &self, _: &Rc<View>, method: &str, axisModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value,
    ) {
        if method == "updateAxisPointer" {
            self.axisView.updateAxisPointer(axisModel, api);
        }
    }

    fn remove(&self, _: &Rc<View>, _: &Rc<GlobalModel>, api: &Api) {
        self.axisView.remove(api);
    }

    fn dispose(&self, _: &Rc<View>, _: &Rc<GlobalModel>, api: &Api) {
        self.axisView.dispose(api);
    }
}

struct BuilderParams<'a> {
    group: &'a El,
    angleAxisModel: &'a Rc<ComponentModel>,
    polar: &'a Polar,
    ticksAngles: &'a [f64],
    /// Of all groups. (Upstream has a list for each one.)
    minorTickAngles: &'a [f64],
    radiusExtent: [f64; 2],
    labels: &'a [TickLabel],
}

type AngleAxisElementBuilder = fn(&BuilderParams);

/// upstream: `graphic.mergePath(paths, {style, silent})`
pub(super) fn addMergedPath(group: &El, paths: &[El], style: Object, silent: bool) -> El {
    let path = mergePath(paths);
    path.useStyle(style);
    path.silent.set(silent);
    group.add(&path);
    path
}

/// The colors of a style, which can be one or a list
pub(super) fn colorList(colors: Value) -> Vec<Value> {
    match colors.as_array() {
        Some(colors) => colors.to_vec(),
        None => vec![colors],
    }
}

/// Batching the lines if color are the same
///
/// upstream: `splitLines[colorIndex]`, where colors without a line are not in the list
pub(super) fn byColor(paths: Vec<El>, colorCount: usize) -> Vec<Vec<El>> {
    let mut result: Vec<Vec<El>> = Vec::new();
    for (lineCount, path) in paths.into_iter().enumerate() {
        // (Without colors the index is NaN upstream, which is not in the list.)
        let Some(colorIndex) = lineCount.checked_rem(colorCount) else { break };
        if result.len() <= colorIndex {
            result.push(Vec::new());
        }
        result[colorIndex].push(path);
    }
    result
}

fn axisLine(params: &BuilderParams) {
    let &BuilderParams { group, angleAxisModel, polar, radiusExtent, .. } = params;
    let lineStyleModel = angleAxisModel.getModel(["axisLine", "lineStyle"]);
    let angleAxis = polar.getAngleAxis();
    const RADIAN: f64 = PI / 180.0;
    let angleExtent = angleAxis.getExtent();

    // extent id of the axis radius (r0 and r)
    let rId = getRadiusIdx(polar);
    let r0Id = if rId == 1 { 0 } else { 1 };
    let (cx, cy, r) = (polar.cx.get(), polar.cy.get(), radiusExtent[rId]);

    let shape = if radiusExtent[r0Id] != 0.0 {
        Path::new(RingShape { cx, cy, r, r0: radiusExtent[r0Id] })
    } else if (angleExtent[1] - angleExtent[0]).abs() == 360.0 {
        Path::new(CircleShape { cx, cy, r })
    } else {
        Path::new(ArcShape {
            cx,
            cy,
            r,
            startAngle: -angleExtent[0] * RADIAN,
            endAngle: -angleExtent[1] * RADIAN,
            clockwise: angleAxis.inverse.get(),
        })
    };
    let mut style = lineStyleModel.getLineStyle(&[]);
    style.set("fill", Value::Null);
    shape.useStyle(style);
    shape.z2.set(1.0);
    shape.silent.set(true);
    group.add(&shape);
}

fn axisTick(params: &BuilderParams) {
    let &BuilderParams { group, angleAxisModel, polar, ticksAngles, radiusExtent, .. } = params;
    let tickModel = angleAxisModel.getModel("axisTick");

    let tickLen = (if tickModel.get("inside").truthy() { -1.0 } else { 1.0 }) * tickModel.get("length").to_number();
    let radius = radiusExtent[getRadiusIdx(polar)];

    let lines: Vec<El> = ticksAngles
        .iter()
        .map(|tickAngle| Path::new(getAxisLineShape(polar, [radius, radius + tickLen], *tickAngle)))
        .collect();
    let mut style = tickModel.getModel("lineStyle").getLineStyle(&[]);
    style.defaults(&obj! { stroke: angleAxisModel.get(["axisLine", "lineStyle", "color"]) });
    addMergedPath(group, &lines, style, false);
}

fn minorTick(params: &BuilderParams) {
    let &BuilderParams { group, angleAxisModel, polar, minorTickAngles, radiusExtent, .. } = params;
    if params.angleAxisModel.axis().is_none_or(|axis| axis.getMinorTicksCoords().is_empty()) {
        return;
    }

    let tickModel = angleAxisModel.getModel("axisTick");
    let minorTickModel = angleAxisModel.getModel("minorTick");

    let tickLen =
        (if tickModel.get("inside").truthy() { -1.0 } else { 1.0 }) * minorTickModel.get("length").to_number();
    let radius = radiusExtent[getRadiusIdx(polar)];

    let lines: Vec<El> = minorTickAngles
        .iter()
        .map(|angle| Path::new(getAxisLineShape(polar, [radius, radius + tickLen], *angle)))
        .collect();

    let mut style = minorTickModel.getModel("lineStyle").getLineStyle(&[]);
    style.defaults(&tickModel.getLineStyle(&[]));
    style.defaults(&obj! { stroke: angleAxisModel.get(["axisLine", "lineStyle", "color"]) });
    addMergedPath(group, &lines, style, false);
}

fn axisLabel(params: &BuilderParams) {
    let &BuilderParams { group, angleAxisModel, polar, radiusExtent, labels, .. } = params;
    // upstream: `getCategories(true)`
    let rawCategoryData =
        if angleAxisModel.get("type").is("category") { angleAxisModel.get("data") } else { Value::Undefined };

    let commonLabelModel = angleAxisModel.getModel("axisLabel");

    let labelMargin = commonLabelModel.get("margin").to_number();
    let triggerEvent = angleAxisModel.get("triggerEvent").truthy();

    // Use length of ticksAngles because it may remove the last tick to avoid overlapping
    for (idx, labelItem) in labels.iter().enumerate() {
        let mut labelModel = commonLabelModel.clone();
        let tickValue = labelItem.tickValue;

        let r = radiusExtent[getRadiusIdx(polar)];
        let p = polar.coordToPoint([r + labelMargin, labelItem.coord]);
        let (labelTextAlign, labelTextVerticalAlign) = getLabelAligns(polar, p, r);

        if tickValue >= 0.0 {
            let rawCategoryItem = rawCategoryData.at(tickValue as usize);
            let textStyle = rawCategoryItem.get("textStyle");
            if rawCategoryItem.is_object() && textStyle.truthy() {
                let ecModel = Rc::downgrade(&angleAxisModel.ecModel());
                labelModel = Model::new(textStyle.clone(), Some(commonLabelModel.clone()), ecModel);
            }
        }

        let style = createTextStyle(
            &labelModel,
            Some(&obj! {
                x: p[0],
                y: p[1],
                fill: labelModel
                    .getTextColor(false)
                    .or_falsy(angleAxisModel.get(["axisLine", "lineStyle", "color"])),
                text: labelItem.formattedLabel.clone(),
                align: labelTextAlign,
                verticalAlign: labelTextVerticalAlign
            }),
            &TextCommonParams::default(),
            false,
            false,
        );
        let textEl = ZRText::new(style);
        textEl.silent.set(AxisBuilder::isLabelSilent(angleAxisModel));
        group.add(&textEl);

        let isTruncated = {
            let textEl = Rc::downgrade(&textEl);
            Value::func(move |_| {
                let textEl = textEl.upgrade();
                textEl.as_ref().and_then(|el| el.asText()).is_some_and(|text| text.isTruncated.get()).into()
            })
        };
        let formatterParamsExtra = obj! { isTruncated: isTruncated, value: labelItem.rawLabel.clone(), tickIndex: idx };
        setTooltipConfig(&textEl, angleAxisModel, &labelItem.formattedLabel, undefined(), Some(&formatterParamsExtra));

        // Pack data for mouse event
        if triggerEvent {
            let mut eventData = AxisBuilder::makeAxisEventDataBase(angleAxisModel);
            eventData.set("targetType", "axisLabel");
            eventData.set("value", labelItem.rawLabel.clone());
            getECData(&textEl).borrow_mut().eventData = Some(eventData);
        }
    }
}

/// The aligns of a label at a point that is outside of the circle with the radius `r`
pub fn getLabelAligns(polar: &Polar, p: [f64; 2], r: f64) -> (&'static str, &'static str) {
    let cx = polar.cx.get();
    let cy = polar.cy.get();

    let labelTextAlign = if (p[0] - cx).abs() / r < 0.3 {
        "center"
    } else if p[0] > cx {
        "left"
    } else {
        "right"
    };
    let labelTextVerticalAlign = if (p[1] - cy).abs() / r < 0.3 {
        "middle"
    } else if p[1] > cy {
        "top"
    } else {
        "bottom"
    };
    (labelTextAlign, labelTextVerticalAlign)
}

fn splitLine(params: &BuilderParams) {
    let &BuilderParams { group, angleAxisModel, polar, ticksAngles, radiusExtent, .. } = params;
    let splitLineModel = angleAxisModel.getModel("splitLine");
    let lineStyleModel = splitLineModel.getModel("lineStyle");
    let lineColors = colorList(lineStyleModel.get("color"));

    let lines =
        ticksAngles.iter().map(|angle| Path::new(getAxisLineShape(polar, radiusExtent, *angle))).collect();

    // Simple optimization
    // Batching the lines if color are the same
    for (i, splitLines) in byColor(lines, lineColors.len()).iter().enumerate() {
        let mut style = obj! { stroke: lineColors[i].clone() };
        style.defaults(&lineStyleModel.getLineStyle(&[]));
        let path = addMergedPath(group, splitLines, style, true);
        path.z.set(angleAxisModel.get("z").to_number());
    }
}

fn minorSplitLine(params: &BuilderParams) {
    let &BuilderParams { group, angleAxisModel, polar, minorTickAngles, radiusExtent, .. } = params;
    if params.angleAxisModel.axis().is_none_or(|axis| axis.getMinorTicksCoords().is_empty()) {
        return;
    }

    let minorSplitLineModel = angleAxisModel.getModel("minorSplitLine");
    let lineStyleModel = minorSplitLineModel.getModel("lineStyle");

    let lines: Vec<El> =
        minorTickAngles.iter().map(|angle| Path::new(getAxisLineShape(polar, radiusExtent, *angle))).collect();

    let path = addMergedPath(group, &lines, lineStyleModel.getLineStyle(&[]), true);
    path.z.set(angleAxisModel.get("z").to_number());
}

fn splitArea(params: &BuilderParams) {
    let &BuilderParams { group, angleAxisModel, polar, ticksAngles, radiusExtent, .. } = params;
    if ticksAngles.is_empty() {
        return;
    }

    let splitAreaModel = angleAxisModel.getModel("splitArea");
    let areaStyleModel = splitAreaModel.getModel("areaStyle");
    let areaColors = colorList(areaStyleModel.get("color"));

    const RADIAN: f64 = PI / 180.0;
    let mut prevAngle = -ticksAngles[0] * RADIAN;
    let r0 = mathMin(radiusExtent[0], radiusExtent[1]);
    let r1 = mathMax(radiusExtent[0], radiusExtent[1]);

    let clockwise = angleAxisModel.get("clockwise").truthy();

    let mut sectors = Vec::new();
    for i in 1..=ticksAngles.len() {
        let coord = if i == ticksAngles.len() { ticksAngles[0] } else { ticksAngles[i] };
        sectors.push(Path::new(SectorShape {
            cx: polar.cx.get(),
            cy: polar.cy.get(),
            r0,
            r: r1,
            startAngle: prevAngle,
            endAngle: -coord * RADIAN,
            clockwise,
            ..SectorShape::default()
        }));
        prevAngle = -coord * RADIAN;
    }

    // Simple optimization
    // Batching the lines if color are the same
    for (i, splitAreas) in byColor(sectors, areaColors.len()).iter().enumerate() {
        let mut style = obj! { fill: areaColors[i].clone() };
        style.defaults(&areaStyleModel.getAreaStyle(&[], None));
        addMergedPath(group, splitAreas, style, true);
    }
}
