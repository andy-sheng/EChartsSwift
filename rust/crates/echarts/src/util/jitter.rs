// Ported from echarts/src/util/jitter.ts — keep in sync with upstream

use std::cell::RefCell;

use zrender::core::platform;

use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt};
use crate::coord::cartesian::COORD_SYS_TYPE_CARTESIAN_2D;
use crate::coord::Axis;
use crate::model::SeriesModel;
use crate::scale::helper::isOrdinalScale;
use crate::scale::ScaleType;

// TODO: single axis (`COORD_SYS_TYPE_SINGLE` of `coord/single/AxisModel.ts`)
pub const COORD_SYS_TYPE_SINGLE: &str = "single";

pub fn needFixJitter(seriesModel: &SeriesModel, axis: &Axis) -> bool {
    let coordinateSystem = seriesModel.coordinateSystem();
    let coordType = coordinateSystem.as_ref().map(|coordinateSystem| coordinateSystem.type_());
    let baseAxis = coordinateSystem.as_ref().and_then(|coordinateSystem| coordinateSystem.getBaseAxis());
    let scaleType = baseAxis.map(|baseAxis| baseAxis.scale.type_());
    let seriesValid = coordType == Some(COORD_SYS_TYPE_CARTESIAN_2D) && scaleType == Some(ScaleType::Ordinal)
        || coordType == Some(COORD_SYS_TYPE_SINGLE);

    let axisValid = axis.model().get("jitter").to_number() > 0.0;
    seriesValid && axisValid
}

pub struct JitterData {
    pub fixedCoord: f64,
    pub floatCoord: f64,
    pub r: f64,
}

#[derive(Default)]
struct JitterInner {
    items: RefCell<Vec<JitterData>>,
}

/// Fix jitter for overlapping data points.
///
/// @param fixedAxis The axis whose coord doesn't change with jitter.
/// @param fixedCoord The coord of fixedAxis.
/// @param floatCoord The coord of the other axis, which should be changed with jittering.
/// @param radius The radius of the data point, considering the symbol is a circle.
/// @returns updated floatCoord.
pub fn fixJitter(fixedAxis: &Axis, fixedCoord: f64, floatCoord: f64, radius: f64) -> f64 {
    // TODO: single axis. Until it is ported, every axis here is an `Axis2D`.
    {
        let scaleType = fixedAxis.scale.type_();
        if scaleType != ScaleType::Ordinal {
            return floatCoord;
        }
    }
    let axisModel = fixedAxis.model();
    let jitter = axisModel.get("jitter").to_number();
    // Not `jitter <= 0.0`: NaN has to return as well.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    if !(jitter > 0.0) {
        return floatCoord;
    }
    let jitterOverlap = axisModel.get("jitterOverlap").truthy();
    let jitterMargin = axisModel.get("jitterMargin").or_falsy(0.0).to_number();
    // Get band width to limit jitter range
    let bandWidth = isOrdinalScale(&fixedAxis.scale)
        .then(|| calcBandWidth(fixedAxis, CalculateBandWidthOpt::default()).w);
    if jitterOverlap {
        return fixJitterIgnoreOverlaps(floatCoord, jitter, bandWidth, radius);
    }
    fixJitterAvoidOverlaps(fixedAxis, fixedCoord, floatCoord, radius, jitter, jitterMargin)
}

fn fixJitterIgnoreOverlaps(floatCoord: f64, jitter: f64, bandWidth: Option<f64>, radius: f64) -> f64 {
    // Don't clamp single axis
    let Some(bandWidth) = bandWidth else {
        return floatCoord + (platform::random() - 0.5) * jitter;
    };
    let maxJitter = bandWidth - radius * 2.0;
    let actualJitter = zrender::core::jsMath::min(zrender::core::jsMath::max(0.0, jitter), maxJitter);
    floatCoord + (platform::random() - 0.5) * actualJitter
}

fn fixJitterAvoidOverlaps(
    fixedAxis: &Axis, fixedCoord: f64, floatCoord: f64, radius: f64, jitter: f64, margin: f64,
) -> f64 {
    let store = fixedAxis.inner::<JitterInner>();
    let mut items = store.items.borrow_mut();

    // Try both positive and negative directions, choose the one with smaller movement
    let overlapA = placeJitterOnDirection(&items, fixedCoord, floatCoord, radius, jitter, margin, 1.0);
    let overlapB = placeJitterOnDirection(&items, fixedCoord, floatCoord, radius, jitter, margin, -1.0);
    let minFloat = if (overlapA - floatCoord).abs() < (overlapB - floatCoord).abs() { overlapA } else { overlapB };

    // Clamp only category axis
    let bandWidth = isOrdinalScale(&fixedAxis.scale)
        .then(|| calcBandWidth(fixedAxis, CalculateBandWidthOpt::default()).w);
    let distance = (minFloat - floatCoord).abs();

    if distance > jitter / 2.0 || bandWidth.is_some_and(|bandWidth| bandWidth != 0.0 && distance > bandWidth / 2.0 - radius) {
        // If the new item is moved too far, then give up.
        // Fall back to random jitter.
        return fixJitterIgnoreOverlaps(floatCoord, jitter, bandWidth, radius);
    }

    // Add new point to array
    items.push(JitterData { fixedCoord, floatCoord: minFloat, r: radius });

    minFloat
}

fn placeJitterOnDirection(
    items: &[JitterData], fixedCoord: f64, floatCoord: f64, radius: f64, jitter: f64, margin: f64, direction: f64,
) -> f64 {
    let mut y = floatCoord;

    // Check all existing items for overlap and find the maximum adjustment needed
    let mut i = 0;
    while i < items.len() {
        let item = &items[i];
        let dx = fixedCoord - item.fixedCoord;
        let dy = y - item.floatCoord;
        let d2 = dx * dx + dy * dy;
        let r = radius + item.r + margin;

        if d2 < r * r {
            // Has overlap, calculate required adjustment
            let requiredY = item.floatCoord + (r * r - dx * dx).sqrt() * direction;

            // Check if this adjustment would move too far
            if (requiredY - floatCoord).abs() > jitter / 2.0 {
                return f64::MAX; // Give up
            }

            // Update y only when it's larger to the center
            if direction == 1.0 && requiredY > y || direction == -1.0 && requiredY < y {
                y = requiredY;
                // Loop from the start again
                i = 0; // Reset index to recheck all items
                continue; // Recalculate with the new y position
            }
        }
        i += 1;
    }

    y
}
