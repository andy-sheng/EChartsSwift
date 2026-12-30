// Ported from echarts/src/chart/pie/labelLayout.ts — keep in sync with upstream
//! FIXME emphasis label position is not same with normal label position

use std::f64::consts::PI;

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::vector::VectorArray;
use zrender::core::{BoundingRect, Point};
use zrender::graphic::normalizeCssArray;
use zrender::graphic::shape::SectorShape;
use zrender::El;

use crate::label::labelGuideHelper::{limitSurfaceAngle, limitTurnAngle, setLabelLinePoints};
use crate::label::labelLayoutHelper::{computeLabelGeometry, shiftLayoutOnXY, LabelLayoutBase, ShiftLayoutItem};
use crate::model::SeriesModel;
use crate::util::graphic::rectFrom;
use crate::util::number::parsePercent;

const RADIAN: f64 = PI / 180.0;

struct LabelLayout {
    sector: El,
    label: El,
    labelLine: Option<El>,
    position: Value,
    len: f64,
    len2: f64,
    minTurnAngle: f64,
    maxSurfaceAngle: f64,
    surfaceNormal: Point,
    linePoints: Option<[VectorArray; 3]>,
    textAlign: &'static str,
    labelDistance: f64,
    labelAlignTo: Value,
    edgeDistance: f64,
    bleedMargin: f64,
    rect: BoundingRect,
    /// user-set style.width.
    /// This is useful because label.style.width might be changed
    /// by constrainTextWidth.
    labelStyleWidth: Value,
    unconstrainedWidth: f64,
    targetTextWidth: f64,
}

impl ShiftLayoutItem for LabelLayout {
    fn label(&self) -> &El {
        &self.label
    }
    fn rect(&self) -> &BoundingRect {
        &self.rect
    }
    fn rectMut(&mut self) -> &mut BoundingRect {
        &mut self.rect
    }
}

fn labelX(layout: &LabelLayout) -> f64 {
    layout.label.tf().x
}

fn setLabelX(layout: &LabelLayout, x: f64) {
    layout.label.tfMut().x = x;
}

fn adjustSingleSide(
    list: &mut [&mut LabelLayout], [cx, cy]: [f64; 2], r: f64, dir: f64, viewRect: &BoundingRect, farthestX: f64,
) {
    if list.len() < 2 {
        return;
    }

    #[derive(Default)]
    struct SemiInfo {
        /// Indices in the list
        list: Vec<usize>,
        rB: f64,
        maxY: f64,
    }

    let recalculateXOnSemiToAlignOnEllipseCurve = |items: &mut [&mut LabelLayout], semi: &SemiInfo| {
        let rB = semi.rB;
        let rB2 = rB * rB;
        for i in &semi.list {
            let item = &mut *items[*i];
            let dy = (item.label.tf().y - cy).abs();
            // horizontal r is always same with original r because x is not changed.
            let rA = r + item.len;
            let rA2 = rA * rA;
            // Use ellipse implicit function to calculate x
            let dx = ((1.0 - dy * dy / rB2) * rA2).abs().sqrt();
            let newX = cx + (dx + item.len2) * dir;
            let deltaX = newX - labelX(item);
            let newTargetWidth = item.targetTextWidth - deltaX * dir;
            // text x is changed, so need to recalculate width.
            constrainTextWidth(item, newTargetWidth, true);
            setLabelX(item, newX);
        }
    };

    // Adjust X based on the shifted y. Make tight labels aligned on an ellipse curve.
    let recalculateX = |items: &mut [&mut LabelLayout]| {
        // Extremes of
        let mut topSemi = SemiInfo::default();
        let mut bottomSemi = SemiInfo::default();

        for (i, item) in items.iter().enumerate() {
            if !item.labelAlignTo.is("none") {
                continue;
            }
            let [x, y] = [labelX(item), item.label.tf().y];
            let semi = if y > cy { &mut bottomSemi } else { &mut topSemi };
            let dy = (y - cy).abs();
            if dy >= semi.maxY {
                let dx = x - cx - item.len2 * dir;
                // horizontal r is always same with original r because x is not changed.
                let rA = r + item.len;
                // Canculate rB based on the topest / bottemest label.
                semi.rB = if dx.abs() < rA { (dy * dy / (1.0 - dx * dx / rA / rA)).sqrt() } else { rA };
                semi.maxY = dy;
            }
            semi.list.push(i);
        }

        recalculateXOnSemiToAlignOnEllipseCurve(items, &topSemi);
        recalculateXOnSemiToAlignOnEllipseCurve(items, &bottomSemi);
    };

    for item in list.iter_mut() {
        if item.position.is("outer") && item.labelAlignTo.is("labelLine") {
            let dx = labelX(item) - farthestX;
            if let Some(linePoints) = &mut item.linePoints {
                linePoints[1][0] += dx;
            }
            setLabelX(item, farthestX);
        }
    }

    if shiftLayoutOnXY(list, 1, viewRect.y, viewRect.y + viewRect.height, false) {
        recalculateX(list);
    }
}

fn avoidOverlap(labelLayoutList: &mut [LabelLayout], center: [f64; 2], r: f64, viewRect: &BoundingRect) {
    let [cx, _] = center;
    let viewLeft = viewRect.x;
    let viewWidth = viewRect.width;
    let isLeft = |layout: &LabelLayout| labelX(layout) < cx;
    let mut leftmostX = f64::MAX;
    let mut rightmostX = -f64::MAX;
    for layout in labelLayoutList.iter().filter(|layout| !isPositionCenter(layout)) {
        if isLeft(layout) {
            leftmostX = mathMin(leftmostX, labelX(layout));
        } else {
            rightmostX = mathMax(rightmostX, labelX(layout));
        }
    }

    for layout in labelLayoutList.iter_mut().filter(|layout| !isPositionCenter(layout)) {
        let Some(linePoints) = layout.linePoints.filter(|_| layout.labelStyleWidth.is_nullish()) else { continue };

        let targetTextWidth = match (layout.labelAlignTo.as_str(), isLeft(layout)) {
            (Some("edge"), true) => linePoints[2][0] - layout.labelDistance - viewLeft - layout.edgeDistance,
            (Some("edge"), false) => {
                viewLeft + viewWidth - layout.edgeDistance - linePoints[2][0] - layout.labelDistance
            }
            (Some("labelLine"), true) => leftmostX - viewLeft - layout.bleedMargin,
            (Some("labelLine"), false) => viewLeft + viewWidth - rightmostX - layout.bleedMargin,
            (_, true) => labelX(layout) - viewLeft - layout.bleedMargin,
            (_, false) => viewLeft + viewWidth - labelX(layout) - layout.bleedMargin,
        };
        layout.targetTextWidth = targetTextWidth;

        constrainTextWidth(layout, targetTextWidth, false);
    }

    let (mut leftList, mut rightList): (Vec<_>, Vec<_>) =
        labelLayoutList.iter_mut().filter(|layout| !isPositionCenter(layout)).partition(|layout| isLeft(layout));
    adjustSingleSide(&mut rightList, center, r, 1.0, viewRect, rightmostX);
    adjustSingleSide(&mut leftList, center, r, -1.0, viewRect, leftmostX);

    for layout in labelLayoutList.iter_mut().filter(|layout| !isPositionCenter(layout)) {
        let isLeft = isLeft(layout);
        let [x, y] = [labelX(layout), layout.label.tf().y];
        let Some(linePoints) = &mut layout.linePoints else { continue };
        let isAlignToEdge = layout.labelAlignTo.is("edge");
        // textRect.width already contains paddingH if bgColor is set
        let hasBackground = layout.label.styleValue("backgroundColor").truthy();
        let extraPaddingH = if hasBackground { 0.0 } else { getPaddingH(&layout.label) };
        let realTextWidth = layout.rect.width + extraPaddingH;
        let dist = linePoints[1][0] - linePoints[2][0];
        if isAlignToEdge {
            linePoints[2][0] = if isLeft {
                viewLeft + layout.edgeDistance + realTextWidth + layout.labelDistance
            } else {
                viewLeft + viewWidth - layout.edgeDistance - realTextWidth - layout.labelDistance
            };
        } else {
            linePoints[2][0] = if isLeft { x + layout.labelDistance } else { x - layout.labelDistance };
            linePoints[1][0] = linePoints[2][0] + dist;
        }
        linePoints[1][1] = y;
        linePoints[2][1] = y;
    }
}

fn getPaddingH(label: &El) -> f64 {
    let padding = label.styleValue("padding");
    if !padding.truthy() {
        return 0.0;
    }
    let padding = normalizeCssArray(&padding);
    padding.at(1).to_number() + padding.at(3).to_number()
}

/// Set max width of each label, and then wrap each label to the max width.
///
/// @param layout label layout
/// @param availableWidth max width for the label to display
/// @param forceRecalculate recaculate the text layout even if the current width
/// is smaller than `availableWidth`. This is useful when the text was previously
/// wrapped by calling `constrainTextWidth` but now `availableWidth` changed, in
/// which case, previous wrapping should be redo.
fn constrainTextWidth(layout: &mut LabelLayout, availableWidth: f64, forceRecalculate: bool) {
    if !layout.labelStyleWidth.is_nullish() {
        // User-defined style.width has the highest priority.
        return;
    }

    let label = &layout.label;
    let bgColor = label.styleValue("backgroundColor");
    let paddingH = getPaddingH(label);

    // textRect.width already contains paddingH if bgColor is set
    let oldOuterWidth = layout.rect.width + if bgColor.truthy() { 0.0 } else { paddingH };
    if availableWidth < oldOuterWidth || forceRecalculate {
        if label.styleValue("overflow").as_str().is_some_and(|overflow| overflow.contains("break")) {
            // Temporarily set background to be null to calculate
            // the bounding box without background.
            label.setStyleValue("backgroundColor", Value::Null);
            // Set constraining width
            label.setStyleValue("width", availableWidth - paddingH);

            // This is the real bounding box of the text without padding.
            let innerRect = label.getBoundingRect();

            label.setStyleValue("width", innerRect.width.ceil());
            label.setStyleValue("backgroundColor", bgColor);
        } else {
            let availableInnerWidth = availableWidth - paddingH;
            let newWidth = if availableWidth < oldOuterWidth {
                // Current text is too wide, use `availableWidth` as max width.
                Value::Num(availableInnerWidth)
            }
            // Current available width is enough, but the text may have
            // already been wrapped with a smaller available width.
            else if forceRecalculate {
                if availableInnerWidth > layout.unconstrainedWidth {
                    // Current available is larger than text width,
                    // so don't constrain width (otherwise it may have
                    // empty space in the background).
                    Value::Null
                } else {
                    // Current available is smaller than text width, so
                    // use the current available width as constraining
                    // width.
                    Value::Num(availableInnerWidth)
                }
            } else {
                // Current available width is enough, so no need to
                // constrain.
                Value::Null
            };
            label.setStyleValue("width", newWidth);
        }

        layout.rect = computeLabelGlobalRect(&layout.label);
    }
}

fn computeLabelGlobalRect(label: &El) -> BoundingRect {
    let opt = LabelLayoutBase {
        minMarginForce: Some([None, Some(0.0), None, Some(0.0)]),
        marginDefault: Some([1.0, 0.0, 1.0, 0.0]), // Arbitrary value
        ..LabelLayoutBase::new(label)
    };
    computeLabelGeometry(&opt).rect
}

fn isPositionCenter(sectorShape: &LabelLayout) -> bool {
    // Not change x for center label
    sectorShape.position.is("center")
}

/// Hide it in all of its states, too
fn setNotShow(el: &El) {
    let mut states = el.states.borrow_mut();
    for state in states.values_mut().filter_map(Value::object_mut) {
        state.set("ignore", true);
    }
    el.ignore.set(true);
}

fn isLabelShown(label: &El) -> bool {
    !label.ignore.get() || label.states.borrow().iter().any(|(_, state)| state.get("ignore").as_bool() == Some(false))
}

fn moveSelectState(label: &El) {
    let [x, y] = [label.tf().x, label.tf().y];
    if let Some(selectState) = label.states.borrow_mut().get_mut("select").and_then(Value::object_mut) {
        let moved = |selectState: &Object, key: &str, by: f64| selectState.at(key).to_number() + by;
        selectState.set("x", moved(selectState, "x", x));
        selectState.set("y", moved(selectState, "y", y));
    }
}

pub fn pieLabelLayout(seriesModel: &SeriesModel) {
    let data = seriesModel.getData();
    let mut labelLayoutList: Vec<LabelLayout> = Vec::new();
    let mut center = [f64::NAN; 2];
    let mut hasLabelRotate = false;
    let minShowLabelRadian = seriesModel.get("minShowLabelAngle").or_falsy(0.0).to_number() * RADIAN;

    let Some(viewRect) = rectFrom(&data.getLayout("viewRect")) else { return };
    let r = data.getLayout("r").to_number();
    let viewWidth = viewRect.width;
    let viewLeft = viewRect.x;
    let viewHeight = viewRect.height;

    for idx in 0..data.count() {
        let Some(sector) = data.getItemGraphicEl(idx) else { continue };
        let Some(sectorShape) = sector.shape::<SectorShape>().map(|shape| (*shape).clone()) else { continue };
        let Some(label) = sector.getTextContent() else { continue };
        let labelLine = sector.getTextGuideLine();

        let itemModel = data.getItemModel(idx);
        let labelModel = itemModel.getModel("label");
        // Use position in normal or emphasis
        let labelPosition = labelModel.get("position").or_falsy(itemModel.get(["emphasis", "label", "position"]));
        let labelDistance = labelModel.get("distanceToLabelLine").to_number();
        let labelAlignTo = labelModel.get("alignTo");
        let edgeDistance = parsePercent(&labelModel.get("edgeDistance"), viewWidth, 0.0);
        // An arbitrary strategy for small viewRect - especial pie is layout in calendar or matrix coord sys.
        let defaultBleedMargin = if mathMin(viewWidth, viewHeight) > 200.0 { 10.0 } else { 2.0 };
        let bleedMargin = labelModel.get("bleedMargin").or(defaultBleedMargin).to_number();

        let labelLineModel = itemModel.getModel("labelLine");
        let labelLineLen = parsePercent(&labelLineModel.get("length"), viewWidth, 0.0);
        let labelLineLen2 = parsePercent(&labelLineModel.get("length2"), viewWidth, 0.0);

        if (sectorShape.endAngle - sectorShape.startAngle).abs() < minShowLabelRadian {
            setNotShow(&label);
            if let Some(labelLine) = &labelLine {
                setNotShow(labelLine);
            }
            continue;
        }

        if !isLabelShown(&label) {
            continue;
        }

        let midAngle = (sectorShape.startAngle + sectorShape.endAngle) / 2.0;
        let nx = midAngle.cos();
        let ny = midAngle.sin();

        let mut textX;
        let mut textY;
        let mut linePoints = None;
        let textAlign;

        let [cx, cy] = [sectorShape.cx, sectorShape.cy];
        center = [cx, cy];

        let isLabelInside = labelPosition.is("inside") || labelPosition.is("inner");
        if labelPosition.is("center") {
            textX = cx;
            textY = cy;
            textAlign = "center";
        } else {
            let distance = if isLabelInside { (sectorShape.r + sectorShape.r0) / 2.0 } else { sectorShape.r };
            let x1 = distance * nx + cx;
            let y1 = distance * ny + cy;

            textX = x1 + nx * 3.0;
            textY = y1 + ny * 3.0;

            if !isLabelInside {
                // For roseType
                let x2 = x1 + nx * (labelLineLen + r - sectorShape.r);
                let y2 = y1 + ny * (labelLineLen + r - sectorShape.r);
                let x3 = x2 + (if nx < 0.0 { -1.0 } else { 1.0 } * labelLineLen2);
                let y3 = y2;

                textX = if labelAlignTo.is("edge") {
                    // Adjust textX because text align of edge is opposite
                    if nx < 0.0 { viewLeft + edgeDistance } else { viewLeft + viewWidth - edgeDistance }
                } else {
                    x3 + if nx < 0.0 { -labelDistance } else { labelDistance }
                };
                textY = y3;
                linePoints = Some([[x1, y1], [x2, y2], [x3, y3]]);
            }

            textAlign = match (isLabelInside, labelAlignTo.is("edge"), nx > 0.0) {
                (true, ..) => "center",
                (_, true, true) | (_, false, false) => "right",
                _ => "left",
            };
        }

        let mut labelRotate = 0.0;
        let rotate = labelModel.get("rotate");
        if let Some(rotate) = rotate.as_f64() {
            labelRotate = rotate * (PI / 180.0);
        } else if labelPosition.is("center") {
            labelRotate = 0.0;
        } else if rotate.is("radial") || rotate.as_bool() == Some(true) {
            labelRotate = if nx < 0.0 { -midAngle + PI } else { -midAngle };
        } else if rotate.is("tangential")
            || rotate.is("tangential-noflip") && !labelPosition.is("outside") && !labelPosition.is("outer")
        {
            let mut rad = nx.atan2(ny);
            if rad < 0.0 {
                rad += PI * 2.0;
            }
            let isDown = ny > 0.0;
            if isDown && !rotate.is("tangential-noflip") {
                rad += PI;
            }
            labelRotate = rad - PI;
        }

        hasLabelRotate = labelRotate != 0.0 && !labelRotate.is_nan();

        {
            let mut transformable = label.tfMut();
            transformable.x = textX;
            transformable.y = textY;
            transformable.rotation = labelRotate;
        }

        label.setStyle(&obj! { verticalAlign: "middle" });

        // Not sectorShape the inside label
        if !isLabelInside {
            let textRect = computeLabelGlobalRect(&label);

            labelLayoutList.push(LabelLayout {
                sector: sector.clone(),
                labelLine,
                position: labelPosition,
                len: labelLineLen,
                len2: labelLineLen2,
                minTurnAngle: labelLineModel.get("minTurnAngle").to_number(),
                maxSurfaceAngle: labelLineModel.get("maxSurfaceAngle").to_number(),
                surfaceNormal: Point::new(nx, ny),
                linePoints,
                textAlign,
                labelDistance,
                labelAlignTo,
                edgeDistance,
                bleedMargin,
                rect: textRect,
                unconstrainedWidth: textRect.width,
                labelStyleWidth: label.styleValue("width"),
                targetTextWidth: f64::NAN,
                label,
            });
        } else {
            label.setStyle(&obj! { align: textAlign });
            moveSelectState(&label);
        }
        sector.setTextConfig(&obj! { inside: isLabelInside });
    }

    if !hasLabelRotate && seriesModel.get("avoidLabelOverlap").truthy() {
        avoidOverlap(&mut labelLayoutList, center, r, &viewRect);
    }

    for layout in labelLayoutList {
        let label = &layout.label;
        let notShowLabel = label.tf().x.is_nan() || label.tf().y.is_nan();
        label.setStyle(&obj! { align: layout.textAlign });
        if notShowLabel {
            setNotShow(label);
        }
        moveSelectState(label);

        let Some(labelLine) = &layout.labelLine else { continue };
        match layout.linePoints {
            Some(mut linePoints) if !notShowLabel => {
                limitTurnAngle(&mut linePoints, layout.minTurnAngle);
                limitSurfaceAngle(&mut linePoints, layout.surfaceNormal, layout.maxSurfaceAngle);

                setLabelLinePoints(labelLine, linePoints.to_vec());

                // Set the anchor to the midpoint of sector
                let anchor = linePoints[0].map(Value::Num).to_vec();
                layout.sector.textGuideLineConfig.replace(Some(obj! { anchor: anchor }));
            }
            _ => setNotShow(labelLine),
        }
    }
}
