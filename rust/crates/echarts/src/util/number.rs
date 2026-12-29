// Ported from echarts/src/util/number.ts — keep in sync with upstream

use super::date::Date;
use jsvalue::{num_to_string, parse_float, str_to_number, to_fixed, Value};
use std::f64::consts::{LN_10, PI};
use zrender::core::jsMath::{pow as mathPow, round as jsRound};

const RADIAN_EPSILON: f64 = 1e-4;

// A `RangeError` may be thrown if `n` is out of this range when calling `toFixed(n)`.
// Although Chrome and ES2017+ have enlarged this number to 100, but we sill follow
// the ES3~ES6 spec (0 <= n <= 20) for backward and cross-platform compatibility.
const TO_FIXED_SUPPORTED_PRECISION_MAX: f64 = 20.0;

// For rounding error like `2.9999999999999996`, with respect to IEEE754 64bit float.
// NOTICE: It only works when the expected result is a rational number with low
// precision. See method `round` for details.
pub const DEFAULT_PRECISION_FOR_ROUNDING_ERROR: f64 = 14.0;

/// Linear mapping a value from domain to range
///
/// `domain[0]` can be bigger than `domain[1]`, and `range[0]` bigger than `range[1]`.
pub fn linearMap(val: f64, domain: [f64; 2], range: [f64; 2], clamp: bool) -> f64 {
    let [d0, d1] = domain;
    let [r0, r1] = range;

    let subDomain = d1 - d0;
    let subRange = r1 - r0;

    if subDomain == 0.0 {
        return if subRange == 0.0 { r0 } else { (r0 + r1) / 2.0 };
    }

    // Avoid accuracy problem in edge, such as
    // 146.39 - 62.83 === 83.55999999999999.
    // See echarts/test/ut/spec/util/number.js#linearMap#accuracyError
    // It is a little verbose for efficiency considering this method
    // is a hotspot.
    if clamp {
        if subDomain > 0.0 {
            if val <= d0 {
                return r0;
            } else if val >= d1 {
                return r1;
            }
        } else if val >= d0 {
            return r0;
        } else if val <= d1 {
            return r1;
        }
    } else {
        if val == d0 {
            return r0;
        }
        if val == d1 {
            return r1;
        }
    }

    (val - d0) / subDomain * subRange + r0
}

/// Accepts what `parsePositionSizeOption` does and also a preset like `center`.
///
/// upstream: also `parsePositionOption`
pub fn parsePercent(option: &Value, percentBase: f64, percentOffset: f64) -> f64 {
    let percent = match option.as_str() {
        Some("center" | "middle") => 0.5,
        Some("left" | "top") => 0.0,
        Some("right" | "bottom") => 1.0,
        _ => return parsePositionSizeOption(option, percentBase, percentOffset),
    };
    percent * percentBase + percentOffset
}

/// Accept number, or numeric string (`'123'`), or percentage ('100%'), as x/y/width/height pixel number.
/// If null/undefined or invalid, return NaN.
///
/// Typical usage of `percentOffset`: percent value is based on an specific rect rather than canvas viewport:
/// `parsePercent(percentOrAbsoluteLeft, rect.width, rect.x)`
pub fn parsePositionSizeOption(option: &Value, percentBase: f64, percentOffset: f64) -> f64 {
    match option {
        Value::Str(s) if isOptionStringPercent(s) => parse_float(s) / 100.0 * percentBase + percentOffset,
        Value::Str(s) => parse_float(s),
        Value::Undefined | Value::Null => f64::NAN,
        // Allow flexible input due to backward compatibility.
        _ => option.to_number(),
    }
}

/// Perserve the same rule with `parsePositionSizeOption`.
pub fn isPositionSizeOptionPercent(option: &Value) -> bool {
    option.as_str().is_some_and(isOptionStringPercent)
}

fn isOptionStringPercent(option: &str) -> bool {
    option.trim_end().ends_with('%')
}

/// [Feature_1] Round at specified precision.
///
/// [Feature_3] Fix rounding error of float numbers !!!ONLY SUITABLE FOR SPECIAL CASES!!!.
///
/// See upstream for the cases in which this works. The precision may be NaN, then nothing is rounded.
pub fn round(x: f64, precision: f64) -> f64 {
    // precision utils (such as getAcceptableTickPrecision) may return NaN.
    if precision.is_nan() {
        return x;
    }
    str_to_number(&roundToString(x, precision))
}

/// [Feature_2] Support return string to avoid scientific notation like '3.5e-7'.
///
/// upstream: `round(x, precision, true)`
pub fn roundToString(x: f64, precision: f64) -> String {
    if precision.is_nan() {
        return num_to_string(x);
    }
    // Avoid range error
    // PENDING: 1.005.toFixed(2) is '1.00' rather than '1.01'
    to_fixed(x, precision.clamp(0.0, TO_FIXED_SUPPORTED_PRECISION_MAX) as usize)
}

/// upstream: `roundLegacy` without a precision
pub fn round10(x: f64) -> f64 {
    round(x, 10.0)
}

/// Inplacd asc sort arr.
pub fn asc(arr: &mut [f64]) {
    arr.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
}

/// Get precision.
/// e.g. `getPrecision(100.123)` return `3`.
/// e.g. `getPrecision(100)` return `0`.
pub fn getPrecision(val: f64) -> f64 {
    if val.is_nan() {
        return 0.0;
    }

    // It is much faster than methods converting number to string
    if val > 1e-14 {
        let mut e = 1.0;
        for i in 0..15 {
            if jsRound(val * e) / e == val {
                return i as f64;
            }
            e *= 10.0;
        }
    }

    getPrecisionSafe(val)
}

/// Get precision with slow but safe method
pub fn getPrecisionSafe(val: f64) -> f64 {
    let str = num_to_string(val);

    // Consider scientific notation: '3.4e-12' '3.4e+12'
    let (significand, exp) = match str.split_once('e') {
        Some((significand, exp)) => (significand, str_to_number(exp)),
        None => (&*str, 0.0),
    };
    let decimalPartLen = significand.split_once('.').map_or(0, |(_, decimals)| decimals.len());
    (decimalPartLen as f64 - exp).max(0.0)
}

/// Minimal discernible data precision according to a single pixel.
///
/// Deprecated in upstream: use `getAcceptableTickPrecision` instead.
pub fn getPixelPrecision(dataExtent: [f64; 2], pixelExtent: [f64; 2]) -> f64 {
    let dataQuantity = ((dataExtent[1] - dataExtent[0]).ln() / LN_10).floor();
    let sizeQuantity = jsRound((pixelExtent[1] - pixelExtent[0]).abs().ln() / LN_10);
    // toFixed() digits argument must be between 0 and 20.
    let precision = -dataQuantity + sizeQuantity;
    if precision.is_nan() {
        return TO_FIXED_SUPPORTED_PRECISION_MAX;
    }
    precision.clamp(0.0, TO_FIXED_SUPPORTED_PRECISION_MAX)
}

/// This method chooses a reasonable "data" precision that can be used in `round` method.
/// A reasonable precision is suitable for display; it may cause cumulative error but acceptable.
///
/// "data" is linearly mapped to pixel according to the ratio determined by `dataSpan` and `pxSpan`.
/// The diff from the original "data" to the rounded "data" (with the result precision) should be
/// equal or less than `pxDiffAcceptable`, which is typically `1` pixel.
/// And the result precision should be as small as possible for a concise display.
///
/// Return a precision >= 0, or `NaN` for edge case or illegal inputs. Callers need to handle that.
pub fn getAcceptableTickPrecision(dataExtent: [f64; 2], pxSpan: f64, pxDiffAcceptable: Option<f64>) -> f64 {
    let dataSpan = (dataExtent[1] - dataExtent[0]).abs();
    if !dataSpan.is_finite() || dataSpan == 0.0 {
        return f64::NAN;
    }
    // Formula for choosing an acceptable precision:
    //  Let `pxDiff = abs(dataSpan - round(dataSpan, precision))`.
    //  We require `pxDiff <= dataSpan * pxDiffAcceptable / pxSpan`.
    //  Consider the nature of "round", the max `pxDiff` is: `pow(10, -precision) / 2`,
    //  Hence: `pow(10, -precision) / 2 <= dataSpan * pxDiffAcceptable / pxSpan`
    //  Hence: `precision >= -log10(2 * dataSpan * pxDiffAcceptable / pxSpan)`
    let pxDiffAcceptable = pxDiffAcceptable.filter(|d| *d != 0.0 && !d.is_nan()).unwrap_or(1.0);
    let dataExp2 = (2.0 * pxDiffAcceptable.abs() * dataSpan).ln() / LN_10;
    let pxExp = pxSpan.abs().ln() / LN_10;
    // PENDING: Rounding error generally does not matter; do not fix it before `Math.ceil`
    // until bad case occur.
    let precision = (-dataExp2 + pxExp).ceil();
    // If dataSpan is near `0`, the result should not be too big or even `Infinity`.
    if precision == f64::NEG_INFINITY {
        0.0
    } else if precision.is_finite() {
        precision.max(0.0)
    } else {
        f64::NAN
    }
}

/// Get a data of given precision, assuring the sum of percentages
/// in valueList is 1.
/// The largest remainder method is used.
/// https://en.wikipedia.org/wiki/Largest_remainder_method
///
/// Return percent ranging from 0 to 100
pub fn getPercentWithPrecision(valueList: &[f64], idx: usize, precision: i32) -> f64 {
    match valueList.get(idx) {
        Some(v) if *v != 0.0 && !v.is_nan() => getPercentSeats(valueList, precision).get(idx).copied().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Get a data of given precision, assuring the sum of percentages
/// in valueList is 1.
/// The largest remainder method is used.
pub fn getPercentSeats(valueList: &[f64], precision: i32) -> Vec<f64> {
    let orZero = |val: f64| if val.is_nan() { 0.0 } else { val };
    let sum: f64 = valueList.iter().map(|v| orZero(*v)).sum();
    if sum == 0.0 {
        return Vec::new();
    }

    let digits = 10f64.powi(precision);
    let votesPerQuota: Vec<f64> = valueList.iter().map(|val| orZero(*val) / sum * digits * 100.0).collect();
    let targetSeats = digits * 100.0;

    // Assign automatic seats.
    let mut seats: Vec<f64> = votesPerQuota.iter().map(|votes| votes.floor()).collect();
    let mut currentSum: f64 = seats.iter().sum();

    let mut remainder: Vec<f64> = votesPerQuota.iter().zip(&seats).map(|(votes, seats)| votes - seats).collect();

    // Has remainding votes.
    while currentSum < targetSeats {
        // Find next largest remainder.
        let mut max = f64::NEG_INFINITY;
        let mut maxId = None;
        for (i, r) in remainder.iter().enumerate() {
            if *r > max {
                max = *r;
                maxId = Some(i);
            }
        }

        // Add a vote to max remainder.
        let Some(maxId) = maxId else { break };
        seats[maxId] += 1.0;
        remainder[maxId] = 0.0;
        currentSum += 1.0;
    }
    seats.iter().map(|seat| seat / digits).collect()
}

/// Solve the floating point adding problem like 0.1 + 0.2 === 0.30000000000000004
/// See <http://0.30000000000000004.com/>
pub fn addSafe(val0: f64, val1: f64) -> f64 {
    let maxPrecision = getPrecision(val0).max(getPrecision(val1));
    let sum = val0 + val1;
    // PENDING: support more?
    if maxPrecision > TO_FIXED_SUPPORTED_PRECISION_MAX { sum } else { round(sum, maxPrecision) }
}

// Number.MAX_SAFE_INTEGER, ie do not support.
pub const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// To 0 - 2 * PI, considering negative radian.
pub fn remRadian(radian: f64) -> f64 {
    let pi2 = PI * 2.0;
    (radian % pi2 + pi2) % pi2
}

pub fn isRadianAroundZero(val: f64) -> bool {
    val > -RADIAN_EPSILON && val < RADIAN_EPSILON
}

/// `TIME_REG`: the numbers of a date in a subset of ISO 8601, and its time zone.
///
/// ```text
/// /^(?:(\d{4})(?:[-\/](\d{1,2})(?:[-\/](\d{1,2})(?:[T ](\d{1,2})(?::(\d{1,2})(?::(\d{1,2})(?:[.,](\d+))?)?)?
///   (Z|[\+\-]\d\d:?\d\d)?)?)?)?)?$/
/// ```
fn matchTime<'a>(value: &'a str) -> Option<([Option<&'a str>; 7], Option<&'a str>)> {
    let mut parts = [None; 7];
    let mut rest = value;
    // The number of digits at least and at most
    let mut digits = |min: usize, max: usize, rest: &mut &'a str, part: usize| -> bool {
        let count = rest.bytes().take_while(u8::is_ascii_digit).count().min(max);
        if count < min {
            return false;
        }
        let start = value.len() - rest.len();
        parts[part] = Some(&value[start..start + count]);
        *rest = &value[start + count..];
        true
    };
    if rest.is_empty() {
        return Some((parts, None));
    }
    if !digits(4, 4, &mut rest, 0) {
        return None;
    }
    let mut hasTime = false;
    // The character in front of each number
    for (part, separators) in [(1, "-/"), (2, "-/"), (3, "T "), (4, ":"), (5, ":"), (6, ".,")] {
        let Some(separator) = rest.chars().next().filter(|c| separators.contains(*c)) else { break };
        rest = &rest[separator.len_utf8()..];
        if !digits(1, if part == 6 { usize::MAX } else { 2 }, &mut rest, part) {
            return None;
        }
        hasTime = part >= 3;
    }
    if rest.is_empty() {
        return Some((parts, None));
    }
    if !hasTime {
        return None;
    }
    let zone = rest.as_bytes();
    let isDigits = |range: &[u8]| range.iter().all(u8::is_ascii_digit);
    let valid = match zone {
        [b'Z'] => true,
        [b'+' | b'-', h1, h2, m1, m2] | [b'+' | b'-', h1, h2, b':', m1, m2] => isDigits(&[*h1, *h2, *m1, *m2]),
        _ => false,
    };
    valid.then_some((parts, Some(rest)))
}

/// These values can be accepted:
///   + Or string in a subset of ISO 8601, only including:
///     + only year, month, date: '2012-03', '2012-03-01', '2012-03-01 05', '2012-03-01 05:06',
///     + separated with T or space: '2012-03-01T12:22:33.123', '2012-03-01 12:22:33.123',
///     + time zone: '2012-03-01T12:22:33Z', '2012-03-01T12:22:33+8000', '2012-03-01T12:22:33-05:00',
///     all of which will be treated as local time if time zone is not specified
///     (see <https://momentjs.com/>).
///   + Or other string format, including (all of which will be treated as local time):
///     '2012', '2012-3-1', '2012/3/1', '2012/03/01',
///     '2009/6/12 2:00', '2009/6/12 2:05:08', '2009/6/12 2:05:08.123'
///   + a timestamp, which represent a time in UTC.
pub fn parseDate(value: &Value) -> Date {
    if let Some(value) = value.as_str() {
        // Different browsers parse date in different way, so we parse it manually.
        // Some other issues:
        // new Date('1970-01-01') is UTC,
        // new Date('1970/01/01') and new Date('1970-1-01') is local.
        // See issue #3623
        let Some((parts, zone)) = matchTime(value) else { return Date::INVALID };
        let number = |part: usize| parts[part].map_or(f64::NAN, str_to_number);
        // `+match[part] || default`
        let or = |part: usize, default: f64| {
            let n = number(part);
            if n.is_nan() || n == 0.0 { default } else { n }
        };
        let milliseconds = parts[6].map_or(0.0, |ms| str_to_number(&ms[..ms.len().min(3)]));
        let month = if parts[1].is_some() { number(1) } else { 1.0 };
        let mut hour = or(3, 0.0);
        // Timezoneoffset of Javascript Date has considered DST (Daylight Saving Time,
        // https://tc39.github.io/ecma262/#sec-daylight-saving-time-adjustment).
        // So we should not use `new Date`, but use `Date.UTC`.
        if let Some(zone) = zone.filter(|zone| *zone != "Z") {
            hour -= str_to_number(&zone[..3]);
        }
        // Use local time when no timezone offset is specified.
        return Date::new([number(0), month - 1.0, or(2, 1.0), hour, or(4, 0.0), or(5, 0.0), milliseconds], zone.is_some());
    }
    if value.is_nullish() {
        return Date::INVALID;
    }
    Date::from_time(jsRound(value.to_number()))
}

/// Quantity of a number. e.g. 0.1, 1, 10, 100
pub fn quantity(val: f64) -> f64 {
    mathPow(10.0, quantityExponent(val))
}

/// Exponent of the quantity of a number
/// e.g., 9876 equals to 9.876*10^3, so quantityExponent(9876) is 3
/// e.g., 0.09876 equals to 9.876*10^-2, so quantityExponent(0.09876) is -2
///
/// `val`: non-negative value
pub fn quantityExponent(val: f64) -> f64 {
    if val == 0.0 {
        // PENDING: like IEEE754 use exponent `0` in this case.
        // but methematically, exponent of zero is `-Infinity`.
        return 0.0;
    }

    let mut exp = (val.ln() / LN_10).floor();
    // exp is expected to be the rounded-down result of the base-10 log of val.
    // But due to the precision loss with Math.log(val), we need to restore it
    // using 10^exp to make sure we can get val back from exp. #11249
    if val / mathPow(10.0, exp) >= 10.0 {
        exp += 1.0;
    }
    exp
}

/// upstream: `mode`, where false and null are `Default`
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NiceMode {
    Default,
    /// `NICE_MODE_ROUND` or `true`
    Round,
    /// `NICE_MODE_MIN`
    Min,
}

/// find a “nice” number approximately equal to x. Round the number if 'round',
/// take ceiling if 'round'. The primary observation is that the “nicest”
/// numbers in decimal are 1, 2, and 5, and all power-of-ten multiples of these numbers.
///
/// See "Nice Numbers for Graph Labels" of Graphic Gems.
///
/// `val`: Non-negative value.
pub fn nice(val: f64, mode: NiceMode) -> f64 {
    // Consider the scientific notation of `val`:
    //  - `exponent` is its exponent.
    //  - `f` is its coefficient. `1 <= f < 10`.
    //  e.g., if `val` is `0.0054321`, `exponent` is `-3`, `f` is `5.4321`,
    //      The result is `0.005` on NICE_MODE_ROUND.
    //  e.g., if `val` is `987.12345`, `exponent` is `2`, `f` is `9.8712345`,
    //      The result is `1000` on NICE_MODE_ROUND.
    //  e.g., if `val` is `0`,
    //      The result is `1`.
    let exponent = quantityExponent(val);
    // No rounding error in Math.pow(10, integer).
    let exp10 = mathPow(10.0, exponent);
    let f = val / exp10;

    let step = |steps: [(f64, f64); 4]| steps.into_iter().find(|(below, _)| f < *below).map_or(10.0, |(_, nice)| nice);
    let nf = match mode {
        NiceMode::Min => 1.0,
        NiceMode::Round => step([(1.5, 1.0), (2.5, 2.0), (4.0, 3.0), (7.0, 5.0)]),
        NiceMode::Default => step([(1.0, 1.0), (2.0, 2.0), (3.0, 3.0), (5.0, 5.0)]),
    };

    // Fix IEEE 754 float rounding error
    round(nf * exp10, -exponent)
}

/// This code was copied from "d3.js"
/// <https://github.com/d3/d3/blob/9cc9a875e636a1dcf36cc1e07bdf77e1ad6e2c74/src/arrays/quantile.js>.
/// See the license statement at the head of the upstream file.
pub fn quantile(ascArr: &[f64], p: f64) -> f64 {
    let at = |i: f64| ascArr.get(i as usize).copied().unwrap_or(f64::NAN);
    let H = (ascArr.len() as f64 - 1.0) * p + 1.0;
    let h = H.floor();
    let v = at(h - 1.0);
    let e = H - h;
    if e != 0.0 { v + e * (at(h) - v) } else { v }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct IntervalItem {
    pub interval: [f64; 2],
    /// Whether each end is closed (1) or open (0)
    pub close: [i32; 2],
}

/// Upstream reforms items that carry more than the interval (`InnerVisualPiece`) in place;
/// here such items implement this access instead.
pub trait HasInterval {
    fn interval(&self) -> [f64; 2];
    /// Whether each end is closed (1) or open (0)
    fn close(&self) -> [i32; 2];
    fn setInterval(&mut self, lg: usize, value: f64);
    fn setClose(&mut self, lg: usize, close: i32);
}

impl HasInterval for IntervalItem {
    fn interval(&self) -> [f64; 2] {
        self.interval
    }
    fn close(&self) -> [i32; 2] {
        self.close
    }
    fn setInterval(&mut self, lg: usize, value: f64) {
        self.interval[lg] = value;
    }
    fn setClose(&mut self, lg: usize, close: i32) {
        self.close[lg] = close;
    }
}

/// Order intervals asc, and split them when overlap. See upstream for an example.
pub fn reformIntervals<T: HasInterval>(list: &mut Vec<T>) {
    fn littleThan<T: HasInterval>(a: &T, b: &T, lg: usize) -> bool {
        a.interval()[lg] < b.interval()[lg]
            || (a.interval()[lg] == b.interval()[lg]
                && ((a.close()[lg] - b.close()[lg] == if lg == 0 { 1 } else { -1 })
                    || (lg == 0 && littleThan(a, b, 1))))
    }
    list.sort_by(|a, b| match (littleThan(a, b, 0), littleThan(b, a, 0)) {
        (true, _) => std::cmp::Ordering::Less,
        (_, true) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    });

    let mut curr = f64::NEG_INFINITY;
    let mut currClose = 1;
    list.retain_mut(|item| {
        for lg in 0..2 {
            if item.interval()[lg] <= curr {
                item.setInterval(lg, curr);
                item.setClose(lg, if lg == 0 { 1 - currClose } else { 1 });
            }
            curr = item.interval()[lg];
            currClose = item.close()[lg];
        }
        item.interval()[0] != item.interval()[1] || item.close()[0] * item.close()[1] == 1
    });
}

/// [Numeric is defined as]:
///     `parseFloat(val) == val`
/// For example:
/// numeric:
///     typeof number except NaN, '-123', '123', '2e3', '-2e3', '011', 'Infinity', Infinity,
///     and they rounded by white-spaces or line-terminal like ' -123 \n ' (see es spec)
/// not-numeric:
///     null, undefined, [], {}, true, false, 'NaN', NaN, '123ab',
///     empty string, string with only white-spaces or line-terminal (see es spec),
///     0x12, '0x12', '-0x12', 012, '012', '-012',
///     non-string, ...
///
/// If not numeric, return NaN.
pub fn numericToNumber(val: &Value) -> f64 {
    match val {
        Value::Num(n) => *n,
        Value::Str(s) => {
            let valFloat = parse_float(s);
            // For case ' 0x0 '.
            if valFloat == str_to_number(s) && (valFloat != 0.0 || !s.contains('x')) { valFloat } else { f64::NAN }
        }
        _ => f64::NAN,
    }
}

/// Definition of "numeric": see `numericToNumber`.
pub fn isNumeric(val: &Value) -> bool {
    !numericToNumber(val).is_nan()
}

/// `val != null && isFinite(val)`, where `val` is a number or null/undefined
pub fn isNullableNumberFinite(val: &Value) -> bool {
    !val.is_nullish() && val.to_number().is_finite()
}

/// Use random base to prevent users hard code depending on
/// this auto generated marker id.
/// @return An positive integer.
pub fn getRandomIdBase() -> f64 {
    zrender::core::jsMath::round(mathRandom() * 9.0)
}

/// upstream: `Math.random()`. A small xorshift generator, seeded once per thread from the time.
fn mathRandom() -> f64 {
    thread_local!(static STATE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
    STATE.with(|state| {
        let mut x = state.get();
        if x == 0 {
            x = zrender::core::platform::getTime().to_bits() | 1;
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        state.set(x);
        (x >> 11) as f64 / (1u64 << 53) as f64
    })
}

/// Get the greatest common divisor.
pub fn getGreatestCommonDividor(a: f64, b: f64) -> f64 {
    if b == 0.0 { a } else { getGreatestCommonDividor(b, a % b) }
}

/// Get the least common multiple.
pub fn getLeastCommonMultiple(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a * b / getGreatestCommonDividor(a, b)),
        _ => a.or(b),
    }
}

/// A number of an option, `None` if it is not specified. Not in upstream, where `null` is compared with `!= null`.
pub fn optionalNumber(value: &Value) -> Option<f64> {
    if value.is_nullish() { None } else { Some(value.to_number()) }
}
