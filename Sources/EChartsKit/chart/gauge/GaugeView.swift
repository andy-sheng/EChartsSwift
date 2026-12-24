// Ported from echarts/src/chart/gauge/GaugeView.ts — keep in sync with upstream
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
//   import PointerPath from './PointerPath';                          → sibling PointerPath.swift.
//   import * as graphic from '../../util/graphic';
//     → `Sector` / `Arc` / `Line` / `Circle` / `Text`(==ZRText) / `Group` are the ZRenderKit scene-graph
//       shapes. `graphic.initProps` / `graphic.updateProps` → animation/basicTransition.swift.
//   import { setStatesStylesFromModel, toggleHoverEmphasis } from '../../util/states';
//     → `states.*` (util/states.swift).
//   import {createTextStyle, setLabelValueAnimation, animateLabelValue} from '../../label/labelStyle';
//     → `labelStyle.*` (label/labelStyle.swift), see `gaugeTextStyle` below.
//   import ChartView from '../../view/Chart';                         → ChartView (view/Chart.swift).
//   import {parsePercent, round, linearMap, DEFAULT_PRECISION_FOR_ROUNDING_ERROR} from '../../util/number';
//     → `number.parsePercent` / `number.round` / `number.linearMap` / `number.DEFAULT_PRECISION_FOR_ROUNDING_ERROR`.
//   import GaugeSeriesModel, { GaugeDataItemOption } from './GaugeSeries';  → sibling GaugeSeries.swift.
//   import GlobalModel from '../../model/Global';                     → GlobalModel.
//   import ExtensionAPI from '../../core/ExtensionAPI';               → ExtensionAPI.
//   import { ColorString, ECElement } from '../../util/types';        → ColorString(==String); ECElement →
//     `states.getHighDownInner`.
//   import SeriesData from '../../data/SeriesData';                   → SeriesData.
//   import Sausage from '../../util/shape/sausage';
//     → `SausagePath` / `SausageShape` (sibling Sausage.swift, not under util/shape).
//   import {createSymbol} from '../../util/symbol';                   → `symbol.createSymbol`.
//   import ZRImage from 'zrender/src/graphic/Image';
//     → `ZRImage` (ZRenderKit Graphic/Image.swift).
//   import { extend, isFunction, isString, isNumber, each } from 'zrender/src/core/util';
//     → `util.*` (ZRenderKit). `isString`/`isFunction`/`isNumber` used via the local helpers below.
//   import {setCommonECData} from '../../util/innerStore';
//     → `innerStore.setCommonECData`.
//   import { normalizeArcAngles } from 'zrender/src/core/PathProxy';  → `normalizeArcAngles` (ZRenderKit, free func).

// type ECSymbol = ReturnType<typeof createSymbol>;  → `ECSymbol` protocol (util/symbol.swift).

// upstream: interface PosInfo { cx: number; cy: number; r: number }
//   A plain data bag (no identity) → `struct`.
private struct PosInfo {
    var cx: Double
    var cy: Double
    var r: Double
}

// upstream: function parsePosition(seriesModel, api): PosInfo
private func parsePosition(_ seriesModel: GaugeSeriesModel, _ api: ExtensionAPI) -> PosInfo {
    // const center = seriesModel.get('center');
    let center = (seriesModel.get("center") as? [Any]) ?? []
    let width = api.getWidth()
    let height = api.getHeight()
    let size = Swift.min(width, height)
    // const cx = parsePercent(center[0], api.getWidth());
    let cx = number.parsePercent(center.count > 0 ? center[0] : nil, api.getWidth())
    let cy = number.parsePercent(center.count > 1 ? center[1] : nil, api.getHeight())
    let r = number.parsePercent(seriesModel.get("radius"), size / 2)

    return PosInfo(cx: cx, cy: cy, r: r)
}

// upstream: function formatLabel(value: number, labelFormatter: string | ((value: number) => string)): string
private func formatLabel(_ value: Double?, _ labelFormatter: Any?) -> String {
    // let label = value == null ? '' : (value + '');
    var label = value == nil ? "" : number.jsNumberString(value!)
    // if (labelFormatter) { ... }
    if number.jsTruthy(labelFormatter) {
        if isString(labelFormatter) {
            // label = labelFormatter.replace('{value}', label);
            label = (labelFormatter as! String).replacingOccurrences(of: "{value}", with: label)
        }
        else if isFunction(labelFormatter) {
            // label = labelFormatter(value);
            //   upstream `(value: number) => string`. A function formatter is stored in the option bag as
            //   a Swift closure (cf. the VisualMapModel `(Double, Double) -> String` / GeoModel
            //   `([String: Any]) -> String` formatter-callback seams); invoke it with the numeric value.
            if let fn = labelFormatter as? (Double) -> String {
                label = fn(value ?? Double.nan)
            }
        }
    }

    return label
}

// upstream: class GaugeView extends ChartView
open class GaugeView: ChartView {

    // upstream: static type = 'gauge' as const;  /  type = GaugeView.type;
    public static let gaugeType = "gauge"
    open override var type: String {
        get { GaugeView.gaugeType }
        set { /* readonly upstream */ }
    }

    // upstream: private _data: SeriesData;
    private var _data: SeriesData?
    // upstream: private _progressEls: graphic.Path[];
    private var _progressEls: [Path?] = []

    // upstream: private _titleEls: graphic.Text[];
    private var _titleEls: [ZRText] = []
    // upstream: private _detailEls: graphic.Text[];
    private var _detailEls: [ZRText] = []

    // note (not in upstream): upstream empties the group and rebuilds everything on every render. Here the
    //   static parts (axisLine sectors, ticks, splitLines, labels) live in a retained sub-group that is
    //   rebuilt only when its signature changes, and pointer/progress/title/detail are retained and
    //   `updateProps`-tweened (see _renderPointer / _renderTitleAndDetail below).
    private var _staticGroup: Group?
    private var _staticSig: String?
    private var _anchorEl: Displayable?
    private var _contentGroup: Group?

    // upstream: render(seriesModel: GaugeSeriesModel, ecModel: GlobalModel, api: ExtensionAPI)
    open override func render(
        _ seriesModelBase: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        // upstream typed `seriesModel: GaugeSeriesModel`; the base override is typed `SeriesModel`.
        let seriesModel = seriesModelBase as! GaugeSeriesModel

        // Upstream calls `this.group.removeAll()` here, see `_staticGroup`.

        // const colorList = seriesModel.get(['axisLine', 'lineStyle', 'color']);
        let colorList = gaugeColorList(seriesModel.get(["axisLine", "lineStyle", "color"]))
        let posInfo = parsePosition(seriesModel, api)

        self._renderMain(
            seriesModel, ecModel, api, colorList, posInfo
        )

        self._data = seriesModel.getData()
    }

    // upstream: dispose() {}
    open override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {}

    // upstream: _renderMain(seriesModel, ecModel, api, colorList, posInfo)
    private func _renderMain(
        _ seriesModel: GaugeSeriesModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ colorList: [(Double, Any?)],
        _ posInfo: PosInfo
    ) {
        let group = self.group
        let clockwise = number.jsTruthy(seriesModel.get("clockwise"))
        // let startAngle = -seriesModel.get('startAngle') / 180 * Math.PI;  (default 225 — an Int literal!)
        var startAngle = -(number.optionNumber(seriesModel.get("startAngle")) ?? 0) / 180 * Double.pi
        // let endAngle = -seriesModel.get('endAngle') / 180 * Math.PI;      (default -45 — an Int literal!)
        var endAngle = -(number.optionNumber(seriesModel.get("endAngle")) ?? 0) / 180 * Double.pi
        let axisLineModel = seriesModel.getModel("axisLine")

        let roundCap = number.jsTruthy(axisLineModel.get("roundCap"))
        // const MainPath = roundCap ? Sausage : graphic.Sector;
        //   roundCap → `SausagePath`; else `Sector`.

        let showAxis = number.jsTruthy(axisLineModel.get("show"))
        let lineStyleModel = axisLineModel.getModel("lineStyle")
        let axisLineWidth = number.optionNumber(lineStyleModel.get("width")) ?? 0

        // const angles = [startAngle, endAngle]; normalizeArcAngles(angles, !clockwise);
        var angles = [startAngle, endAngle]
        normalizeArcAngles(&angles, !clockwise)
        startAngle = angles[0]
        endAngle = angles[1]
        let angleRangeSpan = endAngle - startAngle

        // note (faithful, non-obvious upstream behaviour): the axisLine loop below REASSIGNS the
        //   OUTER `endAngle` on every iteration (`endAngle = startAngle + angleRangeSpan * percent;`,
        //   GaugeView.ts:134), so after the loop `endAngle` holds the LAST color stop's angle — and that
        //   mutated value is what upstream hands to `_renderTicks` (TS:184) and `_renderPointer` (TS:195).
        //   With the default `axisLine.lineStyle.color` (last stop == 1) it equals the full-range end, but
        //   for e.g. `[[0.3,'#f00'],[0.7,'#0f0']]` the ticks/splitLines/labels and the pointer extent span
        //   only up to 0.7 of the arc. The loop is skipped entirely when `!showAxis` or the color list is
        //   empty, in which case upstream leaves `endAngle` at the full-range value.
        //   The mutation is hoisted here because the loop lives inside the static-reuse cache block below
        //   (NOT in upstream) while `_renderPointer` runs on every render; the result depends only on
        //   `showAxis` / `colorList`, never on the cache state, so hoisting is value-identical.
        if showAxis, let lastStop = colorList.last {
            endAngle = startAngle + angleRangeSpan * Swift.min(Swift.max(lastStop.0, 0), 1)
        }

        // const getColor = function (percent) { ... }
        let getColor: (Double) -> Any? = { percent in
            // upstream throws for an empty list. Nothing gets a colour from it here.
            guard let first = colorList.first else { return nil }
            // Less than 0
            if percent <= 0 {
                return first.1
            }
            var i = 0
            while i < colorList.count {
                if colorList[i].0 >= percent
                    && (i == 0 ? 0 : colorList[i - 1].0) < percent {
                    return colorList[i].1
                }
                i += 1
            }
            // More than 1
            return colorList[i - 1].1
        }

        // ---- Static parts (axisLine sectors + ticks/splitLines/labels): built once into a retained
        //   sub-group and REUSED across renders. Rebuilt only when the static configuration changes
        //   (first render, resize, or a non-data `setOption`). The value-only refreshes that drive the
        //   gauge demos leave this untouched, so these element identities persist. ----
        let sig = self.staticSignature(seriesModel, api)
        let staticChanged = (self._staticGroup == nil) || (sig != self._staticSig)
        if staticChanged {
            let staticGroup: Group
            if let existing = self._staticGroup {
                // Reuse the same sub-group object (keep it as the group's first child) — only its
                //   children are rebuilt.
                _ = existing.removeAll()
                staticGroup = existing
            } else {
                staticGroup = Group()
                self._staticGroup = staticGroup
                // First render: the static sub-group is the FIRST child of the view group, so its
                //   descendants keep their (z, z2, insertion) paint order ahead of the dynamic
                //   title/detail/anchor/pointer/progress added by the sub-renders below.
                _ = group.add(staticGroup)
            }

            var prevEndAngle = startAngle

            // const sectors: (Sausage | graphic.Sector)[] = [];
            var sectors: [Path] = []
            // for (let i = 0; showAxis && i < colorList.length; i++)
            var i = 0
            while showAxis && i < colorList.count {
                // Clamp
                let percent = Swift.min(Swift.max(colorList[i].0, 0), 1)
                // upstream: `endAngle = startAngle + angleRangeSpan * percent;` — the outer `endAngle` is
                //   mutated here; its post-loop value is pre-computed above (see the note), so this
                //   loop keeps a local alias with the identical per-iteration value.
                let sectorEnd = startAngle + angleRangeSpan * percent
                // new MainPath({ shape: {...}, silent: true }) — MainPath is Sausage (roundCap) or Sector.
                let sector: Path
                if roundCap {
                    var sausageShape = SausageShape()
                    sausageShape.startAngle = prevEndAngle
                    sausageShape.endAngle = sectorEnd
                    sausageShape.cx = posInfo.cx
                    sausageShape.cy = posInfo.cy
                    sausageShape.clockwise = clockwise
                    sausageShape.r0 = posInfo.r - axisLineWidth
                    sausageShape.r = posInfo.r
                    sector = SausagePath([
                        "shape": sausageShape as PathShape,
                        "silent": true
                    ])
                }
                else {
                    var sectorShape = SectorShape()
                    sectorShape.startAngle = prevEndAngle
                    sectorShape.endAngle = sectorEnd
                    sectorShape.cx = posInfo.cx
                    sectorShape.cy = posInfo.cy
                    sectorShape.clockwise = clockwise
                    sectorShape.r0 = posInfo.r - axisLineWidth
                    sectorShape.r = posInfo.r
                    sector = Sector([
                        "shape": sectorShape as PathShape,
                        "silent": true
                    ])
                }

                // sector.setStyle({ fill: colorList[i][1] });
                // sector.setStyle(lineStyleModel.getLineStyle(['color', 'width']));  (color/width excluded — arc
                //   is simulated by a sector so the stroke props are useless). The fill (set first) survives.
                var style = barStyleFromDict(lineStyleModel.getLineStyle(["color", "width"]))
                style.fill = zrPaintFromStyleValue(colorList[i].1)
                sector.useStyle(style)

                sectors.append(sector)

                prevEndAngle = sectorEnd
                i += 1
            }

            // sectors.reverse(); each(sectors, sector => group.add(sector));
            sectors.reverse()
            util.each(sectors, { sector, _ in _ = staticGroup.add(sector) })

            self._renderTicks(
                staticGroup, seriesModel, ecModel, api, getColor, posInfo,
                startAngle, endAngle, clockwise, axisLineWidth
            )

            self._staticSig = sig
        }

        self._renderTitleAndDetail(
            seriesModel, ecModel, api, getColor, posInfo
        )

        self._renderAnchor(seriesModel, posInfo, staticChanged)

        self._renderPointer(
            seriesModel, ecModel, api, getColor, posInfo,
            startAngle, endAngle, clockwise, axisLineWidth
        )
    }

    // note (reuse machinery — NOT in upstream): a cheap change-detector for the STATIC parts. The
    //   gauge demos refresh with a MERGE `setOption` that supplies only `series[].data`; the static
    //   geometry (axisLine/ticks/splitLines/labels) reads everything EXCEPT the data values, so a
    //   signature over the series option minus `data` (plus the canvas size, which feeds posInfo) is
    //   stable across those refreshes and changes exactly when the static geometry would.
    private func staticSignature(_ seriesModel: GaugeSeriesModel, _ api: ExtensionAPI) -> String {
        var out = "\(api.getWidth())x\(api.getHeight())|"
        if var opt = seriesModel.option as? [String: Any] {
            // The static geometry depends on neither the data VALUES nor the ANIMATION settings, so
            //   strip both: the gauge demos refresh by merging `series[].data` (always) and sometimes an
            //   `animation` toggle (the clock suppresses the wrap-around tween). Keeping either in the
            //   signature would force a needless static rebuild on those refreshes.
            for k in Self.staticSigIgnoredKeys { opt[k] = nil }
            out += Self.stableDescribe(opt)
        }
        return out
    }

    private static let staticSigIgnoredKeys: [String] = [
        "data",
        "animation", "animationThreshold",
        "animationDuration", "animationEasing", "animationDelay",
        "animationDurationUpdate", "animationEasingUpdate", "animationDelayUpdate",
        "animationType", "animationTypeUpdate"
    ]

    /// Deterministic string for a JSON-like option value (dictionaries emitted with sorted keys) so the
    ///   same configuration always yields the same signature. A closure, such as a formatter, cannot be
    ///   compared, so it yields a new one each time and the static parts are built again.
    private static func stableDescribe(_ v: Any?) -> String {
        switch v {
        case nil, is NSNull:
            return "null"
        case let d as [String: Any]:
            let body = d.keys.sorted().map { "\($0):\(stableDescribe(d[$0]!))" }.joined(separator: ",")
            return "{\(body)}"
        case let a as [Any]:
            return "[\(a.map { stableDescribe($0) }.joined(separator: ","))]"
        case let b as Bool:
            return b ? "true" : "false"
        case let n as NSNumber:
            return n.stringValue
        case let s as String:
            return "\"\(s)\""
        case let i as Int:
            return String(i)
        case let dd as Double:
            return String(dd)
        case let g as Gradient:
            return "\(ObjectIdentifier(g))"
        default:
            return UUID().uuidString
        }
    }

    // upstream: _renderTicks(seriesModel, ecModel, api, getColor, posInfo, startAngle, endAngle, clockwise, axisLineWidth)
    //   note (reuse): takes the target `group` explicitly — the ticks/splitLines/labels are built
    //   into the retained static sub-group, not directly into `self.group` (see _renderMain).
    private func _renderTicks(
        _ group: Group,
        _ seriesModel: GaugeSeriesModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ getColor: (Double) -> Any?,
        _ posInfo: PosInfo,
        _ startAngle: Double,
        _ endAngle: Double,
        _ clockwise: Bool,
        _ axisLineWidth: Double
    ) {
        let cx = posInfo.cx
        let cy = posInfo.cy
        let r = posInfo.r

        // const minVal = +seriesModel.get('min');  (default 0 — an Int literal!)
        let minVal = number.optionNumber(seriesModel.get("min")) ?? 0
        // const maxVal = +seriesModel.get('max');  (default 100 — an Int literal!)
        let maxVal = number.optionNumber(seriesModel.get("max")) ?? 0

        let splitLineModel = seriesModel.getModel("splitLine")
        let tickModel = seriesModel.getModel("axisTick")
        let labelModel = seriesModel.getModel("axisLabel")

        // const splitNumber = seriesModel.get('splitNumber');
        // the limits keep a wrong number, which upstream would never finish, from hanging the app.
        let splitNumber = Swift.min(number.optionNumber(seriesModel.get("splitNumber")) ?? 0, 1e4)
        let subSplitNumber = Swift.min(number.optionNumber(tickModel.get("splitNumber")) ?? 0, 1e3)

        let splitLineLen = number.parsePercent(splitLineModel.get("length"), r)
        let tickLen = number.parsePercent(tickModel.get("length"), r)

        var angle = startAngle
        let step = (endAngle - startAngle) / splitNumber
        let subStep = step / subSplitNumber

        let splitLineStyleDict = splitLineModel.getModel("lineStyle").getLineStyle()
        let tickLineStyleDict = tickModel.getModel("lineStyle").getLineStyle()

        // const splitLineDistance = splitLineModel.get('distance');
        let splitLineDistance = number.optionNumber(splitLineModel.get("distance")) ?? 0

        var unitX: Double
        var unitY: Double

        // `style` of a constructor extends the default style of a line, which has no fill.
        func createLine(_ shape: LineShape, _ styleDict: [String: Any], _ percent: Double) -> Line {
            let line = Line([
                "shape": shape as PathShape,
                "silent": true
            ])
            var style = barStyleFromDict(styleDict)
            // if (style.stroke === 'auto') { line.setStyle({ stroke: getColor(percent) }); }
            if (styleDict["stroke"] as? String) == "auto" {
                style.stroke = zrPaintFromStyleValue(getColor(percent))
            }
            line.useStyle(style)
            line.pathStyle.fill = nil
            return line
        }

        // for (let i = 0; i <= splitNumber; i++)
        var i = 0
        while Double(i) <= splitNumber {
            unitX = cos(angle)
            unitY = sin(angle)
            // Split line
            if number.jsTruthy(splitLineModel.get("show")) {
                // const distance = splitLineDistance ? splitLineDistance + axisLineWidth : axisLineWidth;
                let distance = jsTruthyNum(splitLineDistance) ? splitLineDistance + axisLineWidth : axisLineWidth
                var lineShape = LineShape()
                lineShape.x1 = unitX * (r - distance) + cx
                lineShape.y1 = unitY * (r - distance) + cy
                lineShape.x2 = unitX * (r - splitLineLen - distance) + cx
                lineShape.y2 = unitY * (r - splitLineLen - distance) + cy
                let splitLine = createLine(lineShape, splitLineStyleDict, Double(i) / splitNumber)

                _ = group.add(splitLine)
            }

            // Label
            if number.jsTruthy(labelModel.get("show")) {
                // const distance = labelModel.get('distance') + splitLineDistance;
                let distance = (number.optionNumber(labelModel.get("distance")) ?? 0) + splitLineDistance

                let label = formatLabel(
                    // multiply firstly to avoid rounding error.
                    number.round(Double(i) * (maxVal - minVal) / splitNumber + minVal, number.DEFAULT_PRECISION_FOR_ROUNDING_ERROR),
                    labelModel.get("formatter")
                )
                let autoColor = getColor(Double(i) / splitNumber)
                let textStyleX = unitX * (r - splitLineLen - distance) + cx
                let textStyleY = unitY * (r - splitLineLen - distance) + cy

                let rotateType = labelModel.get("rotate")
                var rotate = 0.0
                if (rotateType as? String) == "radial" {
                    rotate = -angle + 2 * Double.pi
                    if rotate > Double.pi / 2 {
                        rotate += Double.pi
                    }
                }
                else if (rotateType as? String) == "tangential" {
                    rotate = -angle - Double.pi / 2
                }
                else if isNumber(rotateType) {
                    rotate = (number.optionNumber(rotateType) ?? 0) * Double.pi / 180
                }

                if rotate == 0 {
                    var ts = gaugeTextStyle(labelModel, text: label, inheritColor: autoColor,
                        align: unitX < -0.4 ? .left : (unitX > 0.4 ? .right : .center),
                        verticalAlign: unitY < -0.8 ? .top : (unitY > 0.8 ? .bottom : .middle))
                    ts.x = textStyleX
                    ts.y = textStyleY
                    let textEl = ZRText(["silent": true])
                    textEl.useStyle(ts)
                    _ = group.add(textEl)
                }
                else {
                    var ts = gaugeTextStyle(labelModel, text: label, inheritColor: autoColor,
                        align: .center, verticalAlign: .middle)
                    ts.x = textStyleX
                    ts.y = textStyleY
                    let textEl = ZRText(["silent": true])
                    textEl.useStyle(ts)
                    textEl.originX = textStyleX
                    textEl.originY = textStyleY
                    textEl.rotation = rotate
                    _ = group.add(textEl)
                }
            }

            // Axis tick
            if number.jsTruthy(tickModel.get("show")) && Double(i) != splitNumber {
                // let distance = tickModel.get('distance'); distance = distance ? distance + axisLineWidth : axisLineWidth;
                let tickDistanceRaw = number.optionNumber(tickModel.get("distance")) ?? 0
                let distance = jsTruthyNum(tickDistanceRaw) ? tickDistanceRaw + axisLineWidth : axisLineWidth

                // for (let j = 0; j <= subSplitNumber; j++)
                var j = 0
                while Double(j) <= subSplitNumber {
                    unitX = cos(angle)
                    unitY = sin(angle)
                    var lineShape = LineShape()
                    lineShape.x1 = unitX * (r - distance) + cx
                    lineShape.y1 = unitY * (r - distance) + cy
                    lineShape.x2 = unitX * (r - tickLen - distance) + cx
                    lineShape.y2 = unitY * (r - tickLen - distance) + cy
                    let tickLine = createLine(
                        lineShape, tickLineStyleDict, (Double(i) + Double(j) / subSplitNumber) / splitNumber)

                    _ = group.add(tickLine)
                    angle += subStep
                    j += 1
                }
                angle -= subStep
            }
            else {
                angle += step
            }
            i += 1
        }
    }

    // upstream: _renderPointer(seriesModel, ecModel, api, getColor, posInfo, startAngle, endAngle, clockwise, axisLineWidth)
    private func _renderPointer(
        _ seriesModel: GaugeSeriesModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ getColor: (Double) -> Any?,
        _ posInfo: PosInfo,
        _ startAngle: Double,
        _ endAngle: Double,
        _ clockwise: Bool,
        _ axisLineWidth: Double
    ) {
        let group = self.group
        // const oldData = this._data; const oldProgressData = this._progressEls;
        let oldData = self._data
        let oldProgressData = self._progressEls

        let showPointer = number.jsTruthy(seriesModel.get(["pointer", "show"]))
        let progressModel = seriesModel.getModel("progress")
        let showProgress = number.jsTruthy(progressModel.get("show"))

        let data = seriesModel.getData()
        let valueDim = data.mapDimension("value")
        let minVal = number.optionNumber(seriesModel.get("min")) ?? 0
        let maxVal = number.optionNumber(seriesModel.get("max")) ?? 0
        let valueExtent = [minVal, maxVal]
        let angleExtent = [startAngle, endAngle]

        var progressList = [Path?](repeating: nil, count: data.count())

        // function createPointer(idx, angle)
        //   A symbol may be an image, which is no Path.
        func createPointer(_ idx: Int, _ angle: Double) -> Displayable {
            let itemModel = data.getItemModel(idx)
            let pointerModel = itemModel.getModel("pointer")
            let pointerWidth = number.parsePercent(pointerModel.get("width"), posInfo.r)
            let pointerLength = number.parsePercent(pointerModel.get("length"), posInfo.r)
            let pointerStr = seriesModel.get(["pointer", "icon"])
            let pointerOffset = (pointerModel.get("offsetCenter") as? [Any]) ?? []
            let pointerOffsetX = number.parsePercent(pointerOffset.count > 0 ? pointerOffset[0] : nil, posInfo.r)
            let pointerOffsetY = number.parsePercent(pointerOffset.count > 1 ? pointerOffset[1] : nil, posInfo.r)
            let pointerKeepAspect = number.jsTruthy(pointerModel.get("keepAspect"))

            let pointer: Displayable
            // not exist icon type will be set 'rect'
            if number.jsTruthy(pointerStr) {
                pointer = symbol.createSymbol(
                    pointerStr as? String ?? "rect",
                    pointerOffsetX - pointerWidth / 2,
                    pointerOffsetY - pointerLength,
                    pointerWidth,
                    pointerLength,
                    nil,
                    pointerKeepAspect
                ) as! Displayable
            }
            else {
                var shape = PointerShape()
                shape.angle = -Double.pi / 2
                shape.width = pointerWidth
                shape.r = pointerLength
                shape.x = pointerOffsetX
                shape.y = pointerOffsetY
                pointer = PointerPath(["shape": shape as PathShape])
            }
            pointer.rotation = -(angle + Double.pi / 2)
            pointer.x = posInfo.cx
            pointer.y = posInfo.cy
            return pointer
        }

        // function createProgress(idx, endAngle)
        func createProgress(_ idx: Int, _ endAngle: Double) -> Path {
            let roundCap = number.jsTruthy(progressModel.get("roundCap"))
            // const ProgressPath = roundCap ? Sausage : graphic.Sector;
            //   roundCap → the round-capped `SausagePath`; else `Sector`.

            let isOverlap = number.jsTruthy(progressModel.get("overlap"))
            let progressWidth = isOverlap ? (number.optionNumber(progressModel.get("width")) ?? 0) : axisLineWidth / Double(data.count())
            let r0 = isOverlap ? posInfo.r - progressWidth : posInfo.r - Double(idx + 1) * progressWidth
            let r = isOverlap ? posInfo.r : posInfo.r - Double(idx) * progressWidth
            let progress: Path
            if roundCap {
                var shape = SausageShape()
                shape.startAngle = startAngle
                shape.endAngle = endAngle
                shape.cx = posInfo.cx
                shape.cy = posInfo.cy
                shape.clockwise = clockwise
                shape.r0 = r0
                shape.r = r
                progress = SausagePath(["shape": shape as PathShape])
            }
            else {
                var shape = SectorShape()
                shape.startAngle = startAngle
                shape.endAngle = endAngle
                shape.cx = posInfo.cx
                shape.cy = posInfo.cy
                shape.clockwise = clockwise
                shape.r0 = r0
                shape.r = r
                progress = Sector(["shape": shape as PathShape])
            }
            if isOverlap {
                progress.z2 = number.linearMap(number.numberCoerce(data.get(valueDim!, idx)), [minVal, maxVal], [100, 0], true)
            }
            return progress
        }

        // Upstream empties the group before each render. Here the parts that are not shown any more go away.
        if !showPointer {
            oldData?.eachItemGraphicEl { el, _ in _ = group.remove(el) }
        }
        if !showProgress {
            for case let progress? in oldProgressData { _ = group.remove(progress) }
            self._progressEls = []
        }

        // upstream: data.diff(oldData).add(...).update(...).execute();
        //   ADD (first appearance): create the pointer collapsed at startAngle + `initProps` its rotation
        //     to the value angle (the enter sweep); create the progress arc at endAngle == startAngle +
        //     `initProps` its shape.endAngle to the value angle.
        //   UPDATE (refresh): REUSE the retained pointer/progress element (PORT DEVIATION — upstream
        //     recreates a fresh element pre-seeded at the previous rotation/endAngle, but here the group
        //     is not wiped, so reusing the SAME object both avoids a duplicate AND preserves its
        //     identity). `updateProps` then TWEENS from its CURRENT (mid-animation) rotation/endAngle to
            //     the new value angle. The rest of the geometry
        //     comes from a fresh element, which replaces the old one if it is of another kind.
        if showProgress || showPointer {
            data.diff(oldData)
                .add { idx in
                    let val = number.numberCoerce(data.get(valueDim!, idx))
                    if showPointer {
                        let finalAngle = val.isNaN ? angleExtent[0] : number.linearMap(val, valueExtent, angleExtent, true)
                        let pointer = createPointer(idx, startAngle)
                        initProps(pointer, ["rotation": -(finalAngle + Double.pi / 2)], seriesModel)
                        _ = group.add(pointer)
                        data.setItemGraphicEl(idx, pointer)
                    }
                    if showProgress {
                        let isClip = number.jsTruthy(progressModel.get("clip"))
                        let valueEndAngle = number.linearMap(val, valueExtent, angleExtent, isClip)
                        let progress = createProgress(idx, startAngle)
                        initProps(progress, ["shape": ["endAngle": valueEndAngle]], seriesModel)
                        _ = group.add(progress)
                        innerStore.setCommonECData(seriesModel.seriesIndex, data.dataType ?? .main, Double(idx), progress)
                        progressList[idx] = progress
                    }
                }
                .update { newIdx, oldIdx in
                    let val = number.numberCoerce(data.get(valueDim!, newIdx))
                    if showPointer {
                        let previousPointer = oldData?.getItemGraphicEl(oldIdx) as? Displayable
                        let previousRotate = previousPointer?.rotation ?? startAngle
                        var pointer = createPointer(newIdx, previousRotate)
                        if let fresh = pointer as? PointerPath, let previous = previousPointer as? PointerPath {
                            states.resetKeptElement(previous)
                            _ = previous.setShape(fresh.shape)
                            previous.x = fresh.x
                            previous.y = fresh.y
                            pointer = previous
                        }
                        else {
                            pointer.rotation = previousRotate
                            previousPointer.map { _ = group.remove($0) }
                            _ = group.add(pointer)
                        }
                        let finalAngle = val.isNaN ? angleExtent[0] : number.linearMap(val, valueExtent, angleExtent, true)
                        updateProps(pointer, ["rotation": -(finalAngle + Double.pi / 2)], seriesModel)
                        data.setItemGraphicEl(newIdx, pointer)
                    }
                    if showProgress {
                        let previousProgress = (oldIdx < oldProgressData.count) ? oldProgressData[oldIdx] : nil
                        let previousEndAngle = previousProgress.map { gaugeEndAngle($0) } ?? startAngle
                        var progress = createProgress(newIdx, previousEndAngle)
                        if let previous = previousProgress, Swift.type(of: previous) == Swift.type(of: progress) {
                            states.resetKeptElement(previous)
                            _ = previous.setShape(progress.shape)
                            previous.z2 = progress.z2
                            progress = previous
                        }
                        else {
                            previousProgress.map { _ = group.remove($0) }
                            _ = group.add(progress)
                        }
                        let isClip = number.jsTruthy(progressModel.get("clip"))
                        let valueEndAngle = number.linearMap(val, valueExtent, angleExtent, isClip)
                        updateProps(progress, ["shape": ["endAngle": valueEndAngle]], seriesModel)
                        innerStore.setCommonECData(seriesModel.seriesIndex, data.dataType ?? .main, Double(newIdx), progress)
                        progressList[newIdx] = progress
                    }
                }
                .remove { oldIdx in
                    // Data shrank: drop the now-orphaned pointer/progress (upstream relies on removeAll;
                    //   here we must remove them explicitly since the group is not wiped).
                    if showPointer, let p = oldData?.getItemGraphicEl(oldIdx) { _ = group.remove(p) }
                    if showProgress, oldIdx < oldProgressData.count, let p = oldProgressData[oldIdx] { _ = group.remove(p) }
                }
                .execute()

            // upstream: data.each(function (idx) { ... styling + emphasis/states ... })
            for idx in 0..<data.count() {
                let itemModel = data.getItemModel(idx)
                // upstream (GaugeView.ts:529-532): the per-item emphasis params feeding the
                //   pointer/progress hover wiring below.
                let emphasisModel = itemModel.getModel(["emphasis"])
                let focus: InnerFocus? = emphasisModel.get("focus")
                let blurScope = (emphasisModel.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
                let emphasisDisabled = number.jsTruthy(emphasisModel.get("disabled"))
                let autoColor = getColor(number.linearMap(number.numberCoerce(data.get(valueDim!, idx)), valueExtent, [0, 1], true))
                if showPointer {
                    let pointer = data.getItemGraphicEl(idx) as? Displayable
                    let symbolStyle = data.getItemVisual(idx, "style")
                    let pointerItemStyle = itemModel.getModel(["pointer", "itemStyle"]).getItemStyle()
                    if let pointer = pointer as? ZRImage {
                        let style = styleToDict(symbolStyle).merging(pointerItemStyle) { $1 }
                        pointer.useStyle(symbolImageStyleFromDict(pointer.imageStyle, style))
                    }
                    else if let pointer = pointer as? Path {
                        pointer.useStyle(barStyleFromDict(symbolStyle))
                        if pointer.type != "pointer", let visualColor = zrPaintFromStyleValue(styleToDict(symbolStyle)["fill"]) {
                            (pointer as? ECSymbol)?.setColor(visualColor, nil)
                        }
                        _ = pointer.setStyle(barStyleFromDict(pointerItemStyle))
                        if case .string("auto")? = pointer.pathStyle.fill {
                            pointer.pathStyle.fill = zrPaintFromStyleValue(autoColor)
                        }
                    }
                    // upstream (GaugeView.ts:558-560): the pointer's hover wiring. `z2EmphasisLift = 0`
                    //   suppresses the default z2 bump (the visible effect is the emphasis itemStyle /
                    //   default fill lift).
                    if let pointer = pointer {
                        states.getHighDownInner(pointer).z2EmphasisLift = 0
                        states.setStatesStylesFromModel(pointer, itemModel)
                        states.toggleHoverEmphasis(pointer, focus, blurScope, emphasisDisabled)
                    }
                }

                if showProgress {
                    let progress = progressList[idx]
                    var styleDict = styleToDict(data.getItemVisual(idx, "style"))
                    let progressItemStyle = itemModel.getModel(["progress", "itemStyle"]).getItemStyle()
                    for (k, v) in progressItemStyle { styleDict[k] = v }
                    if (styleDict["fill"] as? String) == "auto" {
                        styleDict["fill"] = autoColor
                    }
                    progress?.useStyle(barStyleFromDict(styleDict))
                    // upstream (GaugeView.ts:570-572): the progress arc's hover wiring.
                    if let progress = progress {
                        states.getHighDownInner(progress).z2EmphasisLift = 0
                        states.setStatesStylesFromModel(progress, itemModel)
                        states.toggleHoverEmphasis(progress, focus, blurScope, emphasisDisabled)
                    }
                }
            }

            self._progressEls = progressList
        }
    }

    // upstream: _renderAnchor(seriesModel, posInfo)
    //   note (reuse): the anchor is static (its geometry depends only on the configuration, not on
    //   the data value), so it is retained and rebuilt only when the static signature changed this
    //   render. `staticChanged` is threaded in from _renderMain.
    private func _renderAnchor(
        _ seriesModel: GaugeSeriesModel,
        _ posInfo: PosInfo,
        _ staticChanged: Bool
    ) {
        // Nothing to do on a value-only refresh — the retained anchor is reused untouched.
        if !staticChanged {
            return
        }
        // Drop any previous anchor before (re)building.
        if let old = self._anchorEl {
            _ = self.group.remove(old)
            self._anchorEl = nil
        }
        let anchorModel = seriesModel.getModel("anchor")
        let showAnchor = number.jsTruthy(anchorModel.get("show"))
        if showAnchor {
            let anchorSize = number.optionNumber(anchorModel.get("size")) ?? 0
            let anchorType = (anchorModel.get("icon") as? String) ?? ""
            let offsetCenter = (anchorModel.get("offsetCenter") as? [Any]) ?? []
            let anchorKeepAspect = number.jsTruthy(anchorModel.get("keepAspect"))
            let anchor = symbol.createSymbol(
                anchorType,
                posInfo.cx - anchorSize / 2 + number.parsePercent(offsetCenter.count > 0 ? offsetCenter[0] : nil, posInfo.r),
                posInfo.cy - anchorSize / 2 + number.parsePercent(offsetCenter.count > 1 ? offsetCenter[1] : nil, posInfo.r),
                anchorSize,
                anchorSize,
                nil,
                anchorKeepAspect
            ) as! Displayable
            anchor.z2 = number.jsTruthy(anchorModel.get("showAbove")) ? 1 : 0
            let anchorStyle = anchorModel.getModel("itemStyle").getItemStyle()
            if let anchor = anchor as? ZRImage {
                // an image has a style of its own here. Upstream replaces the whole style, which
                //   removes the picture.
                anchor.useStyle(symbolImageStyleFromDict(anchor.imageStyle, anchorStyle))
            }
            else {
                (anchor as? Path)?.useStyle(barStyleFromDict(anchorStyle))
            }
            // Below the retained pointers and progress arcs, as where all elements are new.
            let above = self.group.children().first { $0 !== self._staticGroup && $0 !== self._contentGroup }
            _ = above == nil ? self.group.add(anchor) : self.group.addBefore(anchor, above)
            self._anchorEl = anchor
        }
    }

    // upstream: _renderTitleAndDetail(seriesModel, ecModel, api, getColor, posInfo)
    private func _renderTitleAndDetail(
        _ seriesModel: GaugeSeriesModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ getColor: (Double) -> Any?,
        _ posInfo: PosInfo
    ) {
        let data = seriesModel.getData()
        let valueDim = data.mapDimension("value")
        let minVal = number.optionNumber(seriesModel.get("min")) ?? 0
        let maxVal = number.optionNumber(seriesModel.get("max")) ?? 0

        // note (reuse): upstream builds a fresh contentGroup each render (added to the just-wiped
        //   view group). Here the view group is NOT wiped, so the contentGroup is retained (identity
        //   persists) and only its per-datum item-groups are rebuilt.
        let contentGroup: Group
        if let cg = self._contentGroup {
            _ = cg.removeAll()
            contentGroup = cg
        } else {
            contentGroup = Group()
            self._contentGroup = contentGroup
            _ = self.group.add(contentGroup)
        }

        let oldData = self._data
        let oldTitleEls = self._titleEls
        let oldDetailEls = self._detailEls
        var newTitleEls = [ZRText?](repeating: nil, count: data.count())
        var newDetailEls = [ZRText?](repeating: nil, count: data.count())
        // const hasAnimation = seriesModel.isAnimationEnabled();
        //   Gates animateLabelValue (the detail number roll-up) in the per-datum loop below.
        let hasAnimation = seriesModel.isAnimationEnabled()

        let showPointerAbove = number.jsTruthy(seriesModel.get(["pointer", "showAbove"]))

        // upstream: data.diff(this._data).add(reuse-new).update(reuse-old).execute() — decides only the
        //   ELEMENT IDENTITY per datum (create fresh vs. reuse the previous title/detail Text); the
        //   styling below runs for every datum regardless.
        data.diff(oldData)
            .add { idx in
                newTitleEls[idx] = ZRText(["silent": true])
                newDetailEls[idx] = ZRText(["silent": true])
            }
            .update { newIdx, oldIdx in
                newTitleEls[newIdx] = (oldIdx < oldTitleEls.count) ? oldTitleEls[oldIdx] : ZRText(["silent": true])
                newDetailEls[newIdx] = (oldIdx < oldDetailEls.count) ? oldDetailEls[oldIdx] : ZRText(["silent": true])
            }
            .execute()
        // Any index not touched by the diff (defensive) gets a fresh element.
        for idx in 0..<data.count() {
            if newTitleEls[idx] == nil { newTitleEls[idx] = ZRText(["silent": true]) }
            if newDetailEls[idx] == nil { newDetailEls[idx] = ZRText(["silent": true]) }
        }

        // data.each(function (idx) { ... })
        for idx in 0..<data.count() {
            let itemModel = data.getItemModel(idx)
            let value = number.numberCoerce(data.get(valueDim!, idx))
            let itemGroup = Group()
            let autoColor = getColor(number.linearMap(value, [minVal, maxVal], [0, 1], true))

            let itemTitleModel = itemModel.getModel("title")
            if number.jsTruthy(itemTitleModel.get("show")) {
                let titleOffsetCenter = (itemTitleModel.get("offsetCenter") as? [Any]) ?? []
                let titleX = posInfo.cx + number.parsePercent(titleOffsetCenter.count > 0 ? titleOffsetCenter[0] : nil, posInfo.r)
                let titleY = posInfo.cy + number.parsePercent(titleOffsetCenter.count > 1 ? titleOffsetCenter[1] : nil, posInfo.r)
                let labelEl = newTitleEls[idx]!
                labelEl.z2 = showPointerAbove ? 0 : 2
                var ts = gaugeTextStyle(itemTitleModel,
                    text: data.getName(idx),
                    inheritColor: autoColor,
                    align: .center, verticalAlign: .middle)
                ts.x = titleX
                ts.y = titleY
                labelEl.useStyle(ts)

                _ = itemGroup.add(labelEl)
            }

            let itemDetailModel = itemModel.getModel("detail")
            if number.jsTruthy(itemDetailModel.get("show")) {
                let detailOffsetCenter = (itemDetailModel.get("offsetCenter") as? [Any]) ?? []
                let detailX = posInfo.cx + number.parsePercent(detailOffsetCenter.count > 0 ? detailOffsetCenter[0] : nil, posInfo.r)
                let detailY = posInfo.cy + number.parsePercent(detailOffsetCenter.count > 1 ? detailOffsetCenter[1] : nil, posInfo.r)
                let width = number.parsePercent(itemDetailModel.get("width"), posInfo.r)
                let height = number.parsePercent(itemDetailModel.get("height"), posInfo.r)
                // const detailColor = seriesModel.get(['progress','show']) ? data.getItemVisual(idx,'style').fill : autoColor;
                let detailColor: Any? = number.jsTruthy(seriesModel.get(["progress", "show"]))
                    ? styleToDict(data.getItemVisual(idx, "style"))["fill"]
                    : autoColor
                let labelEl = newDetailEls[idx]!
                let formatter = itemDetailModel.get("formatter")
                labelEl.z2 = showPointerAbove ? 0 : 2
                var ts = gaugeTextStyle(itemDetailModel,
                    text: formatLabel(value, formatter),
                    inheritColor: detailColor,
                    align: .center, verticalAlign: .middle)
                ts.x = detailX
                ts.y = detailY
                // width: isNaN(width) ? null : width, height: isNaN(height) ? null : height
                ts.width = width.isNaN ? nil : width
                ts.height = height.isNaN ? nil : height
                labelEl.useStyle(ts)

                labelStyle.setLabelValueAnimation(
                    labelEl,
                    [.normal: itemDetailModel],
                    value,
                    { v in formatLabel(number.numberCoerce(v), formatter) }
                )
                if hasAnimation == true {
                    // upstream passes a bespoke labelFetcher whose getFormattedLabel returns
                    //   `formatLabel(interpolatedValue ?? value, formatter)`; that is exactly the
                    //   default-text getter snapshotted above, so passing `nil` here routes `during`
                    //   through that same getter (getLabelText falls back to opt.defaultText).
                    labelStyle.animateLabelValue(labelEl, Double(idx), data, seriesModel, nil)
                }

                _ = itemGroup.add(labelEl)
            }

            _ = contentGroup.add(itemGroup)
        }
        // contentGroup is retained (added to the view group once, on first render).

        self._titleEls = newTitleEls.map { $0! }
        self._detailEls = newDetailEls.map { $0! }
    }

}

// export default GaugeView;  -> `open class GaugeView` above.


// ============================================================================
// Local helpers that are not part of GaugeView.ts.
// ============================================================================

/// JS truthiness for an already-coerced number (`splitLineDistance ? ...`): non-zero and non-NaN.
private func jsTruthyNum(_ v: Double) -> Bool {
    return v != 0 && !v.isNaN
}

// upstream `isString` / `isFunction` / `isNumber` (zrender/src/core/util) as used by formatLabel/_renderTicks.
private func isString(_ v: Any?) -> Bool { return v is String }
private func isFunction(_ v: Any?) -> Bool { return util.isFunction(v) }
private func isNumber(_ v: Any?) -> Bool {
    if v is Double || v is Int { return true }
    if let n = v as? NSNumber, !(n === kCFBooleanTrue || n === kCFBooleanFalse) { _ = n; return true }
    return false
}

/// Parse the `axisLine.lineStyle.color` list (`[[percent, color], ...]`). The colour can be a gradient too.
private func gaugeColorList(_ v: Any?) -> [(Double, Any?)] {
    guard let arr = v as? [Any] else { return [] }
    return arr.compactMap { item in
        guard let pair = item as? [Any], pair.count >= 2 else { return nil }
        return (number.optionNumber(pair[0]) ?? 0, pair[1])
    }
}

private func gaugeEndAngle(_ progress: Path) -> Double {
    return (progress.shape as? SectorShape)?.endAngle ?? (progress.shape as? SausageShape)?.endAngle ?? 0
}

/// Coerce an item-visual 'style' value (`Any?`) to a mutable `[String: Any]` bag so the pointer/progress
///   itemStyle overrides can be merged onto it before bridging via `barStyleFromDict`.
private func styleToDict(_ style: Any?) -> [String: Any] {
    return (style as? [String: Any]) ?? [:]
}

/// Adapter over `labelStyle.createTextStyle(textStyleModel, specifiedTextStyle, {inheritColor})`. The caller
///   sets x/y (and width/height for the detail) on the returned struct.
private func gaugeTextStyle(
    _ textStyleModel: Model,
    text: String?,
    inheritColor: Any?,
    align: TextAlign?,
    verticalAlign: TextVerticalAlign?
) -> TextStyleProps {
    var specified = TextStyleProps()
    specified.text = text
    specified.align = align
    specified.verticalAlign = verticalAlign
    return labelStyle.createTextStyle(
        textStyleModel, specified, TextCommonParams(inheritColor: inheritColor)
    )
}
