// Ported from echarts/src/component/calendar/CalendarView.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::graphic::shape::{PolylineShape, RectShape};
use zrender::graphic::{Path, ZRText};
use zrender::El;

use crate::coord::calendar::{calendarOf, Calendar, CalendarParsedDateInfo, CalendarParsedDateRangeInfo};
use crate::core::locale::getLocale;
use crate::core::Api;
use crate::label::labelStyle::{createTextStyle, TextCommonParams};
use crate::model::{ComponentModel, GlobalModel, Model};
use crate::util::date::{Date, DateField};
use crate::util::format::formatTplSimple;
use crate::util::layout::LayoutOrient;
use crate::util::number::{parseDate, parsePercent};
use crate::view::{View, ViewHooks};

/// What upstream keeps in the view while it is rendered
#[derive(Default)]
struct Lines {
    /// top/left line points
    _tlpoints: Vec<[f64; 2]>,

    /// bottom/right line points
    _blpoints: Vec<[f64; 2]>,

    /// first day of month
    _firstDayOfMonth: Vec<CalendarParsedDateInfo>,

    /// first day point of month
    _firstDayPoints: Vec<[f64; 2]>,
}

pub struct CalendarView;

impl ViewHooks for CalendarView {
    fn render(
        &self, this: &Rc<View>, calendarModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, _api: &Api, _payload: &Value,
    ) {
        let group = &this.group;

        group.removeAll();

        let Some(coordSys) = calendarOf(calendarModel) else { return };

        // range info
        let rangeData = coordSys.getRangeInfo();
        let orient = coordSys.getOrient();

        // (Upstream throws an error if the range is invalid.)
        if rangeData.start.time.is_nan() || rangeData.end.time.is_nan() {
            return;
        }

        // locale
        let localeModel = ecModel.getLocaleModel();

        _renderDayRect(calendarModel, &coordSys, rangeData, group);

        // _renderLines must be called prior to following function
        let lines = _renderLines(calendarModel, &coordSys, rangeData, orient, group);

        _renderYearText(calendarModel, &lines, rangeData, orient, group);

        _renderMonthText(calendarModel, &lines, localeModel, orient, group);

        _renderWeekText(calendarModel, &coordSys, localeModel, rangeData, orient, group);
    }
}

// render day rect
fn _renderDayRect(
    calendarModel: &ComponentModel, coordSys: &Calendar, rangeData: &CalendarParsedDateRangeInfo, group: &El,
) {
    let itemRectStyleModel = calendarModel.getModel("itemStyle").getItemStyle(&[], None);
    let sw = coordSys.getCellWidth();
    let sh = coordSys.getCellHeight();

    let mut i = rangeData.start.date;
    while i.0 <= rangeData.end.time {
        let point = coordSys.dataToCalendarLayout(i, false).tl;

        // every rect
        let rect =
            Path::new(RectShape { x: point[0], y: point[1], width: sw, height: sh, ..RectShape::default() });
        rect.attrKey("cursor", "default".into());
        rect.setStyle(&itemRectStyleModel);

        group.add(&rect);

        i = coordSys.getNextNDay(i, 1.0).date;
    }
}

// render separate line
fn _renderLines(
    calendarModel: &ComponentModel, coordSys: &Calendar, rangeData: &CalendarParsedDateRangeInfo, orient: LayoutOrient,
    group: &El,
) -> Lines {
    let lineStyleModel = calendarModel.getModel(["splitLine", "lineStyle"]).getLineStyle(&[]);
    let show = calendarModel.get(["splitLine", "show"]).truthy();

    let lineWidth = lineStyleModel.at("lineWidth").to_number();

    let mut lines = Lines::default();

    let mut addPoints = |date: Date| {
        lines._firstDayOfMonth.push(coordSys.getDateInfo(date));
        lines._firstDayPoints.push(coordSys.dataToCalendarLayout(date, false).tl);

        let points = _getLinePointsOfOneWeek(coordSys, date, orient);

        lines._tlpoints.push(points[0]);
        lines._blpoints.push(points[points.len() - 1]);

        if show {
            _drawSplitline(points, &lineStyleModel, group);
        }
    };
    let formatedDate = |date: &CalendarParsedDateInfo| parseDate(&date.formatedDate().into());

    let mut firstDay = rangeData.start;

    let mut i = 0;
    while firstDay.time <= rangeData.end.time {
        addPoints(formatedDate(&firstDay));

        if i == 0 {
            let month = format!("{}-{}", rangeData.start.yStr(), rangeData.start.mStr());
            firstDay = coordSys.getDateInfo(parseDate(&month.into()));
        }

        let date = firstDay.date;
        firstDay = coordSys.getDateInfo(date.set(DateField::Month, date.get(DateField::Month, false) + 1.0, false));
        i += 1;
    }

    addPoints(formatedDate(&coordSys.getNextNDay(rangeData.end.date, 1.0)));

    if show {
        // render top/left line
        _drawSplitline(_getEdgesPoints(&lines._tlpoints, lineWidth, orient), &lineStyleModel, group);

        // render bottom/right line
        _drawSplitline(_getEdgesPoints(&lines._blpoints, lineWidth, orient), &lineStyleModel, group);
    }

    lines
}

// get points at both ends
fn _getEdgesPoints(points: &[[f64; 2]], lineWidth: f64, orient: LayoutOrient) -> Vec<[f64; 2]> {
    let mut rs = vec![points[0], points[points.len() - 1]];
    let idx = orient.index();

    // both ends of the line are extend half lineWidth
    rs[0][idx] -= lineWidth / 2.0;
    rs[1][idx] += lineWidth / 2.0;

    rs
}

// render split line
fn _drawSplitline(points: Vec<[f64; 2]>, lineStyle: &Object, group: &El) {
    let poyline = Path::new(PolylineShape { points: Some(Rc::new(points)), ..PolylineShape::default() });
    poyline.z2.set(20.0);
    poyline.setStyle(lineStyle);

    group.add(&poyline);
}

// render month line of one week points
fn _getLinePointsOfOneWeek(coordSys: &Calendar, date: Date, orient: LayoutOrient) -> Vec<[f64; 2]> {
    let parsedDate = coordSys.getDateInfo(date);

    let mut points = Vec::new();

    for i in 0..7 {
        let tmpD = coordSys.getNextNDay(parsedDate.date, i as f64);
        let point = coordSys.dataToCalendarLayout(tmpD.date, false);

        let day = tmpD.day as usize;
        // (With a `firstDay` that is not from 0 to 6 there can be less or more than 7 days.)
        points.resize(points.len().max(2 * day + 2), [f64::NAN; 2]);
        points[2 * day] = point.tl;
        points[2 * day + 1] = if orient == LayoutOrient::Horizontal { point.bl } else { point.tr };
    }

    points
}

fn _formatterLabel(formatter: &Value, params: Object) -> Value {
    if let Some(formatter) = formatter.as_str().filter(|formatter| !formatter.is_empty()) {
        return formatTplSimple(formatter, &params, false).into();
    }

    if let Some(formatter) = formatter.as_func() {
        return (formatter.0)(&[params.into()]);
    }

    params.at("nameMap").clone()
}

fn createText(labelModel: &Model, content: Value, position: Object) -> El {
    let mut style =
        createTextStyle(labelModel, Some(&obj! { text: content }), &TextCommonParams::default(), false, false);
    style.extend(&position);
    let text = ZRText::new(style);
    text.z2.set(30.0);
    text.silent.set(labelModel.get("silent").truthy());
    text
}

/// @return The properties of the text, without its style, and its style
fn _yearTextPositionControl(point: [f64; 2], position: &str, margin: f64) -> (Object, Object) {
    let [mut x, mut y] = point;
    let mut aligns = ["center", "bottom"];

    if position == "bottom" {
        y += margin;
        aligns = ["center", "top"];
    } else if position == "left" {
        x -= margin;
    } else if position == "right" {
        x += margin;
        aligns = ["center", "top"];
    } else {
        // top
        y -= margin;
    }

    let mut rotate = 0.0;
    if position == "left" || position == "right" {
        rotate = PI / 2.0;
    }

    (obj! { rotation: rotate, x: x, y: y }, obj! { align: aligns[0], verticalAlign: aligns[1] })
}

// render year
fn _renderYearText(
    calendarModel: &ComponentModel, lines: &Lines, rangeData: &CalendarParsedDateRangeInfo, orient: LayoutOrient,
    group: &El,
) {
    let yearLabel = calendarModel.getModel("yearLabel");

    if !yearLabel.get("show").truthy() {
        return;
    }

    let margin = yearLabel.get("margin").to_number();
    let pos = yearLabel.get("position");
    let default = if orient != LayoutOrient::Horizontal { "top" } else { "left" };
    let pos = pos.as_str().filter(|pos| !pos.is_empty()).unwrap_or(default);

    let points = [lines._tlpoints[lines._tlpoints.len() - 1], lines._blpoints[0]];
    let xc = (points[0][0] + points[1][0]) / 2.0;
    let yc = (points[0][1] + points[1][1]) / 2.0;

    let idx = orient.index();

    let posPoint = match pos {
        "bottom" => [xc, points[1 - idx][1]],
        "left" => [points[1 - idx][0], yc],
        "right" => [points[idx][0], yc],
        _ => [xc, points[idx][1]],
    };

    let mut name = rangeData.start.yStr();

    if rangeData.end.y > rangeData.start.y {
        name = format!("{name}-{}", rangeData.end.yStr());
    }

    let formatter = yearLabel.get("formatter");

    let params = obj! {
        start: rangeData.start.yStr(),
        end: rangeData.end.yStr(),
        nameMap: name,
    };

    let content = _formatterLabel(&formatter, params);

    let yearText = createText(&yearLabel, content, Object::new());
    let (props, style) = _yearTextPositionControl(posPoint, pos, margin);
    yearText.attr(&props);
    yearText.setStyle(&style);

    group.add(&yearText);
}

fn _monthTextPositionControl(
    point: [f64; 2], isCenter: bool, orient: LayoutOrient, position: &Value, margin: f64,
) -> Object {
    let mut align = "left";
    let mut vAlign = "top";
    let [mut x, mut y] = point;

    if orient == LayoutOrient::Horizontal {
        y += margin;

        if isCenter {
            align = "center";
        }

        if position.is("start") {
            vAlign = "bottom";
        }
    } else {
        x += margin;

        if isCenter {
            vAlign = "middle";
        }

        if position.is("start") {
            align = "right";
        }
    }

    obj! { x: x, y: y, align: align, verticalAlign: vAlign }
}

/// What the locale called `nameMap`, or else that of the chart, has for `key`
fn getLocaleTime(nameMap: &Value, localeModel: &Model, key: &str) -> Value {
    // case-sensitive
    match nameMap.as_str().filter(|nameMap| !nameMap.is_empty()).and_then(getLocale) {
        Some(locale) => locale.get("time").get(key).clone(),
        None => localeModel.get(["time", key]),
    }
}

/// `nameMap[index]`, where `nameMap` can also be an object like `{0: 'Sunday'}`
fn nameAt(nameMap: &Value, index: usize) -> Value {
    if nameMap.is_object() { nameMap.get(&index.to_string()).clone() } else { nameMap.at(index).clone() }
}

// render month and year text
fn _renderMonthText(
    calendarModel: &ComponentModel, lines: &Lines, localeModel: &Model, orient: LayoutOrient, group: &El,
) {
    let monthLabel = calendarModel.getModel("monthLabel");

    if !monthLabel.get("show").truthy() {
        return;
    }

    let mut nameMap = monthLabel.get("nameMap");
    let mut margin = monthLabel.get("margin").to_number();
    let pos = monthLabel.get("position");
    let align = monthLabel.get("align");

    let termPoints = [&lines._tlpoints, &lines._blpoints];

    if !nameMap.truthy() || nameMap.as_str().is_some() {
        // PENDING
        // for ZH locale, original form is `一月` but current form is `1月`
        nameMap = getLocaleTime(&nameMap, localeModel, "monthAbbr");
    }

    let idx = if pos.is("start") { 0 } else { 1 };
    let axis = orient.index();
    margin = if pos.is("start") { -margin } else { margin };
    let isCenter = align.is("center");

    let formatter = monthLabel.get("formatter");

    for i in 0..termPoints[idx].len() - 1 {
        let mut tmp = termPoints[idx][i];
        let firstDay = &lines._firstDayOfMonth[i];

        if isCenter {
            let firstDayPoints = lines._firstDayPoints[i];
            tmp[axis] = (firstDayPoints[axis] + termPoints[0][i + 1][axis]) / 2.0;
        }

        let name = nameAt(&nameMap, firstDay.m as usize - 1);
        let yyyy = firstDay.yStr();
        let yy = yyyy.get(2..).unwrap_or("").to_string();
        let params = obj! {
            yyyy: yyyy,
            yy: yy,
            MM: firstDay.mStr(),
            M: firstDay.m,
            nameMap: name,
        };

        let content = _formatterLabel(&formatter, params);

        let position = _monthTextPositionControl(tmp, isCenter, orient, &pos, margin);
        group.add(&createText(&monthLabel, content, position));
    }
}

fn _weekTextPositionControl(
    point: [f64; 2], orient: LayoutOrient, position: &Value, margin: f64, cellSize: [f64; 2],
) -> Object {
    let mut align = "center";
    let mut vAlign = "middle";
    let [mut x, mut y] = point;
    let isStart = position.is("start");
    let sign = if isStart { 1.0 } else { -1.0 };

    if orient == LayoutOrient::Horizontal {
        x = x + margin + sign * cellSize[0] / 2.0;
        align = if isStart { "right" } else { "left" };
    } else {
        y = y + margin + sign * cellSize[1] / 2.0;
        vAlign = if isStart { "bottom" } else { "top" };
    }

    obj! { x: x, y: y, align: align, verticalAlign: vAlign }
}

// render weeks
fn _renderWeekText(
    calendarModel: &ComponentModel, coordSys: &Calendar, localeModel: &Model, rangeData: &CalendarParsedDateRangeInfo,
    orient: LayoutOrient, group: &El,
) {
    let dayLabel = calendarModel.getModel("dayLabel");

    if !dayLabel.get("show").truthy() {
        return;
    }

    let pos = dayLabel.get("position");
    let mut nameMap = dayLabel.get("nameMap");
    let margin = dayLabel.get("margin");
    let firstDayOfWeek = coordSys.getFirstDayOfWeek();

    if !nameMap.truthy() || nameMap.as_str().is_some() {
        // Use the first letter of `dayOfWeekAbbr` if `dayOfWeekShort` doesn't exist in the locale file
        let dayOfWeekShort = getLocaleTime(&nameMap, localeModel, "dayOfWeekShort");
        nameMap = if dayOfWeekShort.truthy() {
            dayOfWeekShort
        } else {
            let dayOfWeekAbbr = getLocaleTime(&nameMap, localeModel, "dayOfWeekAbbr");
            let first = |val: &Value| val.as_str().map(|val| val.chars().take(1).collect::<String>()).into();
            dayOfWeekAbbr.as_array().unwrap_or(&[]).iter().map(first).collect::<Vec<Value>>().into()
        };
    }

    let mut start = coordSys.getNextNDay(rangeData.end.date, 7.0 - rangeData.lweek).date;

    let cellSize = [coordSys.getCellWidth(), coordSys.getCellHeight()];
    let mut margin = parsePercent(&margin, cellSize[1].min(cellSize[0]), 0.0);

    if pos.is("start") {
        start = coordSys.getNextNDay(rangeData.start.date, -(7.0 + rangeData.fweek)).date;
        margin = -margin;
    }

    for i in 0..7 {
        let tmpD = coordSys.getNextNDay(start, i as f64);
        let point = coordSys.dataToCalendarLayout(tmpD.date, false).center;
        let day = ((i as f64 + firstDayOfWeek) % 7.0).abs();
        let text = nameAt(&nameMap, day as usize);
        let position = _weekTextPositionControl(point, orient, &pos, margin, cellSize);
        group.add(&createText(&dayLabel, text, position));
    }
}
