// Ported from echarts/src/coord/cartesian/legacyContainLabel.ts — keep in sync with upstream

use std::rc::Rc;

use zrender::core::BoundingRect;

use super::grid::registerLegacyGridContainLabelImpl;
use crate::coord::axisHelper::makeLabelFormatter;
use crate::coord::{Axis, AxisPosition};
use crate::scale::{ScaleGetTicksOpt, ScaleTick};

pub fn installLegacyGridContainLabel() {
    registerLegacyGridContainLabelImpl(legacyLayOutGridByContained);
}

/// The input gridRect and axes will be modified.
fn legacyLayOutGridByContained(axesList: &[Rc<Axis>], gridRect: &mut BoundingRect) {
    for axis in axesList {
        let axisModel = axis.model();
        if axisModel.get(["axisLabel", "inside"]).truthy() {
            continue;
        }
        let Some(labelUnionRect) = estimateLabelUnionRect(axis) else { continue };
        let margin = axisModel.get(["axisLabel", "margin"]).to_number();
        if axis.isHorizontal() {
            gridRect.height -= labelUnionRect.height + margin;
        } else {
            gridRect.width -= labelUnionRect.width + margin;
        }
        match axis.position {
            AxisPosition::Top => gridRect.y += labelUnionRect.height + margin,
            AxisPosition::Left => gridRect.x += labelUnionRect.width + margin,
            _ => {}
        }
    }
}

/// @return Be `None` if no labels.
fn estimateLabelUnionRect(axis: &Axis) -> Option<BoundingRect> {
    let scale = &axis.scale;

    if !axis.model().get(["axisLabel", "show"]).truthy() || scale.isBlank() {
        return None;
    }

    let categoryScaleExtent = scale.getExtent();

    // Optimize for large category data, avoid call `getTicks()`.
    let realNumberScaleTicks = if scale.ordinal().is_some() { None } else { Some(scale.getTicks(ScaleGetTicksOpt::default())) };
    let tickCount = match (scale.ordinal(), &realNumberScaleTicks) {
        (Some(scale), _) => scale.count().max(0.0) as usize,
        (None, ticks) => ticks.as_ref().map_or(0, Vec::len),
    };

    let axisLabelModel = axis.getLabelModel();
    let labelFormatter = makeLabelFormatter(axis);
    let rotate = axisLabelModel.get("rotate").or_falsy(0.0).to_number();

    let mut rect: Option<BoundingRect> = None;
    // Simple optimization for large amount of category labels
    let step = if tickCount > 40 { tickCount.div_ceil(40) } else { 1 };
    for i in (0..tickCount).step_by(step) {
        let label = match &realNumberScaleTicks {
            Some(ticks) => labelFormatter(&ticks[i], i),
            None => labelFormatter(&ScaleTick::new(categoryScaleExtent[0] + i as f64), i),
        };
        let unrotatedSingleRect = axisLabelModel.getTextRect(&label);
        let singleRect = rotateTextRect(&unrotatedSingleRect, rotate);

        match &mut rect {
            Some(rect) => rect.union(&singleRect),
            None => rect = Some(singleRect),
        }
    }

    rect
}

fn rotateTextRect(textRect: &BoundingRect, rotate: f64) -> BoundingRect {
    let rotateRadians = rotate * std::f64::consts::PI / 180.0;
    let beforeWidth = textRect.width;
    let beforeHeight = textRect.height;
    let afterWidth = beforeWidth * rotateRadians.cos().abs() + (beforeHeight * rotateRadians.sin()).abs();
    let afterHeight = beforeWidth * rotateRadians.sin().abs() + (beforeHeight * rotateRadians.cos()).abs();
    BoundingRect::new(textRect.x, textRect.y, afterWidth, afterHeight)
}
