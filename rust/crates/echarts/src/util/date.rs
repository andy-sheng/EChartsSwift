//! The parts of JavaScript's `Date` that ECharts needs. Hand-written, not a translation.

use zrender::core::platform::getTimezoneOffset;

const MS_PER_DAY: f64 = 86_400_000.0;
const MS_PER_MINUTE: f64 = 60_000.0;

/// Milliseconds since 1970 in UTC. NaN is an invalid date.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Date(pub f64);

/// Which part of a date `Date::set` changes. The number is its index in `Date::fields`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DateField {
    FullYear = 0,
    /// From 0
    Month = 1,
    /// From 1
    Date = 2,
    Hours = 3,
    Minutes = 4,
    Seconds = 5,
    Milliseconds = 6,
}

/// Days since 1970 of a day in the Gregorian calendar. `month` is from 0 to 11.
fn days_from_civil(year: f64, month: f64, day: f64) -> f64 {
    // The year begins in March, so that the leap day is its last one.
    let year = if month < 2.0 { year - 1.0 } else { year };
    let month = (month + 10.0) % 12.0;
    let era = (year / 400.0).floor();
    let year_of_era = year - era * 400.0;
    let day_of_year = ((153.0 * month + 2.0) / 5.0).floor() + day - 1.0;
    let day_of_era = year_of_era * 365.0 + (year_of_era / 4.0).floor() - (year_of_era / 100.0).floor() + day_of_year;
    era * 146_097.0 + day_of_era - 719_468.0
}

/// Year, month from 0 and day of a number of days since 1970
fn civil_from_days(days: f64) -> [f64; 3] {
    let days = days + 719_468.0;
    let era = (days / 146_097.0).floor();
    let day_of_era = days - era * 146_097.0;
    let year_of_era = ((day_of_era - (day_of_era / 1460.0).floor() + (day_of_era / 36_524.0).floor()
        - (day_of_era / 146_096.0).floor())
        / 365.0)
        .floor();
    let day_of_year =
        day_of_era - (365.0 * year_of_era + (year_of_era / 4.0).floor() - (year_of_era / 100.0).floor());
    let month = ((5.0 * day_of_year + 2.0) / 153.0).floor();
    let day = day_of_year - ((153.0 * month + 2.0) / 5.0).floor() + 1.0;
    let month = (month + 2.0) % 12.0;
    let year = year_of_era + era * 400.0 + if month < 2.0 { 1.0 } else { 0.0 };
    [year, month, day]
}

/// `Date.UTC(...)`. A field may be outside of its usual range.
fn utc(fields: [f64; 7]) -> f64 {
    let [year, month, day, hours, minutes, seconds, ms] = fields.map(f64::trunc);
    let year = year + (month / 12.0).floor();
    let days = days_from_civil(year, month.rem_euclid(12.0), 1.0) + day - 1.0;
    days * MS_PER_DAY + hours * 3_600_000.0 + minutes * MS_PER_MINUTE + seconds * 1000.0 + ms
}

/// The time at which a clock shows `local`.
fn from_local(local: f64) -> f64 {
    if !local.is_finite() {
        return f64::NAN;
    }
    // When the clock is set back, the first one of the two times counts; when it is set forward, a time that does not
    // exist is taken as if the clock was not set yet.
    let before = getTimezoneOffset(local - MS_PER_DAY);
    let time = local + before * MS_PER_MINUTE;
    if getTimezoneOffset(time) == before {
        return time;
    }
    let after = getTimezoneOffset(local + MS_PER_DAY);
    let later = local + after * MS_PER_MINUTE;
    if getTimezoneOffset(later) == after { later } else { time }
}

impl Date {
    pub const INVALID: Date = Date(f64::NAN);

    /// `new Date(time)`: times out of the range of JavaScript's `Date` are invalid.
    pub fn from_time(time: f64) -> Date {
        if time.abs() <= 8.64e15 { Date(time.trunc()) } else { Date::INVALID }
    }

    /// `new Date(year, month, …)`, or `new Date(Date.UTC(year, month, …))`
    pub fn new(fields: [f64; 7], isUTC: bool) -> Date {
        let time = utc(fields);
        Date(if isUTC { time } else { from_local(time) })
    }

    /// Year, month from 0, day from 1, hours, minutes, seconds, milliseconds
    pub fn fields(self, isUTC: bool) -> [f64; 7] {
        let local = self.local(isUTC);
        let days = (local / MS_PER_DAY).floor();
        let time = local - days * MS_PER_DAY;
        let [year, month, day] = civil_from_days(days);
        let part = |size: f64, count: f64| (time / size).floor() % count;
        [year, month, day, part(3_600_000.0, 24.0), part(MS_PER_MINUTE, 60.0), part(1000.0, 60.0), time % 1000.0]
    }

    pub fn get(self, field: DateField, isUTC: bool) -> f64 {
        self.fields(isUTC)[field as usize]
    }

    /// 0 for Sunday
    pub fn day_of_week(self, isUTC: bool) -> f64 {
        ((self.local(isUTC) / MS_PER_DAY).floor() + 4.0).rem_euclid(7.0)
    }

    fn local(self, isUTC: bool) -> f64 {
        if isUTC || self.0.is_nan() { self.0 } else { self.0 - getTimezoneOffset(self.0) * MS_PER_MINUTE }
    }

    #[must_use]
    pub fn set(self, field: DateField, value: f64, isUTC: bool) -> Date {
        let mut fields = self.fields(isUTC);
        fields[field as usize] = value;
        Date::new(fields, isUTC)
    }
}
