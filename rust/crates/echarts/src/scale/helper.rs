// Ported from echarts/src/scale/helper.ts — keep in sync with upstream

use zrender::core::jsMath::{pow as mathPow, round as mathRound};

use super::{OrdinalScale, Scale, ScaleTick, ScaleType};
use crate::util::model::isValidNumberForExtent;
use crate::util::number::{getPrecision, nice, quantityExponent, round, NiceMode};

type Extent = [f64; 2];

pub fn isIntervalOrLogScale(scale: &Scale) -> bool {
    matches!(scale.type_(), ScaleType::Interval | ScaleType::Log)
}

pub fn isIntervalOrTimeScale(scale: &Scale) -> bool {
    matches!(scale.type_(), ScaleType::Interval | ScaleType::Time)
}

pub fn isIntervalScale(scale: &Scale) -> bool {
    scale.type_() == ScaleType::Interval
}

pub fn isTimeScale(scale: &Scale) -> bool {
    scale.type_() == ScaleType::Time
}

pub fn isLogScale(scale: &Scale) -> bool {
    scale.type_() == ScaleType::Log
}

pub fn isOrdinalScale(scale: &Scale) -> bool {
    scale.type_() == ScaleType::Ordinal
}

#[derive(Debug, Clone, Copy)]
pub struct IntervalScaleNiceTicksResult {
    pub interval: f64,
    pub intervalPrecision: f64,
    pub niceTickExtent: Extent,
}

/// @param extent Both extent[0] and extent[1] should be valid number.
///               Should be extent[0] < extent[1].
/// @param splitNumber splitNumber should be >= 1.
pub fn intervalScaleNiceTicks(
    extent: Extent,
    spanWithBreaks: f64,
    splitNumber: f64,
    minInterval: Option<f64>,
    maxInterval: Option<f64>,
) -> IntervalScaleNiceTicksResult {
    let mut interval = nice(spanWithBreaks / splitNumber, NiceMode::Round);
    if let Some(minInterval) = minInterval.filter(|minInterval| interval < *minInterval) {
        interval = minInterval;
    }
    if let Some(maxInterval) = maxInterval.filter(|maxInterval| interval > *maxInterval) {
        interval = maxInterval;
    }
    let precision = getIntervalPrecision(interval);
    IntervalScaleNiceTicksResult {
        interval,
        intervalPrecision: precision,
        // Niced extent inside original extent
        niceTickExtent: [
            round((extent[0] / interval).ceil() * interval, precision),
            round((extent[1] / interval).floor() * interval, precision),
        ],
    }
}

/// The input `niceInterval` should be generated
/// from `nice` method in `src/util/number.ts`, or
/// from `increaseInterval` itself.
pub fn increaseInterval(niceInterval: f64) -> f64 {
    let exponent = quantityExponent(niceInterval);
    // No rounding error in Math.pow(10, integer).
    let exp10 = mathPow(10.0, exponent);
    // Fix IEEE 754 float rounding error
    let f = mathRound(niceInterval / exp10);
    let f = if f == 0.0 || f.is_nan() {
        1.0
    } else if f == 2.0 {
        3.0
    } else if f == 3.0 {
        5.0
    } else {
        // f is 1 or 5
        f * 2.0
    };
    // Fix IEEE 754 float rounding error
    round(f * exp10, -exponent)
}

pub fn getIntervalPrecision(niceInterval: f64) -> f64 {
    // Tow more digital for tick.
    // NOTE: `2` was introduced in commit `af2a2a9f6303081d7c3b52f0a38add07b4c6e0c7`;
    // it works on "nice" interval, but seems not necessarily mathematically required.
    getPrecision(niceInterval) + 2.0
}

/// Lookup table to avoid rounding error - if the value before transformed is in `lookup.from[i]`,
/// return `lookup.to[i]` directly without transform.
/// Rounding errors typically arise in logarithm transform, which can cause the tick to be displayed
/// like `5.999999999999999` when it is expected to be `6`.
#[derive(Debug, Clone, Default)]
pub struct Lookup {
    pub from: Vec<f64>,
    pub to: Vec<f64>,
}

/// NOTE:
///  - If `val` is `NaN`, return `NaN`.
///  - If `val` is `0`, return `-Infinity`.
///  - If `val` is negative, return `NaN`.
///
/// @see `DataStore#getDataExtent` It handles non-positive values for logarithm scale.
pub fn logScaleLogTick(val: f64, base: f64) -> f64 {
    // NOTE:
    //  - rounding error may happen above, typically expecting `log10(1000)` but actually
    //    getting `2.9999999999999996`, but generally it does not matter since they are not
    //    used to display.
    //  - Consider backward compatibility and other log bases, do not use `Math.log10`.
    val.ln() / base.ln()
}

/// Cumulative rounding errors cause the logarithm operation to become non-invertible by simply exponentiation.
///  - `Math.pow(10, integer)` itself has no rounding error. But,
///  - If `linearTickVal` is generated internally by `calcNiceTicks`, it may be still "not nice" (not an integer)
///    when it is `extent[i]`.
///  - If `linearTickVal` is generated outside (e.g., by `scaleCalcAlign`) and set by `setExtent`,
///    `logScaleLogTick` may already have introduced rounding errors even for "nice" values.
/// But invertible is required when the original `extent[i]` need to be respected, or "nice" ticks need to be
/// displayed instead of something like `5.999999999999999`, which is addressed in this function.
/// See also `#4158`.
///
/// \[CAUTION]:
///  Monotonicity may be broken on extent ends - callers must make sure it does not matter.
///
/// @param linearTickVal `tickVal` should be in the linear space.
pub fn logScalePowTick(linearTickVal: f64, base: f64, lookup: Option<&Lookup>) -> f64 {
    let known = lookup.and_then(|lookup| Some(lookup.to[lookup.from.iter().position(|from| *from == linearTickVal)?]));
    known.unwrap_or_else(|| mathPow(base, linearTickVal))
}

/// For `IntervalScale`, convert `rawExtent` to:
///  - Be no non-finite number.
///  - Be `extent[0] < extent[1]`- no equal; otherwise, additional handling is required
///    in "nice" and "align" ticks.
///
/// @param containShapeRequired If `containShape`, the extent must be evenly distributed to both sides;
///     otherwise, shape (e.g., bars) may be overflow and clipped.
pub fn intervalScaleEnsureValidExtent(rawExtent: Extent, fixMinMax: [bool; 2], containShapeRequired: bool) -> Extent {
    let mut extent = rawExtent;

    // PENDING:
    //  This implementation is not rigorous, but has long been in use.

    // If extent start and end are same, expand them
    if extent[0] == extent[1] {
        if extent[0] != 0.0 {
            // Expand extent
            // Note that extents can be both negative. See #13154
            let expandSize = extent[0].abs();
            // In the fowllowing case
            //      Axis has been fixed max 100
            //      Plus data are all 100 and axis extent are [100, 100].
            // Extend to the both side will cause expanded max is larger than fixed max.
            // So only expand to the smaller side.
            if !fixMinMax[1] {
                extent[1] += expandSize / 2.0;
            }
            extent[0] -= expandSize / 2.0;
        } else {
            if containShapeRequired {
                extent[0] = -1.0;
            }
            extent[1] = 1.0;
        }
    }
    // For example, if there are no series data, extent may be `[Infinity, -Infinity]` here.
    if !isValidNumberForExtent(extent[0]) || !isValidNumberForExtent(extent[1]) {
        extent = [0.0, 1.0];
    }
    if extent[1] < extent[0] {
        extent.reverse();
    }

    extent
}

pub fn extentDiffers(extent1: Extent, extent2: Extent) -> [bool; 2] {
    [extent1[0] != extent2[0], extent1[1] != extent2[1]]
}

pub fn ensureValidSplitNumber(rawSplitNumber: Option<f64>, defaultSplitNumber: f64) -> f64 {
    let splitNumber = rawSplitNumber.filter(|n| *n != 0.0 && !n.is_nan()).unwrap_or(defaultSplitNumber);
    mathRound(splitNumber.max(1.0))
}

/// NOTE: The result can have only one item, e.g., when `extent[0] === extent[1]`
/// and `categoryInterval === 0`.
///
/// @param categoryInterval is the number part of `CategoryTickLabelSplitIntervalOption`.
/// @param addItem (tick, isExtentBoundary)
pub fn ordinalScaleCreateTicks(
    ordinalScale: &OrdinalScale,
    categoryInterval: f64,
    mut addItem: impl FnMut(ScaleTick, bool),
) {
    let extent = ordinalScale.getExtent();
    let mut startTick = extent[0];
    let tickCount = ordinalScale.count();
    let categoryInterval = if categoryInterval.is_nan() { 0.0 } else { categoryInterval };
    let step = (categoryInterval + 1.0).max(1.0);

    // Calculate start tick based on zero if possible to keep label consistent
    // while zooming and moving while interval > 0. Otherwise the selection
    // of displayable ticks and symbols probably keep changing.
    if startTick != 0.0 && step > 1.0 && tickCount / step > 2.0 {
        startTick = mathRound((startTick / step).ceil() * step);
    }

    let mut addItemInternally = |tickValue: f64, offInterval: bool, isExtentBoundary: bool| {
        addItem(ScaleTick { value: tickValue, offInterval, ..ScaleTick::default() }, isExtentBoundary);
    };

    // min max labels may be excluded if `startTick > 0`, but they should be always
    // included and the label display strategy is adopted uniformly later in `AxisBuilder`.
    if startTick != extent[0] {
        addItemInternally(extent[0], true, true);
    }

    let mut tickValue = startTick;
    while tickValue <= extent[1] {
        addItemInternally(tickValue, false, tickValue == extent[0] || tickValue == extent[1]);
        tickValue += step;
    }

    if tickValue - step != extent[1] {
        addItemInternally(extent[1], true, true);
    }
}
