// Ported from echarts/src/component/axis/CartesianAxisView.ts — keep in sync with upstream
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

// upstream imports:
//   import * as zrUtil from 'zrender/src/core/util';                 -> `util.*` (ZRenderKit).
//   import * as graphic from '../../util/graphic';                   -> `Group` / `Line` (ZRenderKit),
//     `subPixelOptimizeLine` (below), `groupTransition` (util/graphic.swift).
//   import AxisView from './AxisView';                               -> `AxisView` (component/axis/AxisView.swift).
//   import {rectCoordAxisBuildSplitArea, rectCoordAxisHandleRemove} from './axisSplitHelper';
//     -> `axisSplitHelper` has no file of its own; both functions are at the end of this file.
//   import GlobalModel from '../../model/Global';                    -> `GlobalModel`.
//   import ExtensionAPI from '../../core/ExtensionAPI';              -> `ExtensionAPI`.
//   import CartesianAxisModel from '../../coord/cartesian/AxisModel'; -> `CartesianAxisModel`.
//   import GridModel from '../../coord/cartesian/GridModel';          -> `GridModel`.
//   import { Payload } from '../../util/types';                       -> `Payload` (util/types.swift).
//   import { getAxisBreakHelper } from './axisBreakHelper';           -> not used, see the `breakArea` builder.
//   import { shouldAxisShow } from '../../coord/axisHelper';          -> `axisHelper.shouldAxisShow`.

// upstream: const selfBuilderAttrs = ['splitArea', 'splitLine', 'minorSplitLine', 'breakArea'] as const;
private let selfBuilderAttrs: [String] = [
    "splitArea", "splitLine", "minorSplitLine", "breakArea"
]

// upstream: class CartesianAxisView extends AxisView { ... }
// CONVENTIONS §2: reference type + subclassed (CartesianXAxisView / CartesianYAxisView) → `open class`.
open class CartesianAxisView: AxisView {

    // upstream: static type = 'cartesianAxis';
    public static let cartesianAxisType = "cartesianAxis"
    // upstream: type = CartesianAxisView.type;
    open override var type: String {
        get { CartesianAxisView.cartesianAxisType }
        set { /* readonly upstream */ }
    }

    // upstream: axisPointerClass = 'CartesianAxisPointer';
    open override var axisPointerClass: String? {
        get { "CartesianAxisPointer" }
        set { /* readonly upstream */ }
    }

    // upstream: private _axisGroup: graphic.Group;
    private var _axisGroup: Group!

    // upstream: axisSplitHelper `const inner = makeInner<{ splitAreaColors: HashMap<number> }, AxisView>()`
    //   — the makeInner inner store keyed on the axis view. Ported as a stored property (same observable
    //   effect): the splitArea builder reads it for color/anid continuity across re-renders and writes it
    //   back; `remove()` clears it (`rectCoordAxisHandleRemove`).
    fileprivate var _splitAreaColors: [Double: Int]?

    /**
     * @override
     */
    // upstream: render(axisModel: CartesianAxisModel, ecModel, api, payload)
    //   The base `AxisView.render` signature is typed `ComponentModel` (matching ComponentView); the
    //   concrete `CartesianAxisModel` is recovered by downcast (same pattern as BarView.render).
    open override func render(
        _ axisModel: ComponentModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        let axisModel = axisModel as! CartesianAxisModel

        self.group.removeAll()

        let oldAxisGroup = self._axisGroup
        self._axisGroup = Group()

        _ = self.group.add(self._axisGroup)

        if !axisHelper.shouldAxisShow(axisModel) {
            return
        }

        // upstream: this._axisGroup.add(axisModel.axis.axisBuilder.group);
        //   `axisModel.axis` is typed `Any` (see AxisBaseModel.axis) → downcast to `Axis2D`.
        //   `AxisBuilder.group: Group` is the built axisLine / ticks / labels group read here.
        _ = self._axisGroup.add((axisModel.axis as! Axis2D).axisBuilder.group)

        // upstream: zrUtil.each(selfBuilderAttrs, function (name) { ... }, this);
        for name in selfBuilderAttrs {
            // upstream: if (axisModel.get([name, 'show']))
            if number.jsTruthy(axisModel.get([name, "show"])) {
                axisElementBuilders[name]!(
                    self, self._axisGroup, axisModel,
                    axisModel.getCoordSysModel() as! GridModel, api
                )
            }
        }

        // THIS is a special case for bar racing chart.
        // Update the axis label from the natural initial layout to
        // sorted layout should has no animation.
        // upstream: payload && payload.type === 'changeAxisOrder' && payload.isInitSort
        let isInitialSortFromBarRacing =
            payload.type == "changeAxisOrder" && ((payload.other["isInitSort"] as? Bool) ?? false)

        if !isInitialSortFromBarRacing {
            // upstream: graphic.groupTransition(oldAxisGroup, this._axisGroup, axisModel);
            //   `oldAxisGroup` is nil on the first render — the nil-guard lives inside `groupTransition`,
            //   matching upstream's `if (!g1 || !g2)`.
            groupTransition(oldAxisGroup, self._axisGroup, axisModel)
        }

        super.render(axisModel, ecModel, api, payload)
    }

    // upstream: remove() { rectCoordAxisHandleRemove(this); }
    //   The base `AxisView.remove(ecModel, api)` carries the two args (ignored upstream); the signature
    //   is matched here so it overrides. `rectCoordAxisHandleRemove` clears the cached splitArea colors —
    //   see `_splitAreaColors`.
    open override func remove(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        rectCoordAxisHandleRemove(self)
    }
}

// upstream: interface AxisElementBuilder { (axisView, axisGroup, axisModel, gridModel, api): void }
typealias AxisElementBuilder = (
    _ axisView: CartesianAxisView,
    _ axisGroup: Group,
    _ axisModel: CartesianAxisModel,
    _ gridModel: GridModel,
    _ api: ExtensionAPI
) -> Void

// upstream: const axisElementBuilders: Record<typeof selfBuilderAttrs[number], AxisElementBuilder> = { ... }
private let axisElementBuilders: [String: AxisElementBuilder] = [

    "splitLine": { axisView, axisGroup, axisModel, gridModel, api in
        let axis = axisModel.axis as! Axis2D

        if axis.scale.isBlank() {
            return
        }

        let splitLineModel = axisModel.getModel("splitLine")
        let lineStyleModel = splitLineModel.getModel("lineStyle")
        // upstream: let lineColors = lineStyleModel.get('color');
        let lineColorsRaw = lineStyleModel.get("color")
        // upstream: splitLineModel.get('showMinLine') !== false
        let showMinLine = (splitLineModel.get("showMinLine") as? Bool) != false
        let showMaxLine = (splitLineModel.get("showMaxLine") as? Bool) != false

        // upstream: lineColors = zrUtil.isArray(lineColors) ? lineColors : [lineColors];
        let lineColors: [Any?]
        if util.isArray(lineColorsRaw) {
            lineColors = (lineColorsRaw as? [Any])?.map { $0 as Any? } ?? [lineColorsRaw]
        }
        else {
            lineColors = [lineColorsRaw]
        }
        // Guard `lineCount % lineColors.count` against an explicit empty `color: []` — Swift `%` by zero
        //   traps. Upstream strokes with whatever colour the canvas has at that moment, here the lines are left out.
        if lineColors.isEmpty {
            return
        }

        // upstream: const gridRect = gridModel.coordinateSystem.getRect();
        let gridRect = (gridModel.coordinateSystem as! Grid).getRect()
        let isHorizontal = axis.isHorizontal()

        var lineCount = 0

        let ticksCoords = axis.getTicksCoords(GetTicksCoordsOpt(
            tickModel: splitLineModel,
            breakTicks: "none",
            pruneByBreak: "preserve_extent_bound"
        ))

        var p1 = [Double](repeating: 0, count: 2)
        var p2 = [Double](repeating: 0, count: 2)

        let lineStyle = lineStyleModel.getLineStyle()
        for i in 0..<ticksCoords.count {
            let tickCoord = axis.toGlobalCoord(ticksCoords[i].coord)

            if (i == 0 && !showMinLine) || (i == ticksCoords.count - 1 && !showMaxLine) {
                continue
            }

            let tickValue = ticksCoords[i].tickValue

            if isHorizontal {
                p1[0] = tickCoord
                p1[1] = gridRect.y
                p2[0] = tickCoord
                p2[1] = gridRect.y + gridRect.height
            }
            else {
                p1[0] = gridRect.x
                p1[1] = tickCoord
                p2[0] = gridRect.x + gridRect.width
                p2[1] = tickCoord
            }

            let colorIndex = (lineCount) % lineColors.count
            lineCount += 1   // upstream: (lineCount++)

            // upstream: style: zrUtil.defaults({ stroke: lineColors[colorIndex] }, lineStyle)
            //   `defaults(target, source)` keeps `target.stroke` and fills the rest from `lineStyle`.
            var styleDict: [String: Any] = [:]
            if let c = lineColors[colorIndex] { styleDict["stroke"] = c }
            _ = util.defaults(&styleDict, lineStyle)

            var lineShape = LineShape()
            lineShape.x1 = p1[0]
            lineShape.y1 = p1[1]
            lineShape.x2 = p2[0]
            lineShape.y2 = p2[1]

            let line = Line([
                "shape": lineShape as PathShape,
                "style": barStyleFromDict(styleDict)
            ])
            // upstream: anid: tickValue != null ? 'line_' + tickValue : null
            //   `AxisTickCoord.tickValue` is a non-optional `Double`, so the `!= null` guard
            //   is always true; `anid` is consumed by `groupTransition` (called in `render`).
            //   interpolating a Swift `Double` formats "line_5.0" where upstream JS yields
            //   "line_5". Harmless: `anid` has a single consumer (`groupTransition`'s elMap lookup)
            //   and both the old and the new group are built by this same code, so the values are
            //   symmetric across renders. The same drift applies to `minor_line_*` / `area_*` here
            //   and to `AxisBuilder`'s ids — fix all of them together or none.
            line.anid = "line_\(tickValue)"
            line.autoBatch = true
            line.silent = true

            // upstream: graphic.subPixelOptimizeLine(line.shape, lineStyle.lineWidth);
            var optimized = line.shape as! LineShape
            optimized = subPixelOptimizeLine(optimized, lineStyle["lineWidth"] as? Double)
            line.shape = optimized

            _ = axisGroup.add(line)
        }
    },

    "minorSplitLine": { axisView, axisGroup, axisModel, gridModel, api in
        let axis = axisModel.axis as! Axis2D

        let minorSplitLineModel = axisModel.getModel("minorSplitLine")
        let lineStyleModel = minorSplitLineModel.getModel("lineStyle")

        let gridRect = (gridModel.coordinateSystem as! Grid).getRect()
        let isHorizontal = axis.isHorizontal()

        let minorTicksCoords = axis.getMinorTicksCoords()
        if minorTicksCoords.isEmpty {
            return
        }
        var p1 = [Double](repeating: 0, count: 2)
        var p2 = [Double](repeating: 0, count: 2)

        let lineStyle = lineStyleModel.getLineStyle()

        for i in 0..<minorTicksCoords.count {
            for k in 0..<minorTicksCoords[i].count {
                let tickCoord = axis.toGlobalCoord(minorTicksCoords[i][k].coord)

                if isHorizontal {
                    p1[0] = tickCoord
                    p1[1] = gridRect.y
                    p2[0] = tickCoord
                    p2[1] = gridRect.y + gridRect.height
                }
                else {
                    p1[0] = gridRect.x
                    p1[1] = tickCoord
                    p2[0] = gridRect.x + gridRect.width
                    p2[1] = tickCoord
                }

                var lineShape = LineShape()
                lineShape.x1 = p1[0]
                lineShape.y1 = p1[1]
                lineShape.x2 = p2[0]
                lineShape.y2 = p2[1]

                let line = Line([
                    "shape": lineShape as PathShape,
                    "style": barStyleFromDict(lineStyle)
                ])
                // upstream: anid: 'minor_line_' + minorTicksCoords[i][k].tickValue
                line.anid = "minor_line_\(minorTicksCoords[i][k].tickValue)"
                line.autoBatch = true
                line.silent = true

                // upstream: graphic.subPixelOptimizeLine(line.shape, lineStyle.lineWidth);
                var optimized = line.shape as! LineShape
                optimized = subPixelOptimizeLine(optimized, lineStyle["lineWidth"] as? Double)
                line.shape = optimized

                _ = axisGroup.add(line)
            }
        }
    },

    "splitArea": { axisView, axisGroup, axisModel, gridModel, api in
        // upstream: rectCoordAxisBuildSplitArea(axisView, axisGroup, axisModel, gridModel);
        //   (at the end of this file)
        rectCoordAxisBuildSplitArea(axisView, axisGroup, axisModel, gridModel)
    },

    "breakArea": { axisView, axisGroup, axisModel, gridModel, api in
        // upstream:
        //   const axisBreakHelper = getAxisBreakHelper();
        //   const scale = axisModel.axis.scale;
        //   if (axisBreakHelper && scale.type !== 'ordinal') {
        //       axisBreakHelper.rectCoordBuildBreakAxis(
        //           axisGroup, axisView, axisModel, gridModel.coordinateSystem.getRect(), api);
        //   }
        let axis = axisModel.axis as! Axis2D
        rectCoordBuildBreakAxis(
            axisGroup, axisModel, axis, axis.isHorizontal(), axis.toGlobalCoord,
            (gridModel.coordinateSystem as! Grid).getRect()
        )
    }
]

// upstream: export class CartesianXAxisView extends CartesianAxisView {
//     static type = 'xAxis';
//     type = CartesianXAxisView.type;
// }
open class CartesianXAxisView: CartesianAxisView {
    public static let xAxisType = "xAxis"
    open override var type: String {
        get { CartesianXAxisView.xAxisType }
        set { }
    }
}

// upstream: export class CartesianYAxisView extends CartesianAxisView {
//     static type = 'yAxis';
//     type = CartesianXAxisView.type;    // <- NOTE: upstream assigns CartesianXAxisView.type (='xAxis')
// }
//   The instance `type` is set from `CartesianXAxisView.type` upstream (a known upstream quirk — the
//   static `type` is 'yAxis' but the instance `type` reads 'xAxis'). Preserved faithfully.
open class CartesianYAxisView: CartesianAxisView {
    public static let yAxisType = "yAxis"
    open override var type: String {
        get { CartesianXAxisView.xAxisType }  // upstream: CartesianXAxisView.type (preserved verbatim)
        set { }
    }
}

// export default CartesianAxisView;  -> `open class CartesianAxisView` above.

// ================================================================================================
// upstream: echarts/src/util/graphic.ts `subPixelOptimizeLine(shape, lineWidth)` — a thin wrapper over
//   zrender's `subPixelOptimizeUtil.subPixelOptimizeLine(shape, shape, {lineWidth})` that mutates
//   `shape` in place and returns it. Per CONVENTIONS §3 the ZRenderKit variant
//   (`subPixelOptimizeNS.subPixelOptimizeLine`) is value-returning, so this wrapper is value-returning
//   too: it optimizes and returns a fresh `LineShape` (call sites assign it back to `line.shape`).
// ================================================================================================
func subPixelOptimizeLine(_ shape: LineShape, _ lineWidth: Double?) -> LineShape {
    var style = PathStyleProps()
    style.lineWidth = lineWidth
    let out = subPixelOptimizeNS.subPixelOptimizeLine(
        subPixelOptimizeNS.LineShape(x1: shape.x1, y1: shape.y1, x2: shape.x2, y2: shape.y2),
        style
    )!
    var s = shape
    s.x1 = out.x1
    s.y1 = out.y1
    s.x2 = out.x2
    s.y2 = out.y2
    return s
}

// ================================================================================================
// upstream: echarts/src/component/axis/axisSplitHelper.ts — the SHARED splitArea helper (also consumed by
//   SingleAxisView, which has its own copy). The `makeInner` inner store keyed on the axis view is ported as
//   `CartesianAxisView._splitAreaColors`.
// ================================================================================================
private func rectCoordAxisBuildSplitArea(
    _ axisView: CartesianAxisView,
    _ axisGroup: Group,
    _ axisModel: CartesianAxisModel,
    _ gridModel: GridModel
) {
    // upstream: const axis = axisModel.axis;  (`AxisBaseModel.axis` is `Any` → downcast to `Axis2D`.)
    let axis = axisModel.axis as! Axis2D

    if axis.scale.isBlank() {
        return
    }

    let splitAreaModel = axisModel.getModel("splitArea")
    let areaStyleModel = splitAreaModel.getModel("areaStyle")
    // upstream: let areaColors = areaStyleModel.get('color');
    let areaColorsRaw = areaStyleModel.get("color")

    // upstream: const gridRect = gridModel.coordinateSystem.getRect();
    let gridRect = (gridModel.coordinateSystem as! Grid).getRect()

    let ticksCoords = axis.getTicksCoords(GetTicksCoordsOpt(
        tickModel: splitAreaModel,
        breakTicks: "none",
        pruneByBreak: "preserve_extent_bound"
    ))

    // upstream: if (!ticksCoords.length) { return; }
    if ticksCoords.isEmpty {
        return
    }

    // upstream: areaColors = zrUtil.isArray(areaColors) ? areaColors : [areaColors];
    let areaColors: [Any?] = util.isArray(areaColorsRaw)
        ? ((areaColorsRaw as? [Any])?.map { $0 as Any? } ?? [areaColorsRaw])
        : [areaColorsRaw]
    // upstream: const areaColorsLen = areaColors.length;
    //   Guard `% areaColorsLen` against an explicit empty `color: []` (Swift `%` by zero traps; cf. SingleAxisView).
    let areaColorsLen = areaColors.count
    if areaColorsLen == 0 {
        return
    }

    // For Making appropriate splitArea animation, the color and anid should be corresponding to previous one.
    let lastSplitAreaColors = axisView._splitAreaColors
    var newSplitAreaColors: [Double: Int] = [:]
    var colorIndex = 0
    if let lastSplitAreaColors = lastSplitAreaColors {
        for i in 0..<ticksCoords.count {
            // upstream: const cIndex = lastSplitAreaColors.get(ticksCoords[i].tickValue);
            if let cIndex = lastSplitAreaColors[ticksCoords[i].tickValue] {
                colorIndex = (cIndex + (areaColorsLen - 1) * i) % areaColorsLen
                break
            }
        }
    }

    var prev = axis.toGlobalCoord(ticksCoords[0].coord)

    // upstream: const areaStyle = areaStyleModel.getAreaStyle();
    let areaStyle = areaStyleModel.getAreaStyle()

    for i in 1..<ticksCoords.count {
        let tickCoord = axis.toGlobalCoord(ticksCoords[i].coord)

        let x: Double
        let y: Double
        let width: Double
        let height: Double
        if axis.isHorizontal() {
            x = prev
            y = gridRect.y
            width = tickCoord - x
            height = gridRect.height
            prev = x + width
        }
        else {
            x = gridRect.x
            y = prev
            width = gridRect.width
            height = tickCoord - y
            prev = y + height
        }

        // upstream: const tickValue = ticksCoords[i - 1].tickValue;
        //   `tickValue != null && newSplitAreaColors.set(...)` — always non-null in this port (`Double`).
        let tickValue = ticksCoords[i - 1].tickValue
        newSplitAreaColors[tickValue] = colorIndex

        // upstream: style: zrUtil.defaults({ fill: areaColors[colorIndex] }, areaStyle)
        //   the explicit per-band `fill` wins; the rest (opacity/shadow) fills from areaStyle.
        var styleDict: [String: Any] = [:]
        if let c = areaColors[colorIndex] { styleDict["fill"] = c }
        _ = util.defaults(&styleDict, areaStyle)

        var rectShape = RectShape()
        rectShape.x = x
        rectShape.y = y
        rectShape.width = width
        rectShape.height = height

        let rect = Rect([
            "shape": rectShape as PathShape,
            "style": barStyleFromDict(styleDict)
        ])
        // upstream: anid: tickValue != null ? 'area_' + tickValue : null
        rect.anid = "area_\(tickValue)"
        rect.autoBatch = true
        rect.silent = true
        _ = axisGroup.add(rect)

        colorIndex = (colorIndex + 1) % areaColorsLen
    }

    // upstream: inner(axisView).splitAreaColors = newSplitAreaColors;
    axisView._splitAreaColors = newSplitAreaColors
}

// upstream: export function rectCoordAxisHandleRemove(axisView) { inner(axisView).splitAreaColors = null; }
private func rectCoordAxisHandleRemove(_ axisView: CartesianAxisView) {
    axisView._splitAreaColors = nil
}

// ================================================================================================
// upstream: echarts/src/component/axis/axisBreakHelperImpl.ts `rectCoordBuildBreakAxis`: the two irregular zigzag
//   borders of each break plus the polygon between them. At a zero-gap break only the first border is drawn.
// TODO: `expandOnClick` (default true) is not ported: a click on the break area does nothing. It needs
//   the actions of `component/axis/axisAction.ts`.
// ================================================================================================
func rectCoordBuildBreakAxis(
    _ axisGroup: Group,
    _ axisModel: AxisBaseModel,
    _ axis: Axis,
    _ isAxisHorizontal: Bool,
    _ toGlobalCoord: (Double) -> Double,
    _ coordSysRect: LayoutRect
) {
    let breaks = getVisibleBreaks(axis.scale)
    guard !breaks.isEmpty else { return }
    let breakAreaModel = axisModel.getModel("breakArea")

    let zigzagAmplitude = number.optionNumber(breakAreaModel.get("zigzagAmplitude")) ?? 0
    // Use arbitrary value to avoid dead loop if user gives inappropriate settings.
    let zigzagMinSpan = max(2, number.optionNumber(breakAreaModel.get("zigzagMinSpan")) ?? 0)
    let zigzagMaxSpan = max(zigzagMinSpan, number.optionNumber(breakAreaModel.get("zigzagMaxSpan")) ?? 0)
    let zigzagZ = number.optionNumber(breakAreaModel.get("zigzagZ")) ?? 0

    let itemStyle = breakAreaModel.getModel("itemStyle").getItemStyle()
    var polylineStyle = barStyleFromDict(itemStyle.filter { ["stroke", "lineWidth", "lineDash"].contains($0.key) })
    polylineStyle.fill = .string("none")
    let polygonStyle = barStyleFromDict(itemStyle.filter { ["fill", "opacity"].contains($0.key) })

    let zigzagCoordMin = isAxisHorizontal ? coordSysRect.y : coordSysRect.x
    let zigzagCoordMax = isAxisHorizontal
        ? coordSysRect.y + coordSysRect.height
        : coordSysRect.x + coordSysRect.width

    // Apply `subPixelOptimizeLine` for alignning with break ticks.
    func subPixelOpt(_ brkCoord: Double) -> Double {
        let dummyShape = subPixelOptimizeLine(
            isAxisHorizontal
                ? lineShapeOf(brkCoord, zigzagCoordMin, brkCoord, zigzagCoordMax)
                : lineShapeOf(zigzagCoordMin, brkCoord, zigzagCoordMax, brkCoord),
            1
        )
        return isAxisHorizontal ? dummyShape.x1 : dummyShape.y1
    }

    let group = Group(["ignoreModelZ": true])
    for brk in breaks {
        var startCoord = toGlobalCoord(axis.dataToCoord(brk.vmin, true))
        var endCoord = toGlobalCoord(axis.dataToCoord(brk.vmax, true))
        if endCoord < startCoord { swap(&startCoord, &endCoord) }
        startCoord = subPixelOpt(startCoord)
        endCoord = subPixelOpt(endCoord)

        var pointsA: [VectorArray] = []
        var pointsB: [VectorArray] = []
        var isSwap = true
        var current = zigzagCoordMin
        // Upstream caches Math.random() values so the irregular outline remains stable.
        // Use a deterministic LCG here for the same visual character and stable snapshots.
        var randomState = UInt64(brk.vmin.bitPattern ^ brk.vmax.bitPattern) | 1

        while true {
            // Use `isFirstPoint` `isLastPoint` to ensure the intersections between zigzag
            // and axis are precise, thus it can join its axis tick correctly.
            let isFirstPoint = pointsA.isEmpty
            // Written this way, a size that is not a number ends the loop.
            let isLastPoint = !(current < zigzagCoordMax)
            if isLastPoint { current = zigzagCoordMax }

            var a = startCoord
            var b = endCoord
            if !isFirstPoint && !isLastPoint {
                let offset = isSwap ? -zigzagAmplitude : zigzagAmplitude
                a += offset
                b += offset
            }
            pointsA.append(isAxisHorizontal ? VectorArray(a, current) : VectorArray(current, a))
            pointsB.append(isAxisHorizontal ? VectorArray(b, current) : VectorArray(current, b))
            if isLastPoint { break }

            randomState = randomState &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
            let randomVal = Double(randomState >> 11) / Double(UInt64.max >> 11)
            current += randomVal * (zigzagMaxSpan - zigzagMinSpan) + zigzagMinSpan
            isSwap.toggle()
        }

        let anidSuffix = "\(brk.vmin)_\(brk.vmax)"
        func addShape(_ el: Path, _ name: String) {
            el.anid = "break_\(name)_\(anidSuffix)"
            el.silent = true
            el.z = zigzagZ
            _ = group.add(el)
        }
        func polyline(_ points: [VectorArray]) -> Polyline {
            var shape = PolylineShape()
            shape.points = points
            return Polyline(["shape": shape as PathShape, "style": polylineStyle])
        }

        // Create two polylines and add them to the breakGroup
        addShape(polyline(pointsA), "a")

        /* Add the second polyline and a polygon only if the gap is not zero
         * Otherwise if the polyline is with dashed line or being opaque,
         * it may not be constant with breaks with non-zero gaps. */
        if brk.gapReal != 0 {
            addShape(polyline(pointsB), "b")

            // Creating the polygon that fills the area between the polylines
            // From end to start for polygon.
            var shape = PolygonShape()
            shape.points = pointsA + pointsB.reversed()
            addShape(Polygon(["shape": shape as PathShape, "style": polygonStyle]), "c")
        }
    }
    _ = axisGroup.add(group)
}
