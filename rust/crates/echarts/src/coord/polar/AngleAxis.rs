// Ported from echarts/src/coord/polar/AngleAxis.ts — keep in sync with upstream
//! What the angle axis has in addition to `Axis`. (The other method that it overrides is in `Axis::pointToData`.)

use std::cell::Cell;

use jsvalue::num_to_string;
use zrender::contain::text as textContain;
use zrender::core::jsMath::max as mathMax;

use crate::coord::Axis;

#[derive(Default)]
struct Inner {
    lastAutoInterval: Cell<Option<f64>>,
    lastTickCount: Cell<Option<f64>>,
}

/// Only be called in category axis.
/// Angle axis uses text height to decide interval
///
/// @override
/// @return {number} Auto interval for cateogry axis tick and label
pub fn calculateCategoryInterval(axis: &Axis) -> f64 {
    let labelModel = axis.getLabelModel();

    let Some(ordinalScale) = axis.scale.ordinal() else { return 0.0 };
    let ordinalExtent = axis.scale.getExtent();
    // Providing this method is for optimization:
    // avoid generating a long array by `getTicks`
    // in large category data case.
    let tickCount = ordinalScale.count();

    if ordinalExtent[1] - ordinalExtent[0] < 1.0 {
        return 0.0;
    }

    let tickValue = ordinalExtent[0];
    let unitSpan = axis.dataToCoord(tickValue + 1.0, false) - axis.dataToCoord(tickValue, false);
    let unitH = unitSpan.abs();

    // Not precise, just use height as text width
    // and each distance from axis line yet.
    let rect =
        textContain::getBoundingRect(&num_to_string(tickValue), &labelModel.getFont(), Some("center"), Some("top"));
    let maxH = mathMax(rect.height, 7.0);

    let mut dh = maxH / unitH;
    // 0/0 is NaN, 1/0 is Infinity.
    if dh.is_nan() {
        dh = f64::INFINITY;
    }
    let mut interval = mathMax(0.0, dh.floor());

    let cache = axis.model().inner::<Inner>();

    // Use cache to keep interval stable while moving zoom window,
    // otherwise the calculated interval might jitter when the zoom
    // window size is close to the interval-changing size.
    match (cache.lastAutoInterval.get(), cache.lastTickCount.get()) {
        (Some(lastAutoInterval), Some(lastTickCount))
            if (lastAutoInterval - interval).abs() <= 1.0
                && (lastTickCount - tickCount).abs() <= 1.0
                // Always choose the bigger one, otherwise the critical
                // point is not the same when zooming in or zooming out.
                && lastAutoInterval > interval =>
        {
            interval = lastAutoInterval;
        }
        // Only update cache if cache not used, otherwise the
        // changing of interval is too insensitive.
        _ => {
            cache.lastTickCount.set(Some(tickCount));
            cache.lastAutoInterval.set(Some(interval));
        }
    }

    interval
}
