// Ported from echarts/src/coord/calendar/Calendar.ts — keep in sync with upstream

use std::rc::{Rc, Weak};

use jsvalue::{obj, Str, Value};
use zrender::core::platform;
use zrender::core::BoundingRect;

use super::calendar_model::getCellSize;
use crate::coord::{downcast, CoordinateSystem, CoordinateSystemDataLayout, CoordinateSystemMaster};
use crate::core::coordinateSystem::{injectCoordSysByOption, simpleCoordSysInjectionProvider, InjectCoordSysOpt};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::date::{Date, DateField};
use crate::util::graphic::expandOrShrinkRect;
use crate::util::layout::{getLayoutRect, LayoutOrient};
use crate::util::model::ParsedModelFinder;
use crate::util::number::parseDate;
use crate::util::types::DimensionType;

// (24*60*60*1000)
const PROXIMATE_ONE_DAY: f64 = 86400000.0;

#[derive(Debug, Clone, Copy)]
pub struct CalendarParsedDateRangeInfo {
    /// `start` and `end` have the days of upstream's `range`.
    pub start: CalendarParsedDateInfo,
    pub end: CalendarParsedDateInfo,
    pub allDay: f64,
    pub weeks: f64,
    pub nthWeek: f64,
    pub fweek: f64,
    pub lweek: f64,
}

/// (Upstream has the parts as strings. Here they are made only where they are needed, because there is one of these for
/// every item of the data.)
#[derive(Debug, Clone, Copy)]
pub struct CalendarParsedDateInfo {
    /// local full year, eg., `1940`
    pub y: f64,
    /// local month, from 1 to 12, see `mStr`
    pub m: f64,
    /// local date, from 1 to 31 (if exists), see `dStr`
    pub d: f64,
    /// It is not date.getDay(). It is the location of the cell in a week, from 0 to 6,
    pub day: f64,
    /// Timestamp
    pub time: f64,
    /// The original date object
    pub date: Date,
}

impl CalendarParsedDateInfo {
    pub fn yStr(&self) -> String {
        Value::Num(self.y).to_js_string().to_string()
    }

    /// from '01' to '12'
    pub fn mStr(&self) -> String {
        twoDigits(self.m)
    }

    /// from '01' to '31'
    pub fn dStr(&self) -> String {
        twoDigits(self.d)
    }

    /// yyyy-MM-dd
    pub fn formatedDate(&self) -> String {
        format!("{}-{}-{}", self.yStr(), self.mStr(), self.dStr())
    }

    /// `parseDate(this.formatedDate)`: the beginning of the day
    fn formatedDateParsed(&self) -> Date {
        // (`parseDate` knows only years with four digits.)
        if (1000.0..=9999.0).contains(&self.y) {
            Date::new([self.y, self.m - 1.0, self.d, 0.0, 0.0, 0.0, 0.0], false)
        } else {
            Date::INVALID
        }
    }

    pub fn to_value(&self) -> Value {
        obj! {
            y: self.yStr(),
            m: self.mStr(),
            d: self.dStr(),
            day: self.day,
            time: self.time,
            formatedDate: self.formatedDate(),
            date: self.date.0,
        }
        .into()
    }
}

fn twoDigits(n: f64) -> String {
    let str = Value::Num(n).to_js_string();
    if n < 10.0 { format!("0{str}") } else { str.to_string() }
}

#[derive(Debug, Clone, Copy)]
pub struct CalendarCellRect {
    pub center: [f64; 2],
    pub tl: [f64; 2],
    pub tr: [f64; 2],
    pub br: [f64; 2],
    pub bl: [f64; 2],
}

pub const CALENDAR_DIMENSIONS: [&str; 2] = ["time", "value"];
pub const CALENDAR_DIMENSION_TYPES: [(&str, DimensionType); 1] = [("time", DimensionType::Time)];

pub struct Calendar {
    _model: Weak<ComponentModel>,

    _rect: BoundingRect,

    _sw: f64,
    _sh: f64,
    _orient: LayoutOrient,

    _firstDayOfWeek: f64,

    _rangeInfo: CalendarParsedDateRangeInfo,

    _lineWidth: f64,
}

/// The calendar of a calendar component or of a series on it
pub fn calendarOf(model: &ComponentModel) -> Option<Rc<Calendar>> {
    downcast(model.coordinateSystem()?)
}

impl Calendar {
    fn new(calendarModel: &Rc<ComponentModel>, api: &Api) -> Calendar {
        // upstream: `_update`
        // (Upstream throws an error later if it is no number.)
        let firstDay = calendarModel.getModel("dayLabel").get("firstDay").to_number();
        let _firstDayOfWeek = if firstDay.is_finite() { firstDay } else { 0.0 };
        let _orient = LayoutOrient::parse(&calendarModel.get("orient"));
        let _lineWidth = calendarModel.getModel("itemStyle").getItemStyle(&[], None).at("lineWidth").clone();

        let _rangeInfo = getRangeInfo(_initRangeOption(calendarModel, _firstDayOfWeek), _firstDayOfWeek);
        let weeks = if _rangeInfo.weeks == 0.0 || _rangeInfo.weeks.is_nan() { 1.0 } else { _rangeInfo.weeks };
        let whNames = ["width", "height"];
        let cellSize = getCellSize(calendarModel);
        let mut layoutParams = calendarModel.getBoxLayoutParams();
        let cellNumbers = if _orient == LayoutOrient::Horizontal { [weeks, 7.0] } else { [7.0, weeks] };

        let cellSizeSpecified =
            |cellSize: &Value| (!cellSize.is_nullish() && !cellSize.is("auto")).then(|| cellSize.to_number());

        for idx in 0..2 {
            if let Some(cellSize) = cellSizeSpecified(&cellSize[idx]) {
                layoutParams.set(whNames[idx], cellSize * cellNumbers[idx]);
            }
        }

        let whGlobal = BoundingRect::new(0.0, 0.0, api.getWidth(), api.getHeight());
        let calendarRect = getLayoutRect(&layoutParams, &whGlobal, &Value::Undefined).rect;

        let size = |idx: usize, wh: f64| cellSizeSpecified(&cellSize[idx]).unwrap_or(wh / cellNumbers[idx]);

        Calendar {
            _model: Rc::downgrade(calendarModel),
            _rect: calendarRect,
            // Has been calculated out number.
            _sw: size(0, calendarRect.width),
            _sh: size(1, calendarRect.height),
            _orient,
            _firstDayOfWeek,
            _rangeInfo,
            _lineWidth: if _lineWidth.truthy() { _lineWidth.to_number() } else { 0.0 },
        }
    }

    pub fn getRangeInfo(&self) -> &CalendarParsedDateRangeInfo {
        &self._rangeInfo
    }

    pub fn getRect(&self) -> BoundingRect {
        self._rect
    }

    pub fn getCellWidth(&self) -> f64 {
        self._sw
    }

    pub fn getCellHeight(&self) -> f64 {
        self._sh
    }

    pub fn getOrient(&self) -> LayoutOrient {
        self._orient
    }

    /// getFirstDayOfWeek
    ///
    /// @example
    ///     0 : start at Sunday
    ///     1 : start at Monday
    pub fn getFirstDayOfWeek(&self) -> f64 {
        self._firstDayOfWeek
    }

    /// get date info
    pub fn getDateInfo(&self, date: Date) -> CalendarParsedDateInfo {
        getDateInfo(date, self._firstDayOfWeek)
    }

    pub fn getNextNDay(&self, date: Date, n: f64) -> CalendarParsedDateInfo {
        getNextNDay(date, n, self._firstDayOfWeek)
    }

    /// Convert a time data(time, value) item to (x, y) point.
    ///
    /// @param clamp By default `true`
    // TODO Clamp of calendar is not same with cartesian coordinate systems.
    // It will return NaN if data exceeds.
    pub fn dateToPoint(&self, data: Date, clamp: bool) -> [f64; 2] {
        let dayInfo = self.getDateInfo(data);
        let range = &self._rangeInfo;

        // if not in range return [NaN, NaN]
        if clamp && !(dayInfo.time >= range.start.time && dayInfo.time < range.end.time + PROXIMATE_ONE_DAY) {
            return [f64::NAN; 2];
        }

        let week = dayInfo.day;
        let nthWeek = getRangeInfo([range.start.date, dayInfo.formatedDateParsed()], self._firstDayOfWeek).nthWeek;

        if self._orient == LayoutOrient::Vertical {
            [
                self._rect.x + week * self._sw + self._sw / 2.0,
                self._rect.y + nthWeek * self._sh + self._sh / 2.0,
            ]
        } else {
            [
                self._rect.x + nthWeek * self._sw + self._sw / 2.0,
                self._rect.y + week * self._sh + self._sh / 2.0,
            ]
        }
    }

    /// `dataToPoint` for `OptionDataValueDate | OptionDataValueDate[]`
    pub fn valueToPoint(&self, data: &Value, clamp: bool) -> [f64; 2] {
        self.dateToPoint(parseDate(if data.is_array() { data.at(0) } else { data }), clamp)
    }

    /// `dataToLayout`
    ///
    /// @param clamp By default `true`
    pub fn valueToLayout(&self, data: &Value, clamp: bool) -> CoordinateSystemDataLayout {
        let point = self.valueToPoint(data, clamp);
        let rect = BoundingRect::new(point[0] - self._sw / 2.0, point[1] - self._sh / 2.0, self._sw, self._sh);

        let mut contentRect = rect;
        expandOrShrinkRect(&mut contentRect, [self._lineWidth / 2.0; 4], true, true, [0.0; 2]);

        CoordinateSystemDataLayout { rect, contentRect: Some(contentRect), matrixXYLocatorRange: None }
    }

    /// Convert a time date item to (x, y) four point.
    pub fn dataToCalendarLayout(&self, data: Date, clamp: bool) -> CalendarCellRect {
        let point = self.dateToPoint(data, clamp);
        CalendarCellRect {
            center: point,
            tl: [point[0] - self._sw / 2.0, point[1] - self._sh / 2.0],
            tr: [point[0] + self._sw / 2.0, point[1] - self._sh / 2.0],
            br: [point[0] + self._sw / 2.0, point[1] + self._sh / 2.0],
            bl: [point[0] - self._sw / 2.0, point[1] + self._sh / 2.0],
        }
    }

    /// Convert a (x, y) point to time date
    pub fn pointToDate(&self, point: [f64; 2]) -> Option<CalendarParsedDateInfo> {
        let nthX = ((point[0] - self._rect.x) / self._sw).floor() + 1.0;
        let nthY = ((point[1] - self._rect.y) / self._sh).floor() + 1.0;

        if self._orient == LayoutOrient::Vertical {
            return self._getDateByWeeksAndDay(nthY, nthX - 1.0);
        }

        self._getDateByWeeksAndDay(nthX, nthY - 1.0)
    }

    /// get date by nthWeeks and week day in range
    ///
    /// @param nthWeek the week
    /// @param day   the week day
    fn _getDateByWeeksAndDay(&self, nthWeek: f64, day: f64) -> Option<CalendarParsedDateInfo> {
        // (upstream: from `range`, the days as strings)
        let range = [&self._rangeInfo.start, &self._rangeInfo.end].map(CalendarParsedDateInfo::formatedDateParsed);
        let rangeInfo = getRangeInfo(range, self._firstDayOfWeek);

        if nthWeek > rangeInfo.weeks
            || (nthWeek == 0.0 && day < rangeInfo.fweek)
            || (nthWeek == rangeInfo.weeks && day > rangeInfo.lweek)
        {
            return None;
        }

        let nthDay = (nthWeek - 1.0) * 7.0 - rangeInfo.fweek + day;
        let date = rangeInfo.start.date.set(DateField::Date, rangeInfo.start.d + nthDay, false);

        Some(self.getDateInfo(date))
    }

    pub fn create(ecModel: &Rc<GlobalModel>, api: &Api) -> Vec<Rc<dyn CoordinateSystemMaster>> {
        let mut calendarList: Vec<Rc<dyn CoordinateSystemMaster>> = Vec::new();

        ecModel.eachComponent("calendar", |calendarModel, _| {
            let calendar = Rc::new(Calendar::new(calendarModel, api));
            calendarList.push(calendar.clone());
            calendarModel.series.coordinateSystem.replace(Some(calendar));
        });

        // Inject coordinate system
        ecModel.eachComponentOfAll(|_, componentModel, _| {
            injectCoordSysByOption(InjectCoordSysOpt {
                targetModel: componentModel,
                coordSysType: "calendar",
                coordSysProvider: &simpleCoordSysInjectionProvider,
                isDefaultDataCoordSys: false,
                allowNotFound: false,
            });
        });
        calendarList
    }

    fn isTarget(&self, finder: &ParsedModelFinder) -> bool {
        getCoordSys(finder).is_some_and(|coordSys| std::ptr::eq(Rc::as_ptr(&coordSys).cast::<()>(), <*const _>::cast(self)))
    }
}

/// upstream: `Calendar['getDateInfo']`
fn getDateInfo(date: Date, firstDayOfWeek: f64) -> CalendarParsedDateInfo {
    let [y, m, d, ..] = date.fields(false);
    let day = ((date.day_of_week(false) + 7.0 - firstDayOfWeek) % 7.0).abs();

    CalendarParsedDateInfo { y, m: m + 1.0, d, day, time: date.0, date }
}

/// upstream: `Calendar['getNextNDay']`
fn getNextNDay(date: Date, n: f64, firstDayOfWeek: f64) -> CalendarParsedDateInfo {
    if n == 0.0 {
        return getDateInfo(date, firstDayOfWeek);
    }
    getDateInfo(date.set(DateField::Date, date.get(DateField::Date, false) + n, false), firstDayOfWeek)
}

/// Whether `str` consists of groups of digits with separators, like `/^\d{4}[\/|-]\d{1,2}$/` for `count` = 2
fn isDateOf(str: &str, count: usize) -> bool {
    let groups: Vec<&str> = str.split(['/', '|', '-']).collect();
    let digits = |(i, group): (usize, &&str)| {
        (if i == 0 { 4..=4 } else { 1..=2 }).contains(&group.len()) && group.bytes().all(|b| b.is_ascii_digit())
    };
    groups.len() == count && groups.iter().enumerate().all(digits)
}

/// initRange
/// Normalize to an [start, end] array
fn _initRangeOption(calendarModel: &ComponentModel, firstDayOfWeek: f64) -> [Date; 2] {
    let mut range = calendarModel.get("range");

    // Convert [1990] to 1990
    if let Some([single]) = range.as_array() {
        range = single.clone();
    }

    let mut normalizedRange: Option<[Date; 2]> = None;
    match range.as_array() {
        None => {
            let rangeStr = range.to_js_string();
            // One year.
            if isDateOf(&rangeStr, 1) {
                normalizedRange =
                    Some(["01-01", "12-31"].map(|day| parseDate(&format!("{rangeStr}-{day}").into())));
            }
            // One month
            if isDateOf(&rangeStr, 2) {
                let start = getDateInfo(parseDate(&rangeStr.clone().into()), firstDayOfWeek);
                let firstDay = start.date.set(DateField::Month, start.date.get(DateField::Month, false) + 1.0, false);

                let end = getNextNDay(firstDay, -1.0, firstDayOfWeek);
                normalizedRange = Some([start.formatedDateParsed(), end.formatedDateParsed()]);
            }
            // One day
            if isDateOf(&rangeStr, 3) {
                normalizedRange = Some([parseDate(&rangeStr.into()); 2]);
            }
        }
        Some(range) => {
            normalizedRange = Some([0, 1].map(|index| parseDate(range.get(index).unwrap_or(jsvalue::undefined()))));
        }
    }

    let Some(mut normalizedRange) = normalizedRange else {
        platform::log("Invalid date range.");
        // Not handling it. (Upstream throws an error when it is rendered.)
        return [Date::INVALID; 2];
    };

    if normalizedRange[0].0 > normalizedRange[1].0 {
        normalizedRange.reverse();
        // (Upstream reverses the array of the option.)
        if let Some(range) = range.as_array() {
            let reversed: Vec<Value> = range.iter().rev().cloned().collect();
            normalizedRange = [0, 1].map(|index| parseDate(&reversed[index]));
            calendarModel.updateOption(|option| option.set("range", reversed));
        }
    }

    normalizedRange
}

/// range info
///
/// @param range range ['2017-01-01', '2017-07-08']
///  If range[0] > range[1], they will not be reversed.
///
/// upstream: `Calendar['_getRangeInfo']`
fn getRangeInfo(range: [Date; 2], firstDayOfWeek: f64) -> CalendarParsedDateRangeInfo {
    let mut parsedRange = range.map(|date| getDateInfo(date, firstDayOfWeek));

    let reversed = parsedRange[0].time > parsedRange[1].time;
    if reversed {
        parsedRange.reverse();
    }

    let mut allDay = (parsedRange[1].time / PROXIMATE_ONE_DAY).floor()
        - (parsedRange[0].time / PROXIMATE_ONE_DAY).floor()
        + 1.0;

    // Consider case1 (#11677 #10430):
    // Set the system timezone as "UK", set the range to `['2016-07-01', '2016-12-31']`

    // Consider case2:
    // Firstly set system timezone as "Time Zone: America/Toronto",
    // ```
    // let first = new Date(1478412000000 - 3600 * 1000 * 2.5);
    // let second = new Date(1478412000000);
    // let allDays = Math.floor(second / ONE_DAY) - Math.floor(first / ONE_DAY) + 1;
    // ```
    // will get wrong result because of DST. So we should fix it.
    let startDateNum = parsedRange[0].d;
    let endDateNum = parsedRange[1].d;
    let mut date = parsedRange[0].date.set(DateField::Date, startDateNum + allDay - 1.0, false);
    // The bias can not over a month, so just compare date.
    let mut dateNum = date.get(DateField::Date, false);
    if dateNum != endDateNum {
        let sign = if date.0 - parsedRange[1].time > 0.0 { 1.0 } else { -1.0 };
        while dateNum != endDateNum && (date.0 - parsedRange[1].time) * sign > 0.0 {
            allDay -= sign;
            date = date.set(DateField::Date, dateNum - sign, false);
            dateNum = date.get(DateField::Date, false);
        }
    }

    let weeks = ((allDay + parsedRange[0].day + 6.0) / 7.0).floor();
    let nthWeek = if reversed { -weeks + 1.0 } else { weeks - 1.0 };

    if reversed {
        parsedRange.reverse();
    }

    CalendarParsedDateRangeInfo {
        start: parsedRange[0],
        end: parsedRange[1],
        allDay,
        weeks,
        // From 0.
        nthWeek,
        fweek: parsedRange[0].day,
        lweek: parsedRange[1].day,
    }
}

impl CoordinateSystemMaster for Calendar {
    fn dimensions(&self) -> Vec<Str> {
        CALENDAR_DIMENSIONS.map(Str::from).to_vec()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self._model.upgrade()
    }

    fn convertToPixel(&self, _: &GlobalModel, finder: &ParsedModelFinder, value: &Value, _opt: &Value) -> Option<Value> {
        self.isTarget(finder).then(|| self.valueToPoint(value, true).to_vec().into())
    }

    fn convertToLayout(&self, _: &GlobalModel, finder: &ParsedModelFinder, value: &Value, _opt: &Value) -> Option<Value> {
        self.isTarget(finder).then(|| self.valueToLayout(value, true).to_value())
    }

    fn convertFromPixel(&self, _: &GlobalModel, finder: &ParsedModelFinder, pixel: &Value, _opt: &Value) -> Option<Value> {
        if !self.isTarget(finder) {
            return None;
        }
        self.pointToDate([pixel.at(0).to_number(), pixel.at(1).to_number()]).map(|date| date.time.into())
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        CoordinateSystem::containPoint(self, point)
    }

    fn getRect(&self) -> Option<BoundingRect> {
        Some(self._rect)
    }
}

impl CoordinateSystem for Calendar {
    fn type_(&self) -> &'static str {
        "calendar"
    }

    fn dimensions(&self) -> Vec<Str> {
        CALENDAR_DIMENSIONS.map(Str::from).to_vec()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self._model.upgrade()
    }

    fn dataToPoint(&self, data: &[Value], _clamp: bool) -> [f64; 2] {
        self.dateToPoint(parseDate(data.first().unwrap_or(jsvalue::undefined())), true)
    }

    /// Convert a (x, y) point to time data
    fn pointToData(&self, point: [f64; 2], _clamp: bool) -> Vec<f64> {
        self.pointToDate(point).map(|date| date.time).into_iter().collect()
    }

    fn dataToLayout(&self, data: &Value) -> Option<CoordinateSystemDataLayout> {
        Some(self.valueToLayout(data, true))
    }

    fn containPoint(&self, _point: [f64; 2]) -> bool {
        platform::log("Not implemented.");
        false
    }
}

fn getCoordSys(finder: &ParsedModelFinder) -> Option<Rc<Calendar>> {
    let model = finder.model("calendar").or_else(|| finder.model("series"))?;
    calendarOf(model)
}
