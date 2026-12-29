// Ported from echarts/src/coord/axisNiceTicks.ts — keep in sync with upstream

use std::rc::Rc;

use zrender::core::jsMath::max as mathMax;

use super::axisHelper::updateIntervalOrLogScaleForNiceOrAligned;
use super::scaleRawExtentInfo::{adoptScaleExtentKindMapping, adoptScaleRawExtentInfoAndPrepare};
use super::Axis;
use crate::scale::helper::{
    ensureValidSplitNumber, getIntervalPrecision, intervalScaleEnsureValidExtent, intervalScaleNiceTicks,
    isIntervalOrTimeScale, isLogScale,
};
use crate::scale::scaleMapper::Extent;
use crate::scale::{calcNiceForTimeScale, IntervalScaleConfig, Scale, ScaleType};
use crate::util::number::{optionalNumber, quantity, round};

// ------ START: LinearIntervalScaleStub Nice ------

fn calcNiceForIntervalOrLogScale(scale: &Scale, opt: &ScaleCalcNiceMethodOpt) {
    // [CAVEAT]: If updating this impl, need to sync it to `axisAlignTicks.ts`.
    let Some(intervalStub) = scale.interval() else { return };

    let fixMinMax = opt.fixMinMax;
    let oldOutermostExtent = scale.getExtent();
    let oldIntervalExtent = intervalStub.getExtent();

    let newIntervalExtent = intervalScaleEnsureValidExtent(oldIntervalExtent, fixMinMax, opt.containShape);

    intervalStub.setExtent(newIntervalExtent[0], newIntervalExtent[1]);
    let mut newIntervalExtent = intervalStub.getExtent();

    let mut config = if isLogScale(scale) {
        logScaleCalcNiceTicks(newIntervalExtent, opt)
    } else {
        intervalScaleCalcNiceTicks(newIntervalExtent, opt)
    };
    let autoIntervalPrecision = config.intervalPrecision.unwrap_or(f64::NAN);
    let autoInterval = config.interval;

    // When auto calculated interval is not preferable, users are allowed to explicity specify
    // `interval`, `min`, `max` to customize the axis. A typical case is, in angle axis with angle
    // 0 - 360, where the internally calculated interval is not 60-based.
    // NOTICE:
    //  - In `xxxAxis.type: 'log'`, ec option `xxxAxis.interval` requires a logarithm-applied
    //    value rather than a value in the raw scale.
    //  - Follow the historical behavior:
    //    - even `interval` is specified, the scale extent is still expanded based on the auto-calculated
    //      interval.
    //    - No validation to the specified `interval`.
    if let Some(userInterval) = opt.userInterval {
        config.interval = userInterval;
        config.intervalPrecision = Some(getIntervalPrecision(userInterval));
    }

    if !fixMinMax[0] {
        newIntervalExtent[0] =
            round((newIntervalExtent[0] / autoInterval).floor() * autoInterval, autoIntervalPrecision);
    }
    if !fixMinMax[1] {
        newIntervalExtent[1] = round((newIntervalExtent[1] / autoInterval).ceil() * autoInterval, autoIntervalPrecision);
    }
    // Historical behavior.
    if opt.userInterval.is_some() {
        config.niceExtent = Some(newIntervalExtent);
    }

    updateIntervalOrLogScaleForNiceOrAligned(
        scale,
        fixMinMax,
        oldIntervalExtent,
        newIntervalExtent,
        oldOutermostExtent,
        config,
    );
}

// ------ END: LinearIntervalScaleStub Nice ------

// ------ START: IntervalScale Nice ------

fn intervalScaleCalcNiceTicks(extent: Extent, opt: &ScaleCalcNiceMethodOpt) -> IntervalScaleConfig {
    let splitNumber = ensureValidSplitNumber(opt.splitNumber, 5.0);
    // Use the span in the innermost linear space to calculate nice ticks.
    let span = extent[1] - extent[0];

    // By design, the `niceExtent` is inside the original extent
    let nice = intervalScaleNiceTicks(extent, span, splitNumber, opt.minInterval, opt.maxInterval);
    IntervalScaleConfig {
        interval: nice.interval,
        intervalPrecision: Some(nice.intervalPrecision),
        niceExtent: Some(nice.niceTickExtent),
        intervalCount: None,
    }
}

// ------ END: IntervalScale Nice ------

// ------ START: LogScale Nice ------

/// @param intervalExtent Find nice ticks in the "logarithmic space". Notice that "logarithmic space" is a middle
/// space rather than the innermost linear space when axis breaks exist.
fn logScaleCalcNiceTicks(intervalExtent: Extent, opt: &ScaleCalcNiceMethodOpt) -> IntervalScaleConfig {
    // [CAVEAT]: If updating this impl, need to sync it to `axisAlignTicks.ts`.

    let splitNumber = ensureValidSplitNumber(opt.splitNumber, 10.0);
    // But use the span in the innermost linear space to calculate nice ticks.
    let span = intervalExtent[1] - intervalExtent[0];

    // Interval should be integer
    let mut interval = mathMax(quantity(span), 1.0);
    let err = splitNumber / span * interval;
    // Filter ticks to get closer to the desired count.
    if err <= 0.5 {
        // TODO: support other bases other than 10?
        interval *= 10.0;
    }

    let intervalPrecision = getIntervalPrecision(interval);
    // For LogScale, we use a `niceExtent` in the "logarithmic space" rather than
    // the original "pow space", because it is used in `intervalStub.getTicks()` thereafter.
    let niceExtent = [
        round((intervalExtent[0] / interval).ceil() * interval, intervalPrecision),
        round((intervalExtent[1] / interval).floor() * interval, intervalPrecision),
    ];

    IntervalScaleConfig {
        interval,
        intervalPrecision: Some(intervalPrecision),
        niceExtent: Some(niceExtent),
        intervalCount: None,
    }
}

// ------ END: LogScale Nice ------

// ------ START: scaleCalcNice Entry ------

#[derive(Debug, Clone, Copy, Default)]
pub struct ScaleCalcNiceMethodOpt {
    pub splitNumber: Option<f64>,
    pub minInterval: Option<f64>,
    pub maxInterval: Option<f64>,
    pub userInterval: Option<f64>,
    pub fixMinMax: [bool; 2],
    /// upstream: `rawExtentResult.ctnShp`
    pub containShape: bool,
}

/// NOTE: See the summary of the process of extent determination in the comment of `scaleMapper.setExtent`.
///
/// Calculate a "nice" extent and "nice" ticks configs based on the current scale extent and ec options.
/// scale extent will be modified, and config may be set to the scale.
///
/// @see SCALE_EXTENT_CONSTRUCTION for the full processing flow.
pub fn scaleCalcNice(axis: &Rc<Axis>) {
    let scale = &axis.scale;
    let model = axis.model();
    let ecModel = model.ecModel();

    let rawExtentResult = adoptScaleRawExtentInfoAndPrepare(axis, &model, &ecModel);

    let isIntervalOrTime = isIntervalOrTimeScale(scale);
    let number = |key: &str| optionalNumber(&model.get([key]));
    scaleCalcNiceDirectly(
        scale,
        &ScaleCalcNiceMethodOpt {
            splitNumber: number("splitNumber"), // Backward compat - not get('xxx', true).
            fixMinMax: rawExtentResult.fixMM,
            userInterval: number("interval"), // Backward compat - not get('xxx', true).
            minInterval: number("minInterval").filter(|_| isIntervalOrTime),
            maxInterval: number("maxInterval").filter(|_| isIntervalOrTime),
            containShape: rawExtentResult.ctnShp,
        },
    );

    adoptScaleExtentKindMapping(axis, &rawExtentResult, &ecModel);
}

pub fn scaleCalcNiceDirectly(scale: &Scale, opt: &ScaleCalcNiceMethodOpt) {
    match scale.type_() {
        ScaleType::Interval | ScaleType::Log => calcNiceForIntervalOrLogScale(scale, opt),
        ScaleType::Time => calcNiceForTimeScale(scale, opt),
        ScaleType::Ordinal => {}
    }
}

// ------ END: scaleCalcNice Entry ------
