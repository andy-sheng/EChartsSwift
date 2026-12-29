// Ported from echarts/src/coord/axisAlignTicks.ts — keep in sync with upstream

use std::rc::Rc;

use zrender::core::jsMath::{max as mathMax, round as mathRound};

use super::axisHelper::updateIntervalOrLogScaleForNiceOrAligned;
use super::scaleRawExtentInfo::adoptScaleRawExtentInfoAndPrepare;
use super::Axis;
use crate::scale::helper::{getIntervalPrecision, increaseInterval, intervalScaleEnsureValidExtent};
use crate::scale::{IntervalScaleConfig, Scale, ScaleGetTicksOpt};
use crate::util::number::{getAcceptableTickPrecision, nice, quantity, round, NiceMode};

/// What the loops of `scaleCalcAlign` change
#[derive(Clone, Copy)]
struct Candidate {
    // diff ratio on min not-nice segment. 0 <= t0 < 1
    t0: f64,
    // diff ratio on max not-nice segment. 0 <= t1 < 1
    t1: f64,
    min: f64,
    max: f64,
    interval: f64,
    intervalPrecision: f64,
    maxNice: f64,
    minNice: f64,
}

impl Candidate {
    fn updateMinFromMinNice(&mut self) {
        self.min = round(self.minNice - self.interval * self.t0, self.intervalPrecision);
    }
    fn updateMaxFromMaxNice(&mut self) {
        self.max = round(self.maxNice + self.interval * self.t1, self.intervalPrecision);
    }
    fn updateMinNiceFromMinT0Interval(&mut self) {
        self.minNice =
            if self.t0 != 0.0 { round(self.min + self.interval * self.t0, self.intervalPrecision) } else { self.min };
    }
    fn updateMaxNiceFromMaxT1Interval(&mut self) {
        self.maxNice =
            if self.t1 != 0.0 { round(self.max - self.interval * self.t1, self.intervalPrecision) } else { self.max };
    }

    fn loopIncreaseInterval(&mut self, logBase: Option<f64>, mut cb: impl FnMut(&mut Candidate) -> bool) {
        // Typically this loop runs less than 5 times. But we still
        // use a fail-safe for future changes.
        const LOOP_MAX: usize = 50;
        for _ in 0..LOOP_MAX {
            if cb(self) {
                break;
            }
            self.interval = match logBase {
                // TODO: `mathMax(base, 2)` is a guardcode to avoid infinite loop,
                // but probably it should be guranteed by `LogScale` itself.
                Some(base) => self.interval * mathMax(base, 2.0),
                None => increaseInterval(self.interval),
            };
            self.intervalPrecision = getIntervalPrecision(self.interval);
        }
    }
}

/// NOTE: See the summary of the process of extent determination in the comment of `scaleMapper.setExtent`.
///
/// Both scales must be an interval or log scale.
///
/// @see SCALE_EXTENT_CONSTRUCTION for the full processing flow.
pub fn scaleCalcAlign(targetAxis: &Rc<Axis>, alignToScale: &Scale) {
    let targetScale = &targetAxis.scale;
    let targetAxisModel = targetAxis.model();
    let (Some(targetIntervalStub), Some(alignToScaleLinear)) = (targetScale.interval(), alignToScale.interval()) else {
        return;
    };
    let targetExtentInfo = adoptScaleRawExtentInfoAndPrepare(targetAxis, &targetAxisModel, &targetAxisModel.ecModel());

    // FIXME:
    //  (1) Axis inverse is not considered yet.
    //  (2) `SCALE_EXTENT_KIND_MAPPING` is not considered yet.

    let targetLogScaleBase = targetScale.log().map(|scale| scale.base);
    let isTargetLogScale = targetLogScaleBase.is_some();

    let tickValues = |expandToNicedExtent: bool| -> Vec<f64> {
        let ticks = alignToScaleLinear.getTicks(ScaleGetTicksOpt { expandToNicedExtent, ..Default::default() });
        ticks.iter().map(|tick| tick.value).collect()
    };
    let alignToTicks = tickValues(false);
    let alignToExpNiceTicks = tickValues(true);
    // Ticks length >= 2 even on a blank scale.
    let alignToSegCount = alignToTicks.len() - 1;

    // The Current strategy: Find a proper interval and an extent for the target scale to derive ticks
    // matching exactly to ticks of `alignTo` scale.

    // Adjust min, max based on the extent of alignTo. When min or max is set in alignTo scale
    let mut t0 = 0.0;
    let mut t1 = 0.0;
    let alignToNiceSegCount: f64; // >= 1
    // Consider ticks of `alignTo`, only these cases below may occur:
    if alignToSegCount <= 1 {
        // `alignToTicks` is like:
        //  |--|
        // In this case, we make the corresponding 2 target ticks "nice".
        alignToNiceSegCount = 1.0;
    } else if alignToSegCount == 2 {
        // `alignToTicks` is like:
        //  |-|-----| or
        //  |-----|-| or
        //  |-----|-----|
        // Notices that nice ticks do not necessarily exist in this case.
        // In this case, we choose the larger segment as the "nice segment" and
        // the corresponding target ticks are made "nice".
        let interval0 = (alignToTicks[0] - alignToTicks[1]).abs();
        let interval1 = (alignToTicks[1] - alignToTicks[2]).abs();
        if interval0 == interval1 {
            alignToNiceSegCount = 2.0;
        } else {
            alignToNiceSegCount = 1.0;
            if interval0 < interval1 {
                t0 = interval0 / interval1;
            } else {
                t1 = interval1 / interval0;
            }
        }
    } else {
        // alignToSegCount >= 3
        // `alignToTicks` is like:
        //  |-|-----|-----|-| or
        //  |-----|-----|-| or
        //  |-|-----|-----| or ...
        // At least one nice segment is present, and not-nice segments are only present on
        // the start and/or the end.
        // In this case, ticks corresponding to nice segments are made "nice".
        let alignToInterval = alignToScaleLinear.getConfig().interval;
        let last = alignToSegCount;
        t0 = (1.0 - (alignToTicks[0] - alignToExpNiceTicks[0]) / alignToInterval) % 1.0;
        t1 = (1.0 - (alignToExpNiceTicks[last] - alignToTicks[last]) / alignToInterval) % 1.0;
        let notNice = |t: f64| if t != 0.0 { 1.0 } else { 0.0 };
        alignToNiceSegCount = alignToSegCount as f64 - notNice(t0) - notNice(t1);
    }

    // NOTE:
    //  Consider a case:
    //    dataZoom controls all Y axes;
    //    dataZoom end is 90% (maxFixed: true, dataZoomFixMinMax[0]: true);
    //    but dataZoom start is 0% (minFixed: false, dataZoomFixMinMax[1]: false);
    //  In this case,
    //    - `Interval#calcNiceTicks` only uses `targetExtentInfo.max` as the upper bound, but expand the
    //      lower bound to a "nice" tick and can get an acceptable result.
    //    - `scaleCalcAlign` has to use both `targetExtentInfo.min/max` as the bounds without any expansion,
    //      otherwise the lower bound may become negative unexpectedly, especially for all positive series data.
    let dataZoomFixMinMax = targetExtentInfo.zoomFixMM;
    let hasDataZoomFixMinMax = dataZoomFixMinMax[0] || dataZoomFixMinMax[1];
    let targetMinMaxFixed = targetExtentInfo.fixMM.map(|fixed| fixed || hasDataZoomFixMinMax);
    // MEMO: When only `xxxAxis.min` or `xxxAxis.max` is fixed,
    //  - Even a "nice" interval can be calculated, ticks accumulated based on `min`/`max` can be "nice" only if
    //    `min` or `max` is a "nice" number.
    //  - Generating a "nice" interval may cause the extent have both positive and negative ticks, which may be
    //    not preferable for all positive (very common) or all negative series data. But it can be simply resolved
    //    by specifying `xxxAxis.min: 0`/`xxxAxis.max: 0`, so we do not specially handle this case here.
    //  Therefore, we prioritize generating "nice" interval over preventing from crossing zero.
    //  e.g., if series data are all positive and the max data is `11739`,
    //      If setting `yAxis.max: 'dataMax'`, ticks may be like:
    //          `11739, 8739, 5739, 2739, -1739` (not "nice" enough)
    //      If setting `yAxis.max: 'dataMax', yAxis.min: 0`, ticks may be like:
    //          `11739, 8805, 5870, 2935, 0` (not "nice" enough but may be acceptable)
    //      If setting `yAxis.max: 12000, yAxis.min: 0`, ticks may be like:
    //          `12000, 9000, 6000, 3000, 0` ("nice")

    let targetOldOutermostExtent = targetScale.getExtent();
    let targetOldIntervalExtent = targetIntervalStub.getExtent();
    let targetExtent = intervalScaleEnsureValidExtent(targetOldIntervalExtent, targetMinMaxFixed, false);

    // NaN is `undefined` in upstream. A comparison with it is false.
    let mut result = Candidate {
        t0,
        t1,
        min: f64::NAN,
        max: f64::NAN,
        interval: f64::NAN,
        intervalPrecision: f64::NAN,
        maxNice: f64::NAN,
        minNice: f64::NAN,
    };

    // NOTE: The new calculated `min`/`max` must NOT shrink the original extent; otherwise some series
    // data may be outside of the extent. They can expand the original extent slightly to align with
    // ticks of `alignTo`. In this case, more blank space is added but visually fine.

    if targetMinMaxFixed[0] && targetMinMaxFixed[1] {
        // Both `min` and `max` are specified (via dataZoom or ec option; consider both Cartesian, radar and
        // other possible axes). In this case, "nice" ticks can hardly be calculated, but reasonable ticks should
        // still be calculated whenever possible, especially `intervalPrecision` should be tuned for better
        // appearance and lower cumulative error.

        result.min = targetExtent[0];
        result.max = targetExtent[1];
        result.interval = (result.max - result.min) / (alignToNiceSegCount + t0 + t1);
        // Typically axis pixel extent is ready here. See `create` in `Grid.ts`.
        let axisPxExtent = targetAxis.getExtent();
        // NOTICE: this pxSpan may be not accurate yet due to "outerBounds" logic, but acceptable so far.
        let pxSpan = (axisPxExtent[1] - axisPxExtent[0]).abs();
        // We imperically choose `pxDiffAcceptable` as `0.5 / alignToNiceSegCount` for reduce cumulative
        // error, otherwise a discernible misalign (> 1px) may occur.
        // PENDING: We do not find a acceptable precision for LogScale here.
        //  Theoretically it can be addressed but introduce more complexity. Is it necessary?
        result.intervalPrecision =
            getAcceptableTickPrecision([result.max, result.min], pxSpan, Some(0.5 / alignToNiceSegCount));
        result.updateMinNiceFromMinT0Interval();
        result.updateMaxNiceFromMaxT1Interval();
        if result.intervalPrecision.is_finite() {
            result.interval = round(result.interval, result.intervalPrecision);
        }
    } else {
        // Make a minimal enough `interval`, increase it later.
        // It is a similar logic as `IntervalScale#calcNiceTicks` and `LogScale#calcNiceTicks`.
        // Axis break is not supported, which is guranteed by the caller of this function.
        let targetSpan = targetExtent[1] - targetExtent[0];
        result.interval = if isTargetLogScale {
            mathMax(quantity(targetSpan), 1.0)
        } else {
            nice(targetSpan / alignToNiceSegCount, NiceMode::Min)
        };
        result.intervalPrecision = getIntervalPrecision(result.interval);

        if targetMinMaxFixed[0] {
            result.min = targetExtent[0];
            result.loopIncreaseInterval(targetLogScaleBase, |it| {
                it.updateMinNiceFromMinT0Interval();
                it.maxNice = round(it.minNice + it.interval * alignToNiceSegCount, it.intervalPrecision);
                it.updateMaxFromMaxNice();
                it.max >= targetExtent[1]
            });
        } else if targetMinMaxFixed[1] {
            result.max = targetExtent[1];
            result.loopIncreaseInterval(targetLogScaleBase, |it| {
                it.updateMaxNiceFromMaxT1Interval();
                it.minNice = round(it.maxNice - it.interval * alignToNiceSegCount, it.intervalPrecision);
                it.updateMinFromMinNice();
                it.min <= targetExtent[0]
            });
        } else {
            result.loopIncreaseInterval(targetLogScaleBase, |it| {
                it.minNice = round((targetExtent[0] / it.interval).ceil() * it.interval, it.intervalPrecision);
                it.maxNice = round((targetExtent[1] / it.interval).floor() * it.interval, it.intervalPrecision);
                // NOTE:
                //  - `maxNice - minNice >= -interval` here.
                //  - While `interval` increases, `currIntervalCount` decreases, minimum `-1`.
                let currIntervalCount = mathRound((it.maxNice - it.minNice) / it.interval);
                if currIntervalCount > alignToNiceSegCount {
                    return false;
                }
                let moreCount = alignToNiceSegCount - currIntervalCount;
                // Consider cases that negative tick do not make sense (or vice versa), users can simply
                // specify `xxxAxis.min/max: 0` to avoid negative. But we still automatically handle it
                // for some common cases whenever possible:
                //  - When ec option is `xxxAxis.scale: false` (the default), it is usually unexpected if
                //    negative (or positive) ticks are introduced.
                //  - In LogScale, series data are usually either all > 1 or all < 1, rather than both,
                //    that is, logarithm result is typically either all positive or all negative.
                let mayEnhanceZero = targetExtentInfo.incl0 || isTargetLogScale;
                // `bounds < 0` or `bounds > 0` may require more complex handling, so we only auto handle
                // `bounds === 0`.
                let moreCountPair = if mayEnhanceZero && targetExtent[0] == 0.0 {
                    // 0 has been included in extent and all positive.
                    [0.0, moreCount]
                } else if mayEnhanceZero && targetExtent[1] == 0.0 {
                    // 0 has been included in extent and all negative.
                    [moreCount, 0.0]
                } else {
                    // Try to center ticks in axis space whenever possible, which is especially preferable
                    // in `LogScale`.
                    let lessHalfCount = (moreCount / 2.0).floor();
                    if moreCount % 2.0 == 0.0 {
                        [lessHalfCount, lessHalfCount]
                    } else if (it.min + it.max) < (targetExtent[0] + targetExtent[1]) {
                        [lessHalfCount, lessHalfCount + 1.0]
                    } else {
                        [lessHalfCount + 1.0, lessHalfCount]
                    }
                };
                it.minNice = round(it.minNice - it.interval * moreCountPair[0], it.intervalPrecision);
                it.maxNice = round(it.maxNice + it.interval * moreCountPair[1], it.intervalPrecision);
                it.updateMinFromMinNice();
                it.updateMaxFromMaxNice();
                it.min <= targetExtent[0] && it.max >= targetExtent[1]
            });
        }
    }

    updateIntervalOrLogScaleForNiceOrAligned(
        targetScale,
        targetMinMaxFixed,
        targetOldIntervalExtent,
        [result.min, result.max],
        targetOldOutermostExtent,
        IntervalScaleConfig {
            // NOTE: Even in LogScale, `interval` should not be in log space.
            interval: result.interval,
            // Force ticks count, otherwise cumulative error may cause more unexpected ticks to be generated.
            // Though the overlapping tick labels may be auto-ignored, but probably unexpected, e.g., the min
            // tick label is ignored but the secondary min tick label is shown, which is unexpected when
            // `axis.min` is user-specified or dataZoom-specified.
            intervalCount: Some(alignToNiceSegCount),
            intervalPrecision: Some(result.intervalPrecision),
            niceExtent: Some([result.minNice, result.maxNice]),
        },
    );
}
