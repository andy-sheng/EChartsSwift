// Ported from echarts/src/scale/Interval.ts — keep in sync with upstream

use std::cell::Cell;

use jsvalue::Value;
use zrender::core::jsMath::round as mathRound;

use super::helper::getIntervalPrecision;
use super::break_::{getScaleBreakHelper, ParsedAxisBreak};
use super::scaleMapper::{BreakOrLinearMapper, Extent};
use super::{BreakTicks, ScaleExtentKind, ScaleGetTicksOpt, ScaleTick};
use crate::util::format::addCommas;
use crate::util::number::{getPrecision, round, roundToString};

#[derive(Debug, Clone, Copy, Default)]
pub struct IntervalScaleConfig {
    /// Step of ticks.
    pub interval: f64,
    pub intervalPrecision: Option<f64>,
    /// `intervalCount` effectively specifies the number of "nice segments". This is for special cases,
    /// such as `alignTicks: true` and min max are fixed. In this case, `_interval` may be specified with
    /// a "not-nice" value and needs to be rounded with `_intervalPrecision` for better appearance. Then
    /// merely accumulating `_interval` may generate incorrect number of ticks due to cumulative errors.
    /// So `_intervalCount` is required to specify the expected nice ticks number.
    /// Should ensure `_intervalCount >= -1`,
    ///  where `-1` means no nice tick (e.g., `_extent: [5.2, 5.8], _interval: 1`),
    ///  and `0` means only one nice tick (e.g., `_extent: [5, 5.8], _interval: 1`).
    pub intervalCount: Option<f64>,
    /// Should ensure:
    ///  `_extent[0] <= _niceExtent[0] && _niceExtent[1] <= _extent[1]`
    /// But NOTICE:
    ///  `_niceExtent[0] - _niceExtent[1] <= _interval`, rather than always `< 0`,
    ///  because `_niceExtent` is typically calculated by
    ///  `[ Math.ceil(_extent[0] / _interval) * _interval, Math.floor(_extent[1] / _interval) * _interval ]`.
    ///  e.g., `_extent: [5.2, 5.8]` with interval `1` will get `_niceExtent: [6, 5]`.
    ///  e.g., `_extent: [5, 5.8]` with interval `1` will get `_niceExtent: [5, 5]`.
    ///  e.g., `_extent: [5.7, 5.7]` with interval `1` will get `_niceExtent: [6, 5]`.
    pub niceExtent: Option<Extent>,
}

pub struct IntervalScale {
    pub(super) mapper: BreakOrLinearMapper,
    _cfg: Cell<IntervalScaleConfig>,
}

impl Default for IntervalScale {
    fn default() -> Self {
        IntervalScale::new(Vec::new())
    }
}

/// `Scale#parse` (and its overrids) are typically applied at the axis values input
/// in echarts option. e.g., `axis.min/max`, `dataZoom.min/max`, etc.
/// but `series.data` is not included, which uses `dataValueHelper.ts`#`parseDataValue`.
///
/// We perform actual parse to ensure its `number` type here. The parsing rule
/// follows the series data parsing rule (`dataValueHelper.ts`#`parseDataValue`)
/// and maintains compatibility as much as possible (thus a more strict parsing
/// `number.ts`#`numericToNumber` is not used here.)
pub fn parse(val: &Value) -> f64 {
    // If string (like '-'), using '+' parse to NaN
    // If object, also parse to NaN
    if val.is_nullish() || val.is("") { f64::NAN } else { val.to_number() }
}

impl IntervalScale {
    pub fn new(breakParsed: Vec<ParsedAxisBreak>) -> IntervalScale {
        let cfg = IntervalScaleConfig { intervalPrecision: Some(2.0), ..IntervalScaleConfig::default() };
        IntervalScale { mapper: BreakOrLinearMapper::new(breakParsed), _cfg: Cell::new(cfg) }
    }

    pub fn getConfig(&self) -> IntervalScaleConfig {
        self._cfg.get()
    }

    pub fn setConfig(&self, mut cfg: IntervalScaleConfig) {
        // Dropped the auto calculated niceExtent and use user-set extent.
        // We assume users want to set both interval and extent to get a better result.
        cfg.niceExtent = cfg.niceExtent.or(Some(self.mapper.getExtent()));
        cfg.intervalPrecision = cfg.intervalPrecision.or_else(|| Some(getIntervalPrecision(cfg.interval)));
        self._cfg.set(cfg);
    }

    pub fn getExtent(&self) -> Extent {
        self.mapper.getExtent()
    }

    pub fn setExtent(&self, start: f64, end: f64) {
        self.mapper.setExtent2(ScaleExtentKind::Effective, start, end);
    }

    /// The span in the innermost linear space, @see `getScaleLinearSpanEffective`
    pub fn linearSpanEffective(&self) -> f64 {
        self.mapper.linearSpanEffective()
    }

    fn precision(&self) -> f64 {
        self._cfg.get().intervalPrecision.unwrap_or(2.0)
    }

    /// In ascending order.
    pub fn getTicks(&self, opt: ScaleGetTicksOpt) -> Vec<ScaleTick> {
        let cfg = self._cfg.get();
        let interval = cfg.interval;
        let extent = self.mapper.getExtent();
        let intervalPrecision = self.precision();

        let mut ticks: Vec<ScaleTick> = Vec::new();
        // If interval is 0, return [];
        if interval == 0.0 || interval.is_nan() {
            return ticks;
        }
        let brk = getScaleBreakHelper().zip(self.mapper.brk());

        if let (BreakTicks::OnlyBreak, Some((helper, brk))) = (opt.breakTicks, brk) {
            (helper.addBreaksToTicks)(&mut ticks, brk.breaks(), extent, None);
            return ticks;
        }

        let niceExtent = cfg.niceExtent.unwrap_or(extent);

        // [CAVEAT]: If changing this logic, must sync it to `axisAlignTicks.ts`.

        // A fail-safe is required since `interval` can be user specified, or for the case
        // that using dataZoom toolbox and zoom repeatedly.
        let safeLimit = 3000;

        if extent[0] < niceExtent[0] {
            ticks.push(ScaleTick::new(if opt.expandToNicedExtent {
                round(niceExtent[0] - interval, intervalPrecision)
            } else {
                extent[0]
            }));
        }

        let estimateNiceMultiple = |tickVal: f64, targetTick: f64| mathRound((targetTick - tickVal) / interval);

        let mut tick = niceExtent[0];
        let mut niceTickIdx = 0.0;
        loop {
            // Consider case `_extent: [5.2, 5.8], _niceExtent: [6, 5], interval: 1`,
            //  `_intervalCount` makes sense iff `-1`.
            // Consider case `_extent: [5, 5.8], _niceExtent: [5, 5], interval: 1`,
            //  `_intervalCount` makes sense iff `0`.
            match cfg.intervalCount {
                None => {
                    if tick > niceExtent[1] || !tick.is_finite() || !niceExtent[1].is_finite() {
                        break;
                    }
                }
                Some(intervalCount) => {
                    // nice ticks number should be `intervalCount + 1`
                    if niceTickIdx > intervalCount {
                        break;
                    }
                    // Consider cumulative error, especially caused by rounding, the last nice
                    // `tick` may be less than or greater than `niceExtent[1]` slightly.
                    tick = tick.min(niceExtent[1]);
                    if niceTickIdx == intervalCount {
                        tick = niceExtent[1];
                    }
                }
            }

            ticks.push(ScaleTick::new(tick));

            // Avoid rounding error
            tick = round(tick + interval, intervalPrecision);

            if let Some((_, brk)) = brk {
                let moreMultiple = brk.calcNiceTickMultiple(tick, &estimateNiceMultiple);
                if moreMultiple >= 0.0 {
                    tick = round(tick + moreMultiple * interval, intervalPrecision);
                }
            }

            if ticks.last().is_some_and(|last| tick == last.value) {
                // Consider out of safe float point, e.g.,
                // -3711126.9907707 + 2e-10 === -3711126.9907707
                break;
            }
            if ticks.len() > safeLimit {
                return Vec::new();
            }
            niceTickIdx += 1.0;
        }

        // Consider this case: the last item of ticks is smaller
        // than niceExtent[1] and niceExtent[1] === extent[1].
        let lastNiceTick = ticks.last().map_or(niceExtent[1], |tick| tick.value);
        if extent[1] > lastNiceTick {
            ticks.push(ScaleTick::new(if opt.expandToNicedExtent {
                round(lastNiceTick + interval, intervalPrecision)
            } else {
                extent[1]
            }));
        }

        if let Some((helper, brk)) = brk {
            ticks.retain(|item| {
                !(helper.isPrunedByBreak)(opt.pruneByBreak, item.value, brk.breaks(), cfg.interval, extent)
            });
            if opt.breakTicks != BreakTicks::None {
                (helper.addBreaksToTicks)(&mut ticks, brk.breaks(), extent, None);
            }
        }

        ticks
    }

    /// @param precision `Undefined`: that of the value, 'auto': nice precision
    pub fn getLabel(&self, value: f64, precision: &Value) -> String {
        let precision = if precision.is_nullish() {
            getPrecision(value)
        } else if precision.is("auto") {
            // Should be more precise then tick.
            self.precision()
        } else {
            precision.to_number()
        };

        // (1) If `precision` is set, 12.005 should be display as '12.00500'.
        // (2) Use `round` (toFixed) to avoid scientific notation like '3.5e-7'.
        let dataNum = roundToString(value, precision);

        addCommas(&dataNum.into())
    }
}
