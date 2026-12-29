// Ported from echarts/src/label/sectorLabel.ts — keep in sync with upstream

use std::f64::consts::PI;

use jsvalue::{obj, Object, Value};
use zrender::contain::text::TextPositionCalculationResult;
use zrender::core::BoundingRect;
use zrender::graphic::shape::SectorShape;
use zrender::{El, ElementHooks};

use crate::util::shape::sausage::SausageShape;

/// The shape of a sector or of a sausage
#[derive(Debug, Clone, Copy)]
pub struct SectorLike {
    pub cx: f64,
    pub cy: f64,
    pub r0: f64,
    pub r: f64,
    pub startAngle: f64,
    pub endAngle: f64,
    pub clockwise: bool,
}

impl SectorLike {
    pub fn ofElement(sector: &El) -> Option<SectorLike> {
        if let Some(shape) = sector.shape::<SausageShape>() {
            let SausageShape { cx, cy, r0, r, startAngle, endAngle, clockwise } = *shape;
            return Some(SectorLike { cx, cy, r0, r, startAngle, endAngle, clockwise });
        }
        let shape = sector.shape::<SectorShape>()?;
        let SectorShape { cx, cy, r0, r, startAngle, endAngle, clockwise, .. } = *shape;
        Some(SectorLike { cx, cy, r0, r, startAngle, endAngle, clockwise })
    }
}

/// Of the name of the position to the `SectorTextPosition`, like `startArc` and `insideEndAngle`
pub type PositionMapping = fn(&str) -> &str;

/// The hooks of a sector with the method `calculateTextPosition`.
///
/// upstream: `createSectorCalculateTextPosition`
pub struct SectorCalculateTextPosition {
    pub positionMapping: PositionMapping,
    /// If has round cap on two ends. If so, label should have an extra offset
    pub isRoundCap: bool,
}

impl ElementHooks for SectorCalculateTextPosition {
    fn calculateTextPosition(
        &self, el: &El, opts: &Object, _: &BoundingRect,
    ) -> Option<TextPositionCalculationResult> {
        let textPosition = opts.at("position").as_str().filter(|position| !position.is_empty())?;

        let mappedSectorPosition = (self.positionMapping)(textPosition);
        let distance = opts.at("distance");
        let distance = if distance.is_nullish() { 5.0 } else { distance.to_number() };
        let SectorLike { cx, cy, r0, r, startAngle, endAngle, .. } = SectorLike::ofElement(el)?;
        let middleR = (r + r0) / 2.0;
        let middleAngle = (startAngle + endAngle) / 2.0;
        let extraDist = if self.isRoundCap { (r - r0).abs() / 2.0 } else { 0.0 };

        let onArc = |radius: f64| [cx + radius * middleAngle.cos(), cy + radius * middleAngle.sin()];
        let besideAngle = |angle: f64, distance: f64, isEnd: bool| {
            [
                cx + middleR * angle.cos() + adjustAngleDistanceX(angle, distance, isEnd),
                cy + middleR * angle.sin() + adjustAngleDistanceY(angle, distance, isEnd),
            ]
        };

        let ([x, y], align, verticalAlign) = match mappedSectorPosition {
            "startArc" => (onArc(r0 - distance), "center", "top"),
            "insideStartArc" => (onArc(r0 + distance), "center", "bottom"),
            "startAngle" => (besideAngle(startAngle, distance + extraDist, false), "right", "middle"),
            "insideStartAngle" => (besideAngle(startAngle, -distance + extraDist, false), "left", "middle"),
            "middle" => (onArc(middleR), "center", "middle"),
            "endArc" => (onArc(r + distance), "center", "bottom"),
            "insideEndArc" => (onArc(r - distance), "center", "top"),
            "endAngle" => (besideAngle(endAngle, distance + extraDist, true), "left", "middle"),
            "insideEndAngle" => (besideAngle(endAngle, -distance + extraDist, true), "right", "middle"),
            _ => return None,
        };
        Some(TextPositionCalculationResult { x, y, align: Some(align), verticalAlign: Some(verticalAlign) })
    }
}

pub fn setSectorTextRotation(
    sector: &El, textPosition: &Value, positionMapping: PositionMapping, rotateType: &Value,
) {
    let setRotation = |rotation: f64| sector.setTextConfig(&obj! { rotation: rotation });
    if let Some(rotateType) = rotateType.as_f64() {
        // user-set rotation
        return setRotation(rotateType);
    } else if textPosition.as_array().is_some() {
        // user-set position, use 0 as auto rotation
        return setRotation(0.0);
    }

    let Some(shape) = SectorLike::ofElement(sector) else { return };
    let [startAngle, endAngle] =
        if shape.clockwise { [shape.startAngle, shape.endAngle] } else { [shape.endAngle, shape.startAngle] };
    let middleAngle = (startAngle + endAngle) / 2.0;

    let mappedSectorPosition = positionMapping(textPosition.as_str().unwrap_or_default());
    let anchorAngle = match mappedSectorPosition {
        "startArc" | "insideStartArc" | "middle" | "insideEndArc" | "endArc" => middleAngle,

        "startAngle" | "insideStartAngle" => startAngle,

        "endAngle" | "insideEndAngle" => endAngle,

        _ => return setRotation(0.0),
    };

    let mut rotate = PI * 1.5 - anchorAngle;
    // TODO: labels with rotate > Math.PI / 2 should be rotate another
    // half round flipped to increase readability. However, only middle
    // position supports this for now, because in other positions, the
    // anchor point is not at the center of the text, so the positions
    // after rotating is not as expected.
    if mappedSectorPosition == "middle" && rotate > PI / 2.0 && rotate < PI * 1.5 {
        rotate -= PI;
    }

    setRotation(rotate);
}

fn adjustAngleDistanceX(angle: f64, distance: f64, isEnd: bool) -> f64 {
    distance * angle.sin() * if isEnd { -1.0 } else { 1.0 }
}

fn adjustAngleDistanceY(angle: f64, distance: f64, isEnd: bool) -> f64 {
    distance * angle.cos() * if isEnd { 1.0 } else { -1.0 }
}
