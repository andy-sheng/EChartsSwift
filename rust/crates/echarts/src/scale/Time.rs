// Ported from echarts/src/scale/Time.ts — keep in sync with upstream

use std::cell::Cell;

use jsvalue::Value;
use zrender::core::jsMath::{max as mathMax, round as mathRound, sort as jsSort};
use zrender::core::platform::getTime;

use super::break_::{getScaleBreakHelper, simplyParseBreakOption, BreakScaleMapper, ParsedAxisBreak};
use super::helper::ensureValidSplitNumber;
use super::scaleMapper::{getScaleLinearSpanEffective, BreakOrLinearMapper, Extent};
use super::{BreakTicks, Scale, ScaleGetTicksOpt, ScaleTick};
use crate::coord::axisNiceTicks::ScaleCalcNiceMethodOpt;
use crate::util::date::{Date, DateField};
use crate::util::number::{nice, parseDate, NiceMode};
use crate::util::time::{
    format, fullLeveledFormatter, getDefaultFormatPrecisionOfInterval, getUnitFromValue, leveledFormat,
    primaryTimeUnits, roundTime, timeUnits, TickTime, TimeAxisLabelFormatter, TimeUnit, ONE_DAY, ONE_HOUR, ONE_MINUTE,
    ONE_SECOND, ONE_YEAR,
};

// FIXME 公用？
fn bisect(a: &[(TimeUnit, f64)], x: f64) -> usize {
    a.partition_point(|item| item.1 < x)
}

pub struct TimeScaleSetting {
    /// The texts of the language, the default ones if it is nullish
    pub locale: Value,
    pub useUTC: bool,
    pub breakOption: Value,
}

pub struct TimeScale {
    pub(super) mapper: BreakOrLinearMapper,

    _locale: Value,
    _useUTC: bool,
    _approxInterval: Cell<f64>,
    _interval: Cell<f64>,

    _minLevelUnit: Cell<TimeUnit>,
}

impl TimeScale {
    pub fn new(setting: TimeScaleSetting) -> TimeScale {
        TimeScale {
            mapper: BreakOrLinearMapper::new(simplyParseBreakOption(&TimeScale::parse, &setting.breakOption)),
            _locale: setting.locale,
            _useUTC: setting.useUTC,
            _approxInterval: Cell::new(0.0),
            _interval: Cell::new(0.0),
            _minLevelUnit: Cell::new(TimeUnit::Second),
        }
    }

    fn locale(&self) -> Option<&Value> {
        Some(&self._locale).filter(|locale| !locale.is_nullish())
    }

    /// Get label is mainly for other components like dataZoom, tooltip.
    pub(super) fn getLabel(&self, tick: &ScaleTick) -> String {
        let precision = getDefaultFormatPrecisionOfInterval(self._minLevelUnit.get().getPrimaryTimeUnit());
        format(Date::from_time(tick.value), fullLeveledFormatter(precision), self._useUTC, self.locale())
    }

    pub fn getFormattedLabel(&self, tick: &ScaleTick, idx: usize, labelFormatter: &TimeAxisLabelFormatter) -> String {
        leveledFormat(tick, idx, labelFormatter, self._useUTC, self.locale())
    }

    pub(super) fn interval(&self) -> f64 {
        self._interval.get()
    }

    pub(super) fn getTicks(&self, opt: ScaleGetTicksOpt) -> Vec<ScaleTick> {
        let interval = self._interval.get();
        let extent = self.mapper.getExtent();

        // If interval is 0, return [];
        if interval == 0.0 || interval.is_nan() {
            return Vec::new();
        }

        let useUTC = self._useUTC;
        let brk = getScaleBreakHelper().zip(self.mapper.brk());

        if let (BreakTicks::OnlyBreak, Some((helper, brk))) = (opt.breakTicks, brk) {
            let mut ticks = Vec::new();
            (helper.addBreaksToTicks)(&mut ticks, brk.breaks(), extent, None);
            return ticks;
        }

        let mut ticks = createIntervalTicks(
            self._minLevelUnit.get(),
            self._approxInterval.get(),
            useUTC,
            extent,
            self.mapper.linearSpanEffective(),
            brk.map(|(_, brk)| &**brk),
        );

        let Some((helper, brk)) = brk else { return ticks };

        let indexOf = |unit: TimeUnit| primaryTimeUnits.iter().position(|other| *other == unit).unwrap_or(0);
        let times = || ticks.iter().filter_map(|tick| tick.time.as_ref());
        let upperUnitIndex =
            times().map(|time| indexOf(time.upperTimeUnit)).min().unwrap_or(primaryTimeUnits.len() - 1);
        let maxLevel = times().map(|time| time.level).max().unwrap_or(0);

        ticks.retain(|item| {
            let interval = self._approxInterval.get();
            !(helper.isPrunedByBreak)(opt.pruneByBreak, item.value, brk.breaks(), interval, extent)
        });
        if opt.breakTicks != BreakTicks::None {
            let getTimeProps = |trimmedBrk: &ParsedAxisBreak| {
                // @see `parseTimeAxisLabelFormatterDictionary`.
                let unitIndexOf = |value: f64| indexOf(getUnitFromValue(&value.into(), useUTC));
                let lowerBrkUnitIndex = unitIndexOf(trimmedBrk.vmin).max(unitIndexOf(trimmedBrk.vmax));
                let differs = |unit: &TimeUnit| {
                    !isPrimaryUnitValueAndGreaterSame(*unit, trimmedBrk.vmin, trimmedBrk.vmax, useUTC)
                };
                let upperBrkUnitIndex = primaryTimeUnits.iter().position(differs).unwrap_or(0);
                let upperIdx = upperBrkUnitIndex.min(upperUnitIndex);
                let lowerIdx = upperIdx.max(lowerBrkUnitIndex);
                TickTime {
                    level: maxLevel,
                    lowerTimeUnit: primaryTimeUnits[lowerIdx],
                    upperTimeUnit: primaryTimeUnits[upperIdx],
                }
            };
            (helper.addBreaksToTicks)(&mut ticks, brk.breaks(), extent, Some(&getTimeProps));
        }

        ticks
    }

    pub fn setTimeInterval(&self, interval: f64, approxInterval: f64, minLevelUnit: TimeUnit) {
        self._interval.set(interval);
        self._approxInterval.set(approxInterval);
        self._minLevelUnit.set(minLevelUnit);
    }

    pub fn parse(val: &Value) -> f64 {
        // `val` might be a float (e.g., calculated from percent), so call `round`.
        val.as_f64().map_or_else(|| parseDate(val).0, mathRound)
    }
}

/// This implementation was originally copied from "d3.js"
/// <https://github.com/d3/d3/blob/b516d77fb8566b576088e73410437494717ada26/src/time/scale.js>
/// with some modifications made for this program.
/// See the license statement at the head of this file.
const scaleIntervals: [(TimeUnit, f64); 12] = [
    // Format                           interval
    (TimeUnit::Second, ONE_SECOND),          // 1s
    (TimeUnit::Minute, ONE_MINUTE),          // 1m
    (TimeUnit::Hour, ONE_HOUR),              // 1h
    (TimeUnit::QuarterDay, ONE_HOUR * 6.0),  // 6h
    (TimeUnit::HalfDay, ONE_HOUR * 12.0),    // 12h
    (TimeUnit::Day, ONE_DAY * 1.2),          // 1d
    (TimeUnit::HalfWeek, ONE_DAY * 3.5),     // 3.5d
    (TimeUnit::Week, ONE_DAY * 7.0),         // 7d
    (TimeUnit::Month, ONE_DAY * 31.0),       // 1M
    (TimeUnit::Quarter, ONE_DAY * 95.0),     // 3M
    (TimeUnit::HalfYear, ONE_YEAR / 2.0),    // 6M
    (TimeUnit::Year, ONE_YEAR),              // 1Y
];

fn isPrimaryUnitValueAndGreaterSame(unit: TimeUnit, valueA: f64, valueB: f64, isUTC: bool) -> bool {
    roundTime(Date::from_time(valueA), unit, isUTC) == roundTime(Date::from_time(valueB), unit, isUTC)
}

/// The first number of `steps` whose limit is exceeded, or 1
fn step(approxInterval: f64, steps: &[(f64, f64)]) -> f64 {
    steps.iter().find(|(limit, _)| approxInterval > *limit).map_or(1.0, |(_, step)| *step)
}

fn getDateInterval(approxInterval: f64) -> f64 {
    // `16`: Math.floor(daysInMonth / 2) + 1  // In this case we only want one tick between two months.
    // `7`: TODO week 7 or day 8?
    step(approxInterval / ONE_DAY, &[(16.0, 16.0), (7.5, 7.0), (3.5, 4.0), (1.5, 2.0)])
}

fn getMonthInterval(approxInterval: f64) -> f64 {
    const APPROX_ONE_MONTH: f64 = 30.0 * ONE_DAY;
    step(approxInterval / APPROX_ONE_MONTH, &[(6.0, 6.0), (3.0, 3.0), (2.0, 2.0)])
}

fn getHourInterval(approxInterval: f64) -> f64 {
    step(approxInterval / ONE_HOUR, &[(12.0, 12.0), (6.0, 6.0), (3.5, 4.0), (2.0, 2.0)])
}

fn getMinutesAndSecondsInterval(approxInterval: f64, isMinutes: bool) -> f64 {
    step(
        approxInterval / if isMinutes { ONE_MINUTE } else { ONE_SECOND },
        &[(30.0, 30.0), (20.0, 20.0), (15.0, 15.0), (10.0, 10.0), (5.0, 5.0), (2.0, 2.0)],
    )
}

fn getMillisecondsInterval(approxInterval: f64) -> f64 {
    // If less than 1, the getTicks loop will inevitably deed loop and read safeLimit.
    mathMax(nice(approxInterval, NiceMode::Round), 1.0)
}

// e.g., if the input unit is 'day', start calculate ticks from the first day of
// that month to make ticks "nice".
fn getFirstTimestampOfUnit(timestamp: f64, unitName: TimeUnit, isUTC: bool) -> f64 {
    let unitIdx = primaryTimeUnits.iter().position(|unit| *unit == unitName).unwrap_or(0);
    roundTime(Date::from_time(timestamp), primaryTimeUnits[unitIdx.saturating_sub(1)], isUTC).0
}

#[derive(Clone, Copy)]
struct InnerTimeTick {
    value: f64,
    notAdd: bool,
}

fn createEstimateNiceMultiple(field: DateField, dateMethodInterval: f64, isUTC: bool) -> impl Fn(f64, f64) -> f64 {
    let tmpDate = Date::from_time(0.0).set(field, 1.0, isUTC);
    let approxTimeInterval = tmpDate.set(field, 1.0 + dateMethodInterval, isUTC).0 - tmpDate.0;

    // Only in month that accurate result can not get by division of
    // timestamp interval, but no need accurate here.
    move |tickVal, targetValue| mathMax(0.0, mathRound((targetValue - tickVal) / approxTimeInterval))
}

fn createIntervalTicks(
    bottomUnitName: TimeUnit,
    approxInterval: f64,
    isUTC: bool,
    extent: Extent,
    innermostSpan: f64,
    brk: Option<&dyn BreakScaleMapper>,
) -> Vec<ScaleTick> {
    // A fail-safe is required since `interval` can be user specified, or for the case
    // that using dataZoom toolbox and zoom repeatedly.
    let safeLimit = 3000;
    let unitNames = timeUnits;

    let mut iter = 0;

    let mut addTicksInSpan =
        |interval: f64, minTimestamp: f64, maxTimestamp: f64, field: DateField, out: &mut Vec<InnerTimeTick>| {
            let estimateNiceMultiple = brk.map(|brk| (brk, createEstimateNiceMultiple(field, interval, isUTC)));

            let mut date = Date::from_time(minTimestamp);
            let mut dateTime = minTimestamp;

            while dateTime < maxTimestamp && dateTime <= extent[1] {
                out.push(InnerTimeTick { value: dateTime, notAdd: false });

                let exceeded = iter > safeLimit;
                iter += 1;
                if exceeded {
                    break;
                }

                date = date.set(field, date.get(field, isUTC) + interval, isUTC);
                dateTime = date.0;

                if let Some((brk, estimateNiceMultiple)) = &estimateNiceMultiple {
                    let moreMultiple = brk.calcNiceTickMultiple(dateTime, estimateNiceMultiple);
                    if moreMultiple > 0.0 {
                        date = date.set(field, date.get(field, isUTC) + moreMultiple * interval, isUTC);
                        dateTime = date.0;
                    }
                }
            }

            // This extra tick is for calculating ticks of next level. Will not been added to the final result
            out.push(InnerTimeTick {
                value: dateTime,
                // extent[1] should be added; deduplication will be performed later.
                notAdd: dateTime > extent[1],
            });
        };

    let mut addLevelTicks =
        |unitName: TimeUnit, lastLevelTicks: &[InnerTimeTick], levelTicks: &mut Vec<InnerTimeTick>| {
            let mut newAddedTicks: Vec<InnerTimeTick> = Vec::new();

            if isPrimaryUnitValueAndGreaterSame(unitName.getPrimaryTimeUnit(), extent[0], extent[1], isUTC) {
                return;
            }

            let firstLevel = [
                InnerTimeTick { value: getFirstTimestampOfUnit(extent[0], unitName, isUTC), notAdd: false },
                InnerTimeTick { value: extent[1], notAdd: false },
            ];
            let isFirstLevel = lastLevelTicks.is_empty();
            let lastLevelTicks = if isFirstLevel { &firstLevel } else { lastLevelTicks };

            for (i, pair) in lastLevelTicks.windows(2).enumerate() {
                let [startTick, endTick] = [pair[0].value, pair[1].value];
                if startTick == endTick {
                    continue;
                }

                use TimeUnit::*;
                let (interval, field) = match unitName {
                    Year => (mathMax(1.0, mathRound(approxInterval / ONE_DAY / 365.0)), DateField::FullYear),
                    HalfYear | Quarter | Month => (getMonthInterval(approxInterval), DateField::Month),
                    // PENDING If week is added. Ignore day.
                    Week | HalfWeek | Day => (getDateInterval(approxInterval), DateField::Date),
                    HalfDay | QuarterDay | Hour => (getHourInterval(approxInterval), DateField::Hours),
                    Minute => (getMinutesAndSecondsInterval(approxInterval, true), DateField::Minutes),
                    Second => (getMinutesAndSecondsInterval(approxInterval, false), DateField::Seconds),
                    Millisecond => (getMillisecondsInterval(approxInterval), DateField::Milliseconds),
                };

                // Notice: This expansion by `getFirstTimestampOfUnit` may cause too many ticks and
                // iteration. e.g., when three levels of ticks is displayed, which can be caused by
                // data zoom and axis breaks. Thus trim them here.
                if endTick >= extent[0] && startTick <= extent[1] {
                    addTicksInSpan(interval, startTick, endTick, field, &mut newAddedTicks);
                }

                if unitName == Year && levelTicks.len() > 1 && i == 0 {
                    // Add nearest years to the left extent.
                    let value = levelTicks[0].value - interval;
                    levelTicks.insert(0, InnerTimeTick { value, notAdd: false });
                }
            }

            levelTicks.extend(newAddedTicks);
        };

    let mut levelsTicks: Vec<Vec<InnerTimeTick>> = Vec::new();
    let mut currentLevelTicks: Vec<InnerTimeTick> = Vec::new();

    let mut tickCount = 0;
    for (i, unitName) in unitNames.iter().enumerate() {
        let primaryTimeUnit = unitName.getPrimaryTimeUnit();
        // TODO
        if !unitName.isPrimaryTimeUnit() {
            continue;
        }
        addLevelTicks(*unitName, levelsTicks.last().map_or(&[], Vec::as_slice), &mut currentLevelTicks);

        let nextPrimaryTimeUnit = unitNames.get(i + 1).map(|unit| unit.getPrimaryTimeUnit());
        if Some(primaryTimeUnit) != nextPrimaryTimeUnit {
            if !currentLevelTicks.is_empty() {
                let lastLevelTickCount = tickCount;
                // Remove the duplicate so the tick count can be precisely.
                // (With axis breaks there can be a NaN: west of UTC, `createEstimateNiceMultiple` takes a month as 0 ms
                // long, as its date `0` is the last day of a month there. The order around it matters then.)
                jsSort(&mut currentLevelTicks, |a, b| a.value - b.value);
                currentLevelTicks.dedup_by(|b, a| a.value == b.value);
                let isInExtent = |tick: &&InnerTimeTick| tick.value >= extent[0] && tick.value <= extent[1];
                tickCount += currentLevelTicks.iter().filter(isInExtent).count();

                let targetTickNum = innermostSpan / approxInterval;
                // Added too much in this level and not too less in last level
                if tickCount as f64 > targetTickNum * 1.5 && lastLevelTickCount as f64 > targetTickNum / 1.5 {
                    break;
                }

                // Only treat primary time unit as one level.
                levelsTicks.push(std::mem::take(&mut currentLevelTicks));

                if tickCount as f64 > targetTickNum || bottomUnitName == *unitName {
                    break;
                }
            }
            // Reset if next unitName is primary
            currentLevelTicks.clear();
        }
    }

    for levelTicks in &mut levelsTicks {
        levelTicks.retain(|tick| tick.value >= extent[0] && tick.value <= extent[1] && !tick.notAdd);
    }
    levelsTicks.retain(|levelTicks| !levelTicks.is_empty());

    let tickOf = |value: f64, level: usize, notNice: bool| {
        let unit = getUnitFromValue(&value.into(), isUTC);
        let time = Some(TickTime { level, upperTimeUnit: unit, lowerTimeUnit: unit });
        ScaleTick { value, time, notNice, ..ScaleTick::default() }
    };

    let mut ticks: Vec<ScaleTick> = Vec::new();
    let levelCount = levelsTicks.len();
    for (i, levelTicks) in levelsTicks.iter().enumerate() {
        ticks.extend(levelTicks.iter().map(|tick| tickOf(tick.value, levelCount - 1 - i, false)));
    }

    // Remove duplicates, which may cause jitter of `splitArea` and other bad cases.
    // The first one of them is kept, as the sort is stable.
    ticks.sort_by(|a, b| a.value.total_cmp(&b.value));
    ticks.dedup_by(|b, a| a.value == b.value);

    if ticks.first().is_none_or(|currMinTick| currMinTick.value > extent[0]) {
        // The last tick is looked at before this one is added.
        let isEmpty = ticks.is_empty();
        ticks.insert(0, tickOf(extent[0], 0, true));
        if isEmpty {
            ticks.push(tickOf(extent[1], 0, true));
        }
    }
    if ticks.last().is_some_and(|currMaxTick| currMaxTick.value < extent[1]) {
        ticks.push(tickOf(extent[1], 0, true));
    }

    ticks
}

pub fn calcNiceForTimeScale(scale: &Scale, opt: &ScaleCalcNiceMethodOpt) {
    let Some(timeScale) = scale.time() else { return };
    let mut extent = scale.getExtent();
    // If extent start and end are same, expand them
    if extent[0] == extent[1] {
        // Expand extent
        extent[0] -= ONE_DAY;
        extent[1] += ONE_DAY;
    }
    // If there are no data and extent are [Infinity, -Infinity]
    if extent[1] == f64::NEG_INFINITY && extent[0] == f64::INFINITY {
        let d = Date::from_time(getTime());
        extent[1] = roundTime(d, TimeUnit::Day, false).0;
        extent[0] = extent[1] - ONE_DAY;
    }
    scale.setExtent(extent[0], extent[1]);

    let splitNumber = ensureValidSplitNumber(opt.splitNumber, 10.0);
    let mut approxInterval = getScaleLinearSpanEffective(scale) / splitNumber;

    if let Some(minInterval) = opt.minInterval.filter(|minInterval| approxInterval < *minInterval) {
        approxInterval = minInterval;
    }
    if let Some(maxInterval) = opt.maxInterval.filter(|maxInterval| approxInterval > *maxInterval) {
        approxInterval = maxInterval;
    }

    let idx = bisect(&scaleIntervals, approxInterval).min(scaleIntervals.len() - 1);

    // Interval that can be used to calculate ticks
    let interval = scaleIntervals[idx].1;
    // Min level used when picking ticks from top down.
    // We check one more level to avoid the ticks are to sparse in some case.
    let minLevelUnit = scaleIntervals[idx.saturating_sub(1)].0;

    timeScale.setTimeInterval(interval, approxInterval, minLevelUnit);
}
