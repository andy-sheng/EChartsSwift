// Ported from echarts/src/component/axis/SingleAxisView.ts — keep in sync with upstream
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
//   import * as zrUtil from 'zrender/src/core/util';               → `util.*` (ZRenderKit; each/defaults/isArray).
//   import AxisBuilder from './AxisBuilder';                       → `AxisBuilder` (component/axis/AxisBuilder.swift).
//   import * as graphic from '../../util/graphic';
//     → `graphic.Group` / `graphic.Line` are the ZRenderKit scene-graph types. `graphic.mergePath` →
//       ZRenderKit `mergePath` (Tool/ToolPath). `graphic.subPixelOptimizeLine` → the value-returning
//       wrapper in CartesianAxisView.swift. `graphic.groupTransition` → the top-level `groupTransition`
//       free func in util/graphic.swift (called bare; see `render`).
//   import * as singleAxisHelper from '../../coord/single/singleAxisHelper';
//     → `enum singleAxisHelper` (coord/single/singleAxisHelper.swift). Upstream `layout` returns a
//       `LayoutResult`, here it is the `AxisBuilderCfg` (the `z2:1` field is dropped, same deviation as
//       CartesianAxisLayout / RadiusAxisView.layoutAxis → AxisBuilderCfg).
//   import AxisView from './AxisView';                             → `AxisView` (component/axis/AxisView.swift).
//   import {rectCoordAxisBuildSplitArea, rectCoordAxisHandleRemove} from './axisSplitHelper';
//     → no file of its own here. Its SingleAxis path is reproduced as file-private functions at
//       the bottom of this file (`rectCoordAxisBuildSplitArea` builds the alternating splitArea color bands;
//       `rectCoordAxisHandleRemove` clears the color cache). The `makeInner` inner store is the
//       `_splitAreaColors` property.
//   import SingleAxisModel from '../../coord/single/AxisModel';
//     → `SingleAxisModel` (SingleAxisModel.swift, NOT `AxisModel.swift`, to avoid the SwiftPM object-name
//       collision with the cartesian/polar `AxisModel`).
//   import GlobalModel from '../../model/Global';                  → `GlobalModel`.
//   import ExtensionAPI from '../../core/ExtensionAPI';            → `ExtensionAPI`.
//   import { Payload } from '../../util/types';                    → `Payload` (util/types.swift).
//   import { getAxisBreakHelper } from './axisBreakHelper';        → no such helper here; `rectCoordBuildBreakAxis`
//     is in CartesianAxisView.swift.

// upstream: const selfBuilderAttrs = ['splitArea', 'splitLine', 'breakArea'] as const;
private let selfBuilderAttrs: [String] = [
    "splitArea", "splitLine", "breakArea"
]

// upstream: class SingleAxisView extends AxisView { ... }
// CONVENTIONS §2: reference type, not subclassed upstream → `final class` (extending the reference
//   `open class AxisView`). `type` / `axisPointerClass` override the base `open var`s as computed
//   read-only properties (the upstream fields are `readonly`; cf. CartesianAxisView / RadiusAxisView).
final class SingleAxisView: AxisView {

    // upstream: static readonly type = 'singleAxis';
    public static let singleAxisType = "singleAxis"
    // upstream: readonly type = SingleAxisView.type;
    override var type: String {
        get { SingleAxisView.singleAxisType }
        set { /* readonly upstream */ }
    }

    // upstream: private _axisGroup: graphic.Group;
    private var _axisGroup: Group!

    // upstream: axisSplitHelper's `makeInner<{ splitAreaColors: HashMap<number> }, AxisView>()` inner store,
    //   keyed on the axis view. `makeInner(axisView).splitAreaColors` is functionally an instance property on
    //   the view, so it is ported here as a stored property (same observable effect; the HashMap<number> keyed
    //   by tickValue is a `[Double: Int]`). Written by `rectCoordAxisBuildSplitArea`, cleared by `remove()`
    //   (`rectCoordAxisHandleRemove`). Kept for splitArea animation color/anid continuity across re-renders.
    fileprivate var _splitAreaColors: [Double: Int]?

    // upstream: axisPointerClass = 'SingleAxisPointer';
    override var axisPointerClass: String? {
        get { "SingleAxisPointer" }
        set { /* readonly upstream */ }
    }

    // upstream: render(axisModel: SingleAxisModel, ecModel: GlobalModel, api: ExtensionAPI, payload: Payload)
    //   The base `AxisView.render` signature is (model: ComponentModel, ecModel, api, payload); the concrete
    //   `SingleAxisModel` is recovered by downcast (cf. CartesianAxisView.render).
    override func render(
        _ axisModel: ComponentModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        let axisModel = axisModel as! SingleAxisModel

        // upstream: const group = this.group;
        let group = self.group

        group.removeAll()

        // upstream: const oldAxisGroup = this._axisGroup; this._axisGroup = new graphic.Group();
        let oldAxisGroup = self._axisGroup
        self._axisGroup = Group()

        // upstream: const layout = singleAxisHelper.layout(axisModel);
        let layout = singleAxisHelper.layout(axisModel)

        // upstream: const axisBuilder = new AxisBuilder(axisModel, api, layout);
        let axisBuilder = AxisBuilder(axisModel, api, layout)

        axisBuilder.build()

        _ = group.add(self._axisGroup)
        _ = group.add(axisBuilder.group)

        // upstream: zrUtil.each(selfBuilderAttrs, function (name) {
        //     if (axisModel.get([name, 'show'])) {
        //         axisElementBuilders[name](this, this.group, this._axisGroup, axisModel, api);
        //     }
        // }, this);
        for name in selfBuilderAttrs {
            if number.jsTruthy(axisModel.get([name, "show"])) {
                axisElementBuilders[name]!(self, self.group, self._axisGroup, axisModel, api)
            }
        }

        // upstream: graphic.groupTransition(oldAxisGroup, this._axisGroup, axisModel);
        //   `groupTransition` is a top-level free func in util/graphic.swift; it no-ops when `oldAxisGroup`
        //   is nil (first render), mirroring upstream's `if (!g1 || !g2) return`.
        groupTransition(oldAxisGroup, self._axisGroup, axisModel)

        super.render(axisModel, ecModel, api, payload)
    }

    // upstream: remove() { rectCoordAxisHandleRemove(this); }
    //   The base `AxisView.remove(ecModel, api)` carries the two args (ignored upstream); the signature is
    //   matched here so it overrides. `rectCoordAxisHandleRemove` clears the cached splitArea colors — ported
    //   inline against the `_splitAreaColors` property (see the store note above).
    override func remove(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        rectCoordAxisHandleRemove(self)
    }
}

// upstream: interface AxisElementBuilder {
//     (axisView: SingleAxisView, group: graphic.Group, axisGroup: graphic.Group,
//      axisModel: SingleAxisModel, api: ExtensionAPI): void
// }
//   Named `SingleAxisElementBuilder` (not `AxisElementBuilder`) to avoid clashing with
//   CartesianAxisView.swift's same-module `AxisElementBuilder` typealias.
typealias SingleAxisElementBuilder = (
    _ axisView: SingleAxisView,
    _ group: Group,
    _ axisGroup: Group,
    _ axisModel: SingleAxisModel,
    _ api: ExtensionAPI
) -> Void

// upstream: const axisElementBuilders: Record<typeof selfBuilderAttrs[number], AxisElementBuilder> = { ... }
private let axisElementBuilders: [String: SingleAxisElementBuilder] = [

    "splitLine": { axisView, group, axisGroup, axisModel, api in
        // upstream: const axis = axisModel.axis;
        //   `SingleAxisModel.axis` is typed `Any` (AxisBaseModel.axis) → downcast to `SingleAxis`.
        let axis = axisModel.axis as! SingleAxis

        if axis.scale.isBlank() {
            return
        }

        let splitLineModel = axisModel.getModel("splitLine")
        let lineStyleModel = splitLineModel.getModel("lineStyle")
        // upstream: let lineColors = lineStyleModel.get('color');
        let lineColorsRaw = lineStyleModel.get("color")
        // upstream: lineColors = lineColors instanceof Array ? lineColors : [lineColors];
        let lineColors: [Any?] = util.isArray(lineColorsRaw)
            ? ((lineColorsRaw as? [Any])?.map { $0 as Any? } ?? [lineColorsRaw])
            : [lineColorsRaw]

        // Guard `lineCount % lineColors.count` against an explicit empty `color: []` — Swift `%` by zero
        // traps, whereas upstream's NaN bucket draws nothing (cf. RadiusAxisView.splitLine).
        if lineColors.isEmpty {
            return
        }

        // upstream: const lineWidth = lineStyleModel.get('width');
        //   Read with `number.optionNumber` (NOT a bare `as? Double`) — the Int-vs-Double option-read trap (CONVENTIONS
        //   trap #1): a bare `"width": 1` default literal boxes as Int and would silently drop.
        let lineWidth = number.optionNumber(lineStyleModel.get("width"))

        // upstream: const gridRect = axisModel.coordinateSystem.getRect();
        //   `SingleAxisModel.coordinateSystem` is the concrete `Single`; `getRect()`
        //   returns a `LayoutRect` with x/y/width/height.
        let gridRect = (axisModel.coordinateSystem as! Single).getRect()
        let isHorizontal = axis.isHorizontal()

        // upstream: const splitLines: graphic.Line[][] = [];
        var splitLines: [[Line]] = []
        var lineCount = 0

        let ticksCoords = axis.getTicksCoords(GetTicksCoordsOpt(
            tickModel: splitLineModel,
            breakTicks: "none",
            pruneByBreak: "preserve_extent_bound"
        ))

        var p1 = [Double](repeating: 0, count: 2)
        var p2 = [Double](repeating: 0, count: 2)

        for i in 0..<ticksCoords.count {
            let tickCoord = axis.toGlobalCoord(ticksCoords[i].coord)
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

            // upstream: const line = new graphic.Line({ shape: {x1,y1,x2,y2}, silent: true });
            let lineShape = lineShapeOf(p1[0], p1[1], p2[0], p2[1])
            let line = Line([
                "shape": lineShape as PathShape,
                "silent": true
            ])
            // upstream: graphic.subPixelOptimizeLine(line.shape, lineWidth);  (mutates line.shape in place)
            line.shape = subPixelOptimizeLine(lineShape, lineWidth)

            // upstream: const colorIndex = (lineCount++) % lineColors.length;
            let colorIndex = lineCount % lineColors.count
            lineCount += 1
            // upstream: splitLines[colorIndex] = splitLines[colorIndex] || [];
            while splitLines.count <= colorIndex { splitLines.append([]) }
            splitLines[colorIndex].append(line)
        }

        // upstream: const lineStyle = lineStyleModel.getLineStyle(['color']);
        let lineStyle = lineStyleModel.getLineStyle(["color"])
        for i in 0..<splitLines.count {
            // upstream: style: zrUtil.defaults({ stroke: lineColors[i % lineColors.length] }, lineStyle)
            //   `defaults(target, source)` keeps `target.stroke` and fills the rest from `lineStyle`.
            var styleDict: [String: Any] = [:]
            if let c = lineColors[i % lineColors.count] { styleDict["stroke"] = c }
            _ = util.defaults(&styleDict, lineStyle)

            // upstream: group.add(graphic.mergePath(splitLines[i], { style: ..., silent: true }));
            _ = group.add(mergePath(
                splitLines[i], [
                    "style": barStyleFromDict(styleDict),
                    "silent": true
                ]
            ))
        }
    },

    "splitArea": { axisView, group, axisGroup, axisModel, api in
        // upstream: rectCoordAxisBuildSplitArea(axisView, axisGroup, axisModel, axisModel);
        //   See `rectCoordAxisBuildSplitArea` below. `gridModel === axisModel` for single-axis.
        _ = api
        rectCoordAxisBuildSplitArea(axisView, axisGroup, axisModel, axisModel)
    },

    "breakArea": { axisView, group, axisGroup, axisModel, api in
        // upstream:
        //   const axisBreakHelper = getAxisBreakHelper();
        //   const scale = axisModel.axis.scale;
        //   if (axisBreakHelper && scale.type !== 'ordinal') {
        //       axisBreakHelper.rectCoordBuildBreakAxis(
        //           group, axisView, axisModel, axisModel.coordinateSystem.getRect(), api);
        //   }
        let axis = axisModel.axis as! SingleAxis
        rectCoordBuildBreakAxis(
            group, axisModel, axis, axis.isHorizontal(), axis.toGlobalCoord,
            (axisModel.coordinateSystem as! Single).getRect()
        )
    }
]

// export default SingleAxisView;  → `final class SingleAxisView` above.


// ============================================================================
// `component/axis/axisSplitHelper.{rectCoordAxisBuildSplitArea,rectCoordAxisHandleRemove}` is a
//   SHARED helper upstream (also consumed by CartesianAxisView). Its SingleAxis path is reproduced here as
//   file-private functions. The `makeInner` inner store keyed on the axis view is the
//   `SingleAxisView._splitAreaColors` property. `gridModel === axisModel` for single-axis.
// ============================================================================

private func rectCoordAxisBuildSplitArea(
    _ axisView: SingleAxisView,
    _ axisGroup: Group,
    _ axisModel: SingleAxisModel,
    _ gridModel: SingleAxisModel
) {
    // upstream: const axis = axisModel.axis;  (`SingleAxisModel.axis` is `Any` → downcast to `SingleAxis`.)
    let axis = axisModel.axis as! SingleAxis

    if axis.scale.isBlank() {
        return
    }

    let splitAreaModel = axisModel.getModel("splitArea")
    let areaStyleModel = splitAreaModel.getModel("areaStyle")
    // upstream: let areaColors = areaStyleModel.get('color');
    let areaColorsRaw = areaStyleModel.get("color")

    // upstream: const gridRect = gridModel.coordinateSystem.getRect();
    let gridRect = (gridModel.coordinateSystem as! Single).getRect()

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
    //   Guard `% areaColorsLen` against an explicit empty `color: []` (Swift `%` by zero traps; cf. splitLine).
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

        var rectShape = RectShape()
        rectShape.x = x
        rectShape.y = y
        rectShape.width = width
        rectShape.height = height

        // upstream: style: zrUtil.defaults({ fill: areaColors[colorIndex] }, areaStyle)
        var styleDict: [String: Any] = [:]
        if let c = areaColors[colorIndex] { styleDict["fill"] = c }
        _ = util.defaults(&styleDict, areaStyle)

        // upstream: axisGroup.add(new graphic.Rect({ anid, shape, style, autoBatch: true, silent: true }));
        let rect = Rect([
            "anid": "area_" + number.jsNumberString(tickValue),
            "shape": rectShape as PathShape,
            "style": barStyleFromDict(styleDict),
            "silent": true
        ])
        rect.autoBatch = true
        _ = axisGroup.add(rect)

        colorIndex = (colorIndex + 1) % areaColorsLen
    }

    // upstream: inner(axisView).splitAreaColors = newSplitAreaColors;
    axisView._splitAreaColors = newSplitAreaColors
}

// upstream: export function rectCoordAxisHandleRemove(axisView) { inner(axisView).splitAreaColors = null; }
private func rectCoordAxisHandleRemove(_ axisView: SingleAxisView) {
    axisView._splitAreaColors = nil
}
