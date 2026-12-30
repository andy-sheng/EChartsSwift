// Ported from echarts/src/util/time.ts — keep in sync with upstream

use super::date::{Date, DateField};
use super::number::parseDate;
use crate::core::locale::getDefaultLocale;
use crate::scale::break_::getScaleBreakHelper;
use crate::scale::ScaleTick;
use jsvalue::{num_to_string, obj, Value};

pub const ONE_SECOND: f64 = 1000.0;
pub const ONE_MINUTE: f64 = ONE_SECOND * 60.0;
pub const ONE_HOUR: f64 = ONE_MINUTE * 60.0;
pub const ONE_DAY: f64 = ONE_HOUR * 24.0;
pub const ONE_YEAR: f64 = ONE_DAY * 365.0;

/// Order must be ensured from big to small.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimeUnit {
    Year,
    HalfYear,
    Quarter,
    Month,
    Week,
    HalfWeek,
    Day,
    HalfDay,
    QuarterDay,
    Hour,
    Minute,
    Second,
    Millisecond,
}

use TimeUnit::*;

pub const primaryTimeUnits: [TimeUnit; 7] = [Year, Month, Day, Hour, Minute, Second, Millisecond];

pub const timeUnits: [TimeUnit; 13] = [
    Year, HalfYear, Quarter, Month, Week, HalfWeek, Day, HalfDay, QuarterDay, Hour, Minute, Second, Millisecond,
];

impl TimeUnit {
    pub fn name(self) -> &'static str {
        match self {
            Year => "year",
            HalfYear => "half-year",
            Quarter => "quarter",
            Month => "month",
            Week => "week",
            HalfWeek => "half-week",
            Day => "day",
            HalfDay => "half-day",
            QuarterDay => "quarter-day",
            Hour => "hour",
            Minute => "minute",
            Second => "second",
            Millisecond => "millisecond",
        }
    }

    /// The position in `primaryTimeUnits`
    fn primaryIndex(self) -> usize {
        primaryTimeUnits.iter().position(|unit| *unit == self.getPrimaryTimeUnit()).unwrap_or(0)
    }

    pub fn getPrimaryTimeUnit(self) -> TimeUnit {
        match self {
            HalfYear | Quarter => Month,
            Week | HalfWeek => Day,
            HalfDay | QuarterDay => Hour,
            // year, minutes, second, milliseconds
            _ => self,
        }
    }

    pub fn isPrimaryTimeUnit(self) -> bool {
        self == self.getPrimaryTimeUnit()
    }
}

/// `primaryTimeUnitFormatterMatchers`: whether a template shows the unit
fn matchesUnit(unit: TimeUnit, template: &str) -> bool {
    let patterns: &[&str] = match unit {
        Year => &["{yyyy}", "{yy}"],
        Month => &["{MMMM}", "{MMM}", "{MM}", "{M}"],
        Day => &["{dd}", "{d}"],
        Hour => &["{HH}", "{H}", "{hh}", "{h}"],
        Minute => &["{mm}", "{m}"],
        Second => &["{ss}", "{s}"],
        _ => &["{SSS}", "{S}"],
    };
    patterns.iter().any(|pattern| template.contains(pattern))
}

fn defaultFormatterSeed(unit: TimeUnit) -> &'static str {
    match unit {
        Year => "{yyyy}",
        Month => "{MMM}",
        Day => "{d}",
        Hour | Minute => "{HH}:{mm}",
        Second => "{HH}:{mm}:{ss}",
        _ => "{HH}:{mm}:{ss} {SSS}",
    }
}

pub fn fullLeveledFormatter(unit: TimeUnit) -> &'static str {
    match unit {
        Year => "{yyyy}",
        Month => "{yyyy}-{MM}",
        Day => "{yyyy}-{MM}-{dd}",
        Hour | Minute => "{yyyy}-{MM}-{dd} {HH}:{mm}",
        Second => "{yyyy}-{MM}-{dd} {HH}:{mm}:{ss}",
        _ => "{yyyy}-{MM}-{dd} {HH}:{mm}:{ss} {SSS}",
    }
}

/// The templates `[lowest unit][upper unit][level]`, where a unit is its position in `primaryTimeUnits`
pub type TimeAxisLabelFormatterDictionary = Vec<Vec<Vec<String>>>;

/// upstream: `TimeAxisLabelFormatterParsed`
#[derive(Clone)]
pub enum TimeAxisLabelFormatter {
    Template(String),
    Func(jsvalue::Func),
    Dictionary(TimeAxisLabelFormatterDictionary),
}

pub fn parseTimeAxisLabelFormatter(formatter: &Value) -> TimeAxisLabelFormatter {
    // Keep the logic the same with function `leveledFormat`.
    match formatter {
        Value::Str(template) => TimeAxisLabelFormatter::Template(template.to_string()),
        Value::Func(func) => TimeAxisLabelFormatter::Func(func.clone()),
        _ => TimeAxisLabelFormatter::Dictionary(parseTimeAxisLabelFormatterDictionary(formatter)),
    }
}

/// The final generated dictionary is like:
///
/// ```text
///  generated_dict = {
///      year: {
///          year: ['{yyyy}', ...<higher_levels_if_any>]
///      },
///      month: {
///          year: ['{yyyy} {MMM}', ...<higher_levels_if_any>],
///          month: ['{MMM}', ...<higher_levels_if_any>]
///      },
///      ...
///  }
/// ```
///
/// The `tick.level` is only used to read string from each array, meaning the style type.
///
/// Let `lowerUnit = getUnitFromValue(tick.value)`.
/// The non-break axis ticks only use `generated_dict[lowerUnit][lowerUnit][level]`.
/// The break axis ticks may use `generated_dict[lowerUnit][upperUnit][level]`. See upstream for the reason.
fn parseTimeAxisLabelFormatterDictionary(dictOption: &Value) -> TimeAxisLabelFormatterDictionary {
    let mut dict: TimeAxisLabelFormatterDictionary = Vec::new();

    // Currently if any template is specified by user, it may contain rich text tag,
    // such as `'{my_bold|{YYYY}}'`, thus we do add highlight style to it.
    // (Note that nested tag (`'{some|{some2|xxx}}'`) in rich text is not supported yet.)
    let canAddHighlight = primaryTimeUnits.iter().all(|unit| dictOption.get(unit.name()).is_nullish());

    for (lowestUnitIdx, lowestUnit) in primaryTimeUnits.iter().enumerate() {
        let upperDictOption = dictOption.get(lowestUnit.name());
        dict.push(vec![Vec::new(); lowestUnitIdx + 1]);

        let mut lowerTpl: Option<String> = None;
        for upperUnitIdx in (0..=lowestUnitIdx).rev() {
            let upperUnit = primaryTimeUnits[upperUnitIdx];
            let upperDictItemOption =
                if upperDictOption.is_object() { upperDictOption.get(upperUnit.name()) } else { upperDictOption };

            dict[lowestUnitIdx][upperUnitIdx] = match upperDictItemOption {
                Value::Array(templates) => {
                    let templates: Vec<String> = templates.iter().map(Value::to_js_string).collect();
                    lowerTpl = Some(templates.first().cloned().unwrap_or_default());
                    templates
                }
                Value::Str(template) => {
                    lowerTpl = Some(template.to_string());
                    vec![template.to_string()]
                }
                _ => {
                    // Generate the dict by the rule as follows:
                    // If the user specify (or by default):
                    //  {formatter: {
                    //      year: '{yyyy}',
                    //      month: '{MMM}',
                    //      day: '{d}',
                    //      ...
                    //  }}
                    // Concat them to make the final dictionary:
                    //  {formatter: {
                    //      year: {year: ['{yyyy}']},
                    //      month: {year: ['{yyyy} {MMM}'], month: ['{MMM}']},
                    //      day: {year: ['{yyyy} {MMM} {d}'], month: ['{MMM} {d}'], day: ['{d}']}
                    //      ...
                    //  }}
                    // And then add `{primary|...}` to each array if from default template.
                    // This strategy is convinient for user configurating and works for most cases.
                    // If bad cases encountered, users can specify the entire dictionary themselves
                    // instead of going through this logic.
                    let template = match lowerTpl {
                        None => defaultFormatterSeed(*lowestUnit).to_string(),
                        Some(lower) if !matchesUnit(upperUnit, &lower) => {
                            format!("{} {lower}", dict[upperUnitIdx][upperUnitIdx].first().map_or("", |t| t))
                        }
                        Some(lower) => lower,
                    };
                    lowerTpl = Some(template.clone());
                    let highlight = canAddHighlight.then(|| format!("{{primary|{template}}}"));
                    std::iter::once(template).chain(highlight).collect()
                }
            };
        }
    }
    dict
}

pub fn pad(n: f64, len: usize) -> String {
    format!("{:0>len$}", num_to_string(n))
}

pub fn getDefaultFormatPrecisionOfInterval(timeUnit: TimeUnit) -> TimeUnit {
    match timeUnit {
        Year | Month => Day,
        Millisecond => Millisecond,
        // Also for day, hour, minute, second
        _ => Second,
    }
}

/// `locale`: the texts of the language, the default ones if it is missing
pub fn format(date: Date, template: &str, isUTC: bool, locale: Option<&Value>) -> String {
    let [y, M, d, H, m, s, S] = date.fields(isUTC);
    let M = M + 1.0;
    let q = ((M - 1.0) / 3.0).floor() + 1.0;
    let e = date.day_of_week(isUTC);
    let h = (H - 1.0) % 12.0 + 1.0;
    let a = if H >= 12.0 { "pm" } else { "am" };

    let name = |list: &str, index: f64| {
        let default;
        let locale = match locale {
            Some(locale) => locale,
            None => {
                default = getDefaultLocale();
                &default
            }
        };
        locale.get("time").get(list).at(index as usize).to_js_string()
    };
    // upstream has one `replace` for each of them.
    let value = |token: &str| {
        Some(match token {
            "a" => a.to_string(),
            "A" => a.to_uppercase(),
            "yyyy" => num_to_string(y),
            "yy" => pad(y % 100.0, 2),
            "Q" => num_to_string(q),
            "MMMM" => name("month", M - 1.0),
            "MMM" => name("monthAbbr", M - 1.0),
            "MM" => pad(M, 2),
            "M" => num_to_string(M),
            "dd" => pad(d, 2),
            "d" => num_to_string(d),
            "eeee" => name("dayOfWeek", e),
            "ee" => name("dayOfWeekAbbr", e),
            "e" => num_to_string(e),
            "HH" => pad(H, 2),
            "H" => num_to_string(H),
            "hh" => pad(h, 2),
            "h" => num_to_string(h),
            "mm" => pad(m, 2),
            "m" => num_to_string(m),
            "ss" => pad(s, 2),
            "s" => num_to_string(s),
            "SSS" => pad(S, 3),
            "S" => num_to_string(S),
            _ => return None,
        })
    };

    let mut result = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        result.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('}');
        match end.and_then(|end| Some((end, value(&rest[1..end])?))) {
            Some((end, text)) => {
                result.push_str(&text);
                rest = &rest[end + 1..];
            }
            None => {
                result.push('{');
                rest = &rest[1..];
            }
        }
    }
    result + rest
}

/// upstream: `ScaleTick['time']`
#[derive(Debug, Clone, PartialEq)]
pub struct TickTime {
    /// Level information is used for label formatting.
    /// `level` is 0 or undefined by default, with higher value indicating
    /// greater significant.
    pub level: usize,
    /// An upper unit that the label should show. Always the lower one or a bigger one.
    pub upperTimeUnit: TimeUnit,
    /// The unit of the tick
    pub lowerTimeUnit: TimeUnit,
}

pub fn leveledFormat(
    tick: &ScaleTick, idx: usize, formatter: &TimeAxisLabelFormatter, isUTC: bool, locale: Option<&Value>,
) -> String {
    let ScaleTick { value, time, .. } = tick;
    let (value, time) = (*value, time.as_ref());
    let template = match formatter {
        // Single formatter for all units at all levels
        TimeAxisLabelFormatter::Template(template) => template.clone(),
        TimeAxisLabelFormatter::Func(func) => {
            let tickTime = time.map(|time| {
                obj! {
                    level: time.level,
                    upperTimeUnit: time.upperTimeUnit.name(),
                    lowerTimeUnit: time.lowerTimeUnit.name()
                }
            });
            let mut extra = Some(obj! { time: tickTime, level: time.map_or(0, |time| time.level) });
            if let Some(helper) = getScaleBreakHelper() {
                extra = (helper.makeAxisLabelFormatterParamBreak)(extra, tick.break_.as_deref());
            }
            match (func.0)(&[value.into(), idx.into(), extra.into()]) {
                result if result.truthy() => result.to_js_string(),
                _ => String::new(),
            }
        }
        TimeAxisLabelFormatter::Dictionary(dict) => {
            let templates = |lower: TimeUnit, upper: TimeUnit| &dict[lower.primaryIndex()][upper.primaryIndex()];
            match time {
                Some(time) => {
                    let leveledTplArr = templates(time.lowerTimeUnit, time.upperTimeUnit);
                    let last = leveledTplArr.len().saturating_sub(1);
                    leveledTplArr.get(time.level.min(last)).cloned().unwrap_or_default()
                }
                None => {
                    // tick may be from customTicks or timeline therefore no tick.time.
                    let unit = getUnitFromValue(&value.into(), isUTC);
                    templates(unit, unit).first().cloned().unwrap_or_default()
                }
            }
        }
    };

    format(Date::from_time(value), &template, isUTC, locale)
}

pub fn getUnitFromValue(value: &Value, isUTC: bool) -> TimeUnit {
    let [_, M, d, h, m, s, S] = parseDate(value).fields(isUTC);

    let isSecond = S == 0.0;
    let isMinute = isSecond && s == 0.0;
    let isHour = isMinute && m == 0.0;
    let isDay = isHour && h == 0.0;
    let isMonth = isDay && d == 1.0;
    let isYear = isMonth && M == 0.0;

    if isYear {
        Year
    } else if isMonth {
        Month
    } else if isDay {
        Day
    } else if isHour {
        Hour
    } else if isMinute {
        Minute
    } else if isSecond {
        Second
    } else {
        Millisecond
    }
}

/// e.g.,
/// If timeUnit is 'year', return the Jan 1st 00:00:00 000 of that year.
/// If timeUnit is 'day', return the 00:00:00 000 of that day.
pub fn roundTime(date: Date, timeUnit: TimeUnit, isUTC: bool) -> Date {
    let mut fields = date.fields(isUTC);
    for (unit, field, first) in [
        (Year, DateField::Month, 0.0),
        (Month, DateField::Date, 1.0),
        (Day, DateField::Hours, 0.0),
        (Hour, DateField::Minutes, 0.0),
        (Minute, DateField::Seconds, 0.0),
        (Second, DateField::Milliseconds, 0.0),
    ] {
        if timeUnit <= unit {
            fields[field as usize] = first;
        }
    }
    Date::new(fields, isUTC)
}
