// Ported from echarts/src/component/calendar/CalendarView.ts — keep in sync with upstream
/*
* Licensed to the Apache Software Foundation (ASF) under one
* or more contributor license agreements.  See the NOTICE file
* distributed with this work for additional information
* regarding copyright ownership.  The ASF licenses this file
* to you under the Apache License, Version 2.0 (the
* "License"); you may not use this file except in compliance
* with the License.  You may obtain a copy of the License at
*
*   http://www.apache.org/licenses/LICENSE-2.0
*
* Unless required by applicable law or agreed to in writing,
* software distributed under the License is distributed on an
* "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
* KIND, either express or implied.  See the License for the
* specific language governing permissions and limitations
* under the License.
*/

import Foundation
import ZRenderKit

// upstream imports (mapped to this port; `→` marks the Swift symbol used):
//   import { isString, extend, map, isFunction } from 'zrender/src/core/util';
//     → ZRenderKit `util.isString` / `util.extend` / `util.map` / `util.isFunction`.
//   import * as graphic from '../../util/graphic';
//     → `graphic.Group` / `graphic.Rect` / `graphic.Polyline` / `graphic.Text` are the ZRenderKit
//       `Group` / `Rect` / `Polyline` / `ZRText`.
//   import {createTextStyle} from '../../label/labelStyle';
//     → `labelStyle.createTextStyle` (label/labelStyle.swift), through `calendarCreateTextStyle` below.
//   import { formatTplSimple } from '../../util/format';           → `format.formatTplSimple`.
//   import { parsePercent } from '../../util/number';              → `number.parsePercent`.
//   import type CalendarModel from '../../coord/calendar/CalendarModel';  → `CalendarModel` (sibling).
//   import {CalendarParsedDateRangeInfo, CalendarParsedDateInfo} from '../../coord/calendar/Calendar';
//     → `CalendarParsedDateRangeInfo` / `CalendarParsedDateInfo` (coord/calendar/Calendar.swift).
//   import type GlobalModel from '../../model/Global';            → `GlobalModel`.
//   import type ExtensionAPI from '../../core/ExtensionAPI';      → `ExtensionAPI`.
//   import { LayoutOrient, OptionDataValueDate, ZRTextAlign, ZRTextVerticalAlign } from '../../util/types';
//     → `LayoutOrient` (enum), `OptionDataValueDate` (= Any), `ZRTextAlign` (= TextAlign),
//       `ZRTextVerticalAlign` (= TextVerticalAlign).
//   import ComponentView from '../../view/Component';             → `ComponentView` (view/ComponentView.swift).
//   import { PathStyleProps } from 'zrender/src/graphic/Path';    → ZRenderKit `PathStyleProps`.
//   import { TextStyleProps, TextProps } from 'zrender/src/graphic/Text';
//     → ZRenderKit `TextStyleProps` / `TextProps` (`TextProps` = `DisplayableProps` = `ElementProps`).
//   import { LocaleOption, getLocaleModel } from '../../core/locale';
//     → `locale.getLocaleModel(_:)` (core/locale.swift); `ecModel.getLocaleModel()` gives the default one.
//   import type Model from '../../model/Model';                   → `Model`.

// upstream: class CalendarView extends ComponentView { ... }
// CONVENTIONS §2/§4: reference type extending the reference `ComponentView` → `final class`.
public final class CalendarView: ComponentView {

    // upstream: static type = 'calendar';
    public static let type = "calendar"
    // upstream: type = CalendarView.type;
    public let type = "calendar"

    /**
     * top/left line points
     */
    // upstream: private _tlpoints: number[][];
    private var _tlpoints: [[Double]] = []

    /**
     * bottom/right line points
     */
    // upstream: private _blpoints: number[][];
    private var _blpoints: [[Double]] = []

    /**
     * first day of month
     */
    // upstream: private _firstDayOfMonth: CalendarParsedDateInfo[];
    private var _firstDayOfMonth: [CalendarParsedDateInfo] = []

    /**
     * first day point of month
     */
    // upstream: private _firstDayPoints: number[][];
    private var _firstDayPoints: [[Double]] = []

    // upstream: render(calendarModel: CalendarModel, ecModel: GlobalModel, api: ExtensionAPI)
    //   The base `ComponentView.render` signature is (model, ecModel, api, payload); upstream declares
    //   only (calendarModel, ecModel, api) (payload optional in JS). The override matches the full base
    //   signature and narrows `model` to `CalendarModel` (cf. TitleView.render / SingleAxisView.render).
    public override func render(
        _ calendarModel: ComponentModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        let calendarModel = calendarModel as! CalendarModel

        let group = self.group

        _ = group.removeAll()

        // upstream: const coordSys = calendarModel.coordinateSystem;
        //   A calendar without a valid range has none, see `Calendar.create`.
        guard let coordSys = calendarModel.coordinateSystem as? Calendar else { return }

        // range info
        let rangeData = coordSys.getRangeInfo()
        let orient = coordSys.getOrient()

        // locale
        let localeModel = ecModel.getLocaleModel()

        self._renderDayRect(calendarModel, rangeData, group)

        // _renderLines must be called prior to following function
        self._renderLines(calendarModel, rangeData, orient, group)

        self._renderYearText(calendarModel, rangeData, orient, group)

        self._renderMonthText(calendarModel, localeModel, orient, group)

        self._renderWeekText(calendarModel, localeModel, rangeData, orient, group)
    }

    // render day rect
    private func _renderDayRect(
        _ calendarModel: CalendarModel, _ rangeData: CalendarParsedDateRangeInfo, _ group: Group
    ) {
        let coordSys = calendarModel.coordinateSystem as! Calendar
        let itemRectStyleModel = calendarModel.getModel("itemStyle").getItemStyle()
        let sw = coordSys.getCellWidth()
        let sh = coordSys.getCellHeight()

        // upstream: for (let i = rangeData.start.time; i <= rangeData.end.time; i = coordSys.getNextNDay(i, 1).time)
        var i = rangeData.start.time
        while i <= rangeData.end.time {

            let point = coordSys.dataToCalendarLayout([i], false).tl

            // every rect
            // upstream: new graphic.Rect({ shape: {x, y, width, height}, cursor: 'default', style: itemRectStyleModel })
            var shape = RectShape()
            shape.x = point[0]
            shape.y = point[1]
            shape.width = sw
            shape.height = sh
            let rect = Rect(["shape": shape as PathShape])
            rect.cursor = "default"
            rect.useStyle(barStyleFromDict(itemRectStyleModel))

            _ = group.add(rect)

            i = coordSys.getNextNDay(i, 1).time
        }

    }

    // render separate line
    private func _renderLines(
        _ calendarModel: CalendarModel,
        _ rangeData: CalendarParsedDateRangeInfo,
        _ orient: LayoutOrient,
        _ group: Group
    ) {

        // upstream: const self = this;  — the nested `addPoints` closure captures `self` directly.

        let coordSys = calendarModel.coordinateSystem as! Calendar

        // upstream: const lineStyleModel = calendarModel.getModel(['splitLine', 'lineStyle']).getLineStyle();
        //   getLineStyle() returns the dynamic style bag ([String: Any]); bridged once to `PathStyleProps`.
        let lineStyleDict = calendarModel.getModel(["splitLine", "lineStyle"]).getLineStyle()
        let lineStyleModel = barStyleFromDict(lineStyleDict)
        let show = number.jsTruthy(calendarModel.get(["splitLine", "show"]))

        // upstream: const lineWidth = lineStyleModel.lineWidth;
        //   Read with `number.optionNumber` (NOT a bare `as? Double`) — the Int-vs-Double option-read trap (CONVENTIONS
        //   trap #1); default to 0 when absent (JS would carry `undefined` into `lineWidth / 2` → NaN).
        let lineWidth = number.optionNumber(lineStyleDict["lineWidth"]) ?? 0

        self._tlpoints = []
        self._blpoints = []
        self._firstDayOfMonth = []
        self._firstDayPoints = []


        // upstream: function addPoints(date) { ... } (hoisted; called below). Modeled as a local closure.
        func addPoints(_ date: OptionDataValueDate) {

            self._firstDayOfMonth.append(coordSys.getDateInfo(date))
            self._firstDayPoints.append(coordSys.dataToCalendarLayout([date], false).tl)

            let points = self._getLinePointsOfOneWeek(calendarModel, date, orient)

            self._tlpoints.append(points[0])
            self._blpoints.append(points[points.count - 1])

            // upstream: show && self._drawSplitline(points, lineStyleModel, group);
            if show { self._drawSplitline(points, lineStyleModel, group) }
        }

        var firstDay = rangeData.start

        // upstream: for (let i = 0; firstDay.time <= rangeData.end.time; i++)
        var i = 0
        while firstDay.time <= rangeData.end.time {
            addPoints(firstDay.formatedDate)

            if i == 0 {
                firstDay = coordSys.getDateInfo(rangeData.start.y + "-" + rangeData.start.m)
            }

            // upstream: const date = firstDay.date; date.setMonth(date.getMonth() + 1);
            //   `JSDate` is a reference type, so the in-place setMonth mutation mirrors JS directly.
            //   `getDateInfo` re-parses via number.parseDate, so pass the wrapped Foundation.Date.
            let date = firstDay.date
            date.setMonth(date.getMonth() + 1)
            firstDay = coordSys.getDateInfo(date.date)

            i += 1
        }

        addPoints(coordSys.getNextNDay(rangeData.end.time, 1).formatedDate)

        // render top/left line
        // upstream: show && this._drawSplitline(self._getEdgesPoints(self._tlpoints, lineWidth, orient), lineStyleModel, group);
        if show {
            self._drawSplitline(self._getEdgesPoints(self._tlpoints, lineWidth, orient), lineStyleModel, group)
        }

        // render bottom/right line
        if show {
            self._drawSplitline(self._getEdgesPoints(self._blpoints, lineWidth, orient), lineStyleModel, group)
        }

    }

    // get points at both ends
    private func _getEdgesPoints(_ points: [[Double]], _ lineWidth: Double, _ orient: LayoutOrient) -> [[Double]] {
        // upstream: const rs = [points[0].slice(), points[points.length - 1].slice()];
        //   Swift arrays are value types, so the assignment already copies.
        var rs = [points[0], points[points.count - 1]]
        let idx = orient == .horizontal ? 0 : 1

        // both ends of the line are extend half lineWidth
        rs[0][idx] = rs[0][idx] - lineWidth / 2
        rs[1][idx] = rs[1][idx] + lineWidth / 2

        return rs
    }

    // render split line
    private func _drawSplitline(_ points: [[Double]], _ lineStyle: PathStyleProps, _ group: Group) {

        // upstream: const poyline = new graphic.Polyline({ z2: 20, shape: { points }, style: lineStyle });
        var shape = PolylineShape()
        shape.points = pointsToVector(points)
        let poyline = Polyline(["shape": shape as PathShape, "z2": 20.0])
        poyline.useStyle(lineStyle)
        // The split-line Polyline is stroke-only, but a nil `fill` in `lineStyle`
        //   can't clear the '#000' Path default via the merge (extendPathStyle skips nil) → the calendar
        //   month-boundary edges would render as solid BLACK wedges. Clear the fill directly.
        poyline.pathStyle.fill = nil

        _ = group.add(poyline)
    }

    // render month line of one week points
    private func _getLinePointsOfOneWeek(
        _ calendarModel: CalendarModel, _ date: OptionDataValueDate, _ orient: LayoutOrient
    ) -> [[Double]] {

        let coordSys = calendarModel.coordinateSystem as! Calendar
        let parsedDate = coordSys.getDateInfo(date)

        // upstream: const points = [];  — sparse array indexed at [2*day] / [2*day+1] (day: 0..6 → 14 slots).
        var points = [[Double]](repeating: [], count: 14)

        for i in 0..<7 {

            let tmpD = coordSys.getNextNDay(parsedDate.time, Double(i))
            let point = coordSys.dataToCalendarLayout([tmpD.time], false)

            let day = Int(tmpD.day)
            points[2 * day] = point.tl
            points[2 * day + 1] = orient == .horizontal ? point.bl : point.tr
        }

        // A `firstDay` beyond 6 leaves the last weekdays out. The JS array ends at the last one set.
        while let last = points.last, last.isEmpty {
            points.removeLast()
        }

        return points

    }

    // upstream: _formatterLabel<T extends { nameMap: string }>(formatter, params)
    //   `params` is the dynamic template bag ([String: Any]); `nameMap` is read back off it.
    private func _formatterLabel(_ formatter: Any?, _ params: [String: Any]) -> String? {

        if util.isString(formatter), let tpl = formatter as? String, !tpl.isEmpty {
            return format.formatTplSimple(tpl, params)
        }

        // upstream: if (isFunction(formatter)) { return formatter(params); }
        //   The formatter closure type is erased in the dynamic option bag; narrowed to the
        //   params->String shape ([String: Any]) -> String (cf. GeoModel._getFormattedLabel). If a
        //   closure of that shape was supplied it is invoked; otherwise falls through to `params.nameMap`.
        if util.isFunction(formatter) {
            if let f = formatter as? ([String: Any]) -> String {
                return f(params)
            }
        }

        // A Text turns any value into a string, and draws nothing for undefined and null.
        return format._strOrNil(params["nameMap"])

    }

    // upstream: _yearTextPositionControl(textEl, point, orient, position, margin): TextProps
    //   `textEl` is unused upstream (kept for signature parity). Returns the element-level `TextProps`
    //   (rotation / x / y) plus a `style` carrying `align`/`verticalAlign`.
    private func _yearTextPositionControl(
        _ textEl: ZRText,
        _ point: [Double],
        _ orient: LayoutOrient,
        _ position: String,   // 'left' | 'right' | 'top' | 'bottom'
        _ margin: Double
    ) -> ElementProps {

        var x = point[0]
        var y = point[1]
        var aligns: (ZRTextAlign, ZRTextVerticalAlign) = (.center, .bottom)

        if position == "bottom" {
            y += margin
            aligns = (.center, .top)
        }
        else if position == "left" {
            x -= margin
        }
        else if position == "right" {
            x += margin
            aligns = (.center, .top)
        }
        else { // top
            y -= margin
        }

        var rotate = 0.0
        if position == "left" || position == "right" {
            rotate = Double.pi / 2
        }

        var style = TextStyleProps()
        style.align = aligns.0
        style.verticalAlign = aligns.1

        return [
            "rotation": rotate,
            "x": x,
            "y": y,
            "style": style
        ]
    }

    // render year
    private func _renderYearText(
        _ calendarModel: CalendarModel,
        _ rangeData: CalendarParsedDateRangeInfo,
        _ orient: LayoutOrient,
        _ group: Group
    ) {
        let yearLabel = calendarModel.getModel("yearLabel")

        if !number.jsTruthy(yearLabel.get("show")) {
            return
        }

        let margin = number.optionNumber(yearLabel.get("margin")) ?? 0
        var pos = yearLabel.get("position") as? String

        if pos == nil || pos!.isEmpty {
            pos = orient != .horizontal ? "top" : "left"
        }

        // upstream: const points = [this._tlpoints[this._tlpoints.length - 1], this._blpoints[0]];
        let points = [self._tlpoints[self._tlpoints.count - 1], self._blpoints[0]]
        let xc = (points[0][0] + points[1][0]) / 2
        let yc = (points[0][1] + points[1][1]) / 2

        let idx = orient == .horizontal ? 0 : 1

        let posPoints: [String: [Double]] = [
            "top": [xc, points[idx][1]],
            "bottom": [xc, points[1 - idx][1]],
            "left": [points[1 - idx][0], yc],
            "right": [points[idx][0], yc]
        ]

        // upstream: let name = rangeData.start.y;
        var name = rangeData.start.y

        // upstream: if (+rangeData.end.y > +rangeData.start.y) { name = name + '-' + rangeData.end.y; }
        if (Double(rangeData.end.y) ?? 0) > (Double(rangeData.start.y) ?? 0) {
            name = name + "-" + rangeData.end.y
        }

        let formatter = yearLabel.get("formatter")

        let params: [String: Any] = [
            "start": rangeData.start.y,
            "end": rangeData.end.y,
            "nameMap": name
        ]

        let content = self._formatterLabel(formatter, params)

        // Upstream reads `posPoints[pos][0]` and throws for an unknown position.
        guard let posPoint = posPoints[pos!] else {
            log.error("calendar.yearLabel.position '\(pos!)' is invalid.")
            return
        }

        // upstream: new graphic.Text({ z2: 30, style: createTextStyle(yearLabel, {text: content}), silent: yearLabel.get('silent') })
        let yearText = ZRText([
            "z2": 30.0,
            "style": calendarCreateTextStyle(yearLabel, content),
            "silent": number.jsTruthy(yearLabel.get("silent"))
        ])
        // upstream: yearText.attr(this._yearTextPositionControl(yearText, posPoints[pos], orient, pos, margin));
        self._applyTextProps(yearText, self._yearTextPositionControl(yearText, posPoint, orient, pos!, margin))

        _ = group.add(yearText)
    }

    // upstream: _monthTextPositionControl(point, isCenter, orient, position, margin): TextStyleProps
    private func _monthTextPositionControl(
        _ point: [Double],
        _ isCenter: Bool,
        _ orient: LayoutOrient,
        _ position: String,   // 'start' | 'end'
        _ margin: Double
    ) -> TextStyleProps {
        var align: ZRTextAlign = .left
        var vAlign: ZRTextVerticalAlign = .top
        var x = point[0]
        let y = point[1]
        var yy = y

        if orient == .horizontal {
            yy = yy + margin

            if isCenter {
                align = .center
            }

            if position == "start" {
                vAlign = .bottom
            }
        }
        else {
            x = x + margin

            if isCenter {
                vAlign = .middle
            }

            if position == "start" {
                align = .right
            }
        }

        var style = TextStyleProps()
        style.x = x
        style.y = yy
        style.align = align
        style.verticalAlign = vAlign
        return style
    }

    // render month and year text
    private func _renderMonthText(
        _ calendarModel: CalendarModel,
        _ localeModelIn: Model,
        _ orient: LayoutOrient,
        _ group: Group
    ) {
        var localeModel = localeModelIn
        let monthLabel = calendarModel.getModel("monthLabel")

        if !number.jsTruthy(monthLabel.get("show")) {
            return
        }

        let nameMapRaw = monthLabel.get("nameMap")
        var margin = number.optionNumber(monthLabel.get("margin")) ?? 0
        let pos = (monthLabel.get("position") as? String) ?? "start"
        let align = monthLabel.get("align") as? String

        let termPoints = [self._tlpoints, self._blpoints]

        var nameMap: Any? = nameMapRaw
        // upstream: if (!nameMap || isString(nameMap)) { if (nameMap) { localeModel = getLocaleModel(nameMap) || localeModel; }
        //             nameMap = localeModel.get(['time', 'monthAbbr']) || []; }
        if !number.jsTruthy(nameMapRaw) || util.isString(nameMapRaw) {
            if number.jsTruthy(nameMapRaw) {
                // case-sensitive
                // upstream: localeModel = getLocaleModel(nameMap) || localeModel;
                if let langStr = nameMapRaw as? String {
                    localeModel = locale.getLocaleModel(langStr) ?? localeModel
                }
            }
            // PENDING
            // for ZH locale, original form is `一月` but current form is `1月`
            nameMap = localeModel.get(["time", "monthAbbr"])
        }

        let idx = pos == "start" ? 0 : 1
        let axis = orient == .horizontal ? 0 : 1
        margin = pos == "start" ? -margin : margin
        let isCenter = (align == "center")

        let labelSilent = number.jsTruthy(monthLabel.get("silent"))

        // upstream: for (let i = 0; i < termPoints[idx].length - 1; i++)
        var i = 0
        while i < termPoints[idx].count - 1 {

            // upstream: const tmp = termPoints[idx][i].slice();  (value-type copy)
            var tmp = termPoints[idx][i]
            let firstDay = self._firstDayOfMonth[i]

            if isCenter {
                let firstDayPoints = self._firstDayPoints[i]
                tmp[axis] = (firstDayPoints[axis] + termPoints[0][i + 1][axis]) / 2
            }

            let formatter = monthLabel.get("formatter")
            // upstream: const name = nameMap[+firstDay.m - 1];
            let name = calendarNameMapItem(nameMap, Int(Double(firstDay.m) ?? 1) - 1)
            let params: [String: Any] = [
                "yyyy": firstDay.y,
                // upstream: yy: (firstDay.y + '').slice(2)
                "yy": String(firstDay.y.dropFirst(2)),
                "MM": firstDay.m,
                "M": Double(firstDay.m) ?? 0,
                "nameMap": name as Any
            ]

            let content = self._formatterLabel(formatter, params)

            // upstream: new graphic.Text({ z2: 30, style: extend(createTextStyle(monthLabel, {text: content}),
            //             this._monthTextPositionControl(tmp, isCenter, orient, pos, margin)), silent: labelSilent })
            //   `extend(base, positionControl)` overwrites `base` with the position-control fields (x/y/
            //   align/verticalAlign) — applied field-by-field here (only those four are set on the pc).
            var style = calendarCreateTextStyle(monthLabel, content)
            let pc = self._monthTextPositionControl(tmp, isCenter, orient, pos, margin)
            style.x = pc.x
            style.y = pc.y
            style.align = pc.align
            style.verticalAlign = pc.verticalAlign

            let monthText = ZRText([
                "z2": 30.0,
                "style": style,
                "silent": labelSilent
            ])

            _ = group.add(monthText)

            i += 1
        }
    }

    // upstream: _weekTextPositionControl(point, orient, position, margin, cellSize): TextStyleProps
    private func _weekTextPositionControl(
        _ point: [Double],
        _ orient: LayoutOrient,
        _ position: String,   // 'start' | 'end'
        _ margin: Double,
        _ cellSize: [Double]
    ) -> TextStyleProps {
        var align: ZRTextAlign = .center
        var vAlign: ZRTextVerticalAlign = .middle
        var x = point[0]
        var y = point[1]
        let isStart = position == "start"

        if orient == .horizontal {
            x = x + margin + (isStart ? 1 : -1) * cellSize[0] / 2
            align = isStart ? .right : .left
        }
        else {
            y = y + margin + (isStart ? 1 : -1) * cellSize[1] / 2
            vAlign = isStart ? .bottom : .top
        }

        var style = TextStyleProps()
        style.x = x
        style.y = y
        style.align = align
        style.verticalAlign = vAlign
        return style
    }

    // render weeks
    private func _renderWeekText(
        _ calendarModel: CalendarModel,
        _ localeModelIn: Model,
        _ rangeData: CalendarParsedDateRangeInfo,
        _ orient: LayoutOrient,
        _ group: Group
    ) {
        var localeModel = localeModelIn
        let dayLabel = calendarModel.getModel("dayLabel")

        if !number.jsTruthy(dayLabel.get("show")) {
            return
        }

        let coordSys = calendarModel.coordinateSystem as! Calendar
        let pos = (dayLabel.get("position") as? String) ?? "start"
        let nameMapRaw = dayLabel.get("nameMap")
        var margin = number.optionNumber(dayLabel.get("margin")) ?? 0
        let firstDayOfWeek = coordSys.getFirstDayOfWeek()

        var nameMap: Any? = nameMapRaw
        if !number.jsTruthy(nameMapRaw) || util.isString(nameMapRaw) {
            if number.jsTruthy(nameMapRaw) {
                // case-sensitive
                // upstream: localeModel = getLocaleModel(nameMap) || localeModel;
                if let langStr = nameMapRaw as? String {
                    localeModel = locale.getLocaleModel(langStr) ?? localeModel
                }
            }
            // Use the first letter of `dayOfWeekAbbr` if `dayOfWeekShort` doesn't exist in the locale file
            let dayOfWeekShort = localeModel.get(["time", "dayOfWeekShort"]) as? [Any]
            if let dow = dayOfWeekShort {
                nameMap = dow
            }
            else {
                let abbr = (localeModel.get(["time", "dayOfWeekAbbr"]) as? [Any]) ?? []
                nameMap = util.map(abbr) { val, _ -> Any in
                    // upstream: val => val[0]  (first character of the abbreviation string)
                    let s = (val as? String) ?? ""
                    return String(s.prefix(1))
                }
            }
        }

        // upstream: let start = coordSys.getNextNDay(rangeData.end.time, (7 - rangeData.lweek)).time;
        var start = coordSys.getNextNDay(rangeData.end.time, 7 - rangeData.lweek).time

        let cellSize = [coordSys.getCellWidth(), coordSys.getCellHeight()]
        margin = number.parsePercent(margin, Swift.min(cellSize[1], cellSize[0]))

        if pos == "start" {
            start = coordSys.getNextNDay(rangeData.start.time, -(7 + rangeData.fweek)).time
            margin = -margin
        }

        let labelSilent = number.jsTruthy(dayLabel.get("silent"))

        for i in 0..<7 {

            let tmpD = coordSys.getNextNDay(start, Double(i))
            let point = coordSys.dataToCalendarLayout([tmpD.time], false).center
            // upstream: let day = i; day = Math.abs((i + firstDayOfWeek) % 7);
            let day = Int(Swift.abs((Double(i) + firstDayOfWeek).truncatingRemainder(dividingBy: 7)))

            // upstream: extend(createTextStyle(dayLabel, {text: nameMap[day]}),
            //             this._weekTextPositionControl(point, orient, pos, margin, cellSize))
            var style = calendarCreateTextStyle(dayLabel, format._strOrNil(calendarNameMapItem(nameMap, day)))
            let pc = self._weekTextPositionControl(point, orient, pos, margin, cellSize)
            style.x = pc.x
            style.y = pc.y
            style.align = pc.align
            style.verticalAlign = pc.verticalAlign

            let weekText = ZRText([
                "z2": 30.0,
                "style": style,
                "silent": labelSilent
            ])

            _ = group.add(weekText)
        }
    }

    // Apply an element-level `TextProps` bag (from `_yearTextPositionControl`) to a ZRText.
    //   NOT part of CalendarView.ts. Upstream calls `yearText.attr(props)`, but ZRText.attr
    //   routes the `"style"` key through `Displayable.attrKV`, which merges via `CommonStyleProps` and
    //   drops the text-only `align`/`verticalAlign` fields. This helper applies rotation/x/y at the
    //   element level and merges `align`/`verticalAlign` into the ZRText's `textStyle` directly, matching
    //   upstream's `.attr({rotation, x, y, style: {align, verticalAlign}})` end state.
    private func _applyTextProps(_ el: ZRText, _ props: ElementProps) {
        if let r = props["rotation"] as? Double { el.rotation = r }
        if let x = props["x"] as? Double { el.x = x }
        if let y = props["y"] as? Double { el.y = y }
        if let st = props["style"] as? TextStyleProps {
            var cur = el.textStyle ?? TextStyleProps()
            if st.align != nil { cur.align = st.align }
            if st.verticalAlign != nil { cur.verticalAlign = st.verticalAlign }
            el.useStyle(cur)
        }
    }
}

// export default CalendarView;  → `public final class CalendarView` above.


// ============================================================================
// Helpers that are NOT part of CalendarView.ts upstream.
// ============================================================================

/// upstream: `createTextStyle(textStyleModel, {text})`.
private func calendarCreateTextStyle(_ textStyleModel: Model, _ text: String?) -> TextStyleProps {
    var specified = TextStyleProps()
    specified.text = text
    return labelStyle.createTextStyle(textStyleModel, specified)
}

/// `nameMap[idx]`, where `nameMap` is whatever the option has. JS reads undefined from a number and
///   beyond the end of an array.
private func calendarNameMapItem(_ nameMap: Any?, _ idx: Int) -> Any? {
    if let arr = nameMap as? [Any] {
        return idx >= 0 && idx < arr.count ? arr[idx] : nil
    }
    return (nameMap as? [String: Any])?[String(idx)]
}

/// Convert a JS `number[][]` (each inner `[x, y]`) to `[VectorArray]` for a `PolylineShape.points`.
private func pointsToVector(_ points: [[Double]]) -> [VectorArray] {
    return points.map { VectorArray($0.count > 0 ? $0[0] : 0, $0.count > 1 ? $0[1] : 0) }
}
