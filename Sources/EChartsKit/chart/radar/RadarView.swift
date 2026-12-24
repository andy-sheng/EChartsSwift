// Ported from echarts/src/chart/radar/RadarView.ts — keep in sync with upstream.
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
//   import * as graphic from '../../util/graphic';                 -> `Polyline` / `Polygon` / `Group` (ZRenderKit),
//       `initProps` / `updateProps` (animation/basicTransition.swift).
//   import { setStatesStylesFromModel, toggleHoverEmphasis } from '../../util/states';
//       -> `states` (util/states.swift).
//   import * as zrUtil from 'zrender/src/core/util';               -> `zrUtil.defaults` inlined / map dropped.
//   import * as symbolUtil from '../../util/symbol';               -> `symbol` namespace (util/symbol.swift).
//   import ChartView from '../../view/Chart';                      -> ChartView (view/Chart.swift).
//   import RadarSeriesModel, { RadarSeriesDataItemOption, SERIES_TYPE_RADAR } from './RadarSeries';
//       -> sibling RadarSeries.swift.
//   import ExtensionAPI from '../../core/ExtensionAPI';            -> ExtensionAPI.
//   import SeriesData from '../../data/SeriesData';                -> SeriesData.
//   import { ColorString } from '../../util/types';                -> type-only.
//   import GlobalModel from '../../model/Global';                  -> GlobalModel.
//   import { VectorArray } from 'zrender/src/core/vector';         -> VectorArray (ZRenderKit).
//   import { setLabelStyle, getLabelStatesModels } from '../../label/labelStyle';  -> label/labelStyle.swift.
//   import ZRImage from 'zrender/src/graphic/Image';               -> ZRenderKit.ZRImage.
//   import { saveOldStyle } from '../../animation/basicTransition'; -> animation/basicTransition.swift.

// type RadarSymbol = ReturnType<typeof symbolUtil.createSymbol> & { __dimIdx: number };
//   no literal `__dimIdx` tag is stored — symbols are added to `symbolGroup` untagged, in vertex
//   order, so their index in the group IS `__dimIdx`.

// upstream: class RadarView extends ChartView { static readonly type = SERIES_TYPE_RADAR; readonly type = SERIES_TYPE_RADAR; ... }
open class RadarView: ChartView {

    // upstream: static readonly type = SERIES_TYPE_RADAR;  /  readonly type = SERIES_TYPE_RADAR;
    public static let radarType = SERIES_TYPE_RADAR
    open override var type: String {
        get { SERIES_TYPE_RADAR }
        set { /* readonly upstream */ }
    }

    // upstream: private _data: SeriesData<RadarSeriesModel>;
    private var _data: SeriesData?

    // upstream: render(seriesModel: RadarSeriesModel, ecModel: GlobalModel, api: ExtensionAPI)
    open override func render(
        _ seriesModelBase: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        // upstream typed `seriesModel: RadarSeriesModel`; the base override is typed `SeriesModel`.
        let seriesModel = seriesModelBase as! RadarSeriesModel

        // const polar = seriesModel.coordinateSystem;  — the radar coord, read for the collapse-to-center
        //   entrance (`getInitialPoints`). The final vertex positions come from `data.getItemLayout(idx)`.
        let group = self.group
        let data = seriesModel.getData()
        // const oldData = this._data;
        let oldData = self._data

        // ENTRANCE center (upstream `getInitialPoints` collapses the ring onto [polar.cx, polar.cy]).
        let radarCoord = seriesModel.radarCoordinateSystem
        let radarCx = radarCoord?.cx ?? 0
        let radarCy = radarCoord?.cy ?? 0

        // -------------------------------------------------------------------------------------------
        // upstream: data.diff(oldData).add(...).update(...).remove(...).execute();  then a styling pass.
        //   The per-data-item polyline/polygon/symbolGroup lifecycle is diffed against the previous render:
        //     add    → build the itemGroup + collapse-to-center `initProps` entrance (points grow from cx,cy)
        //     update → REUSE the retained itemGroup (from `oldData.getItemGraphicEl`) and `updateProps` the
        //              polyline/polygon `shape.points` to their new vertices (the data ring SLIDES). The
        //              vertex symbols are rebuilt within the reused group.
        //     remove → drop the itemGroup.
        // -------------------------------------------------------------------------------------------
        data.diff(oldData)
            .add { newIdx in
                if let itemGroup = self.buildRadarItem(data, seriesModel, newIdx, radarCx, radarCy) {
                    _ = group.add(itemGroup)
                    data.setItemGraphicEl(newIdx, itemGroup)
                }
            }
            .update { newIdx, oldIdx in
                // const itemGroup = oldData.getItemGraphicEl(oldIdx) as graphic.Group;
                if let itemGroup = oldData?.getItemGraphicEl(oldIdx) as? Group {
                    self.updateRadarItem(itemGroup, data, seriesModel, newIdx)
                    _ = group.add(itemGroup)
                    data.setItemGraphicEl(newIdx, itemGroup)
                }
                // Fallback: a matched item whose old graphic el is missing (e.g. previously skipped for a
                //   missing layout) — build it fresh with the entrance.
                else if let itemGroup = self.buildRadarItem(data, seriesModel, newIdx, radarCx, radarCy) {
                    _ = group.add(itemGroup)
                    data.setItemGraphicEl(newIdx, itemGroup)
                }
            }
            .remove { oldIdx in
                // .remove(idx => group.remove(oldData.getItemGraphicEl(idx)))
                if let itemGroup = oldData?.getItemGraphicEl(oldIdx) {
                    _ = group.remove(itemGroup)
                }
            }
            .execute()

        // upstream: `data.eachItemGraphicEl((itemGroup, idx) => { ... styling ... })` — a SEPARATE pass over
        //   the CURRENT items styles line + area (+ emphasis/blur/select states, polygon.ignore) and wires
        //   each itemGroup as a highDown dispatcher. Runs for both freshly-added and updated items.
        data.eachItemGraphicEl { el, idx in
            guard let itemGroup = el as? Group,
                  let polyline = itemGroup.childAt(0) as? Polyline,
                  let polygon = itemGroup.childAt(1) as? Polygon,
                  let symbolGroup = itemGroup.childAt(2) as? Group else { return }
            let itemModel = data.getItemModel(idx)
            // const itemStyle = data.getItemVisual(idx, 'style');  const color = itemStyle.fill;
            let itemStyle = data.getItemVisual(idx, "style") as? [String: Any]
            let color = itemStyle?["fill"]

            let decal = (data.getItemVisual(idx, "style") as? [String: Any])?["decal"]
            self.applyRadarItemStyles(polyline, polygon, itemModel, color, decal)

            // upstream per-vertex symbol styling half of the loop (RadarView.ts:235-265): full itemStyle +
            //   palette color + strokeNoScale, per-state itemStyle clone, and the value label.
            self.styleRadarSymbols(symbolGroup, itemModel, data, idx, itemStyle, color)

            // const emphasisModel = itemModel.getModel('emphasis');
            // toggleHoverEmphasis(itemGroup, focus, blurScope, disabled);
            let emphasisModel = itemModel.getModel(["emphasis"])
            let focus: InnerFocus? = emphasisModel.get("focus")
            let blurScope = (emphasisModel.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
            let isDisabled = number.jsTruthy(emphasisModel.get("disabled"))
            states.toggleHoverEmphasis(itemGroup, focus, blurScope, isDisabled)
        }

        // this._data = data;
        self._data = data
    }

    // upstream diff `.add`: build a fresh radar item (itemGroup with polyline=childAt(0), polygon=childAt(1),
    //   symbolGroup=childAt(2)) with the collapse-to-center entrance. Returns nil for a missing layout
    //   (upstream `if (!points) return;`). Styling is applied by the post-diff `eachItemGraphicEl` pass.
    private func buildRadarItem(
        _ data: SeriesData, _ seriesModel: RadarSeriesModel, _ idx: Int, _ radarCx: Double, _ radarCy: Double
    ) -> Group? {
        // const points = data.getItemLayout(idx);  if (!points) { return; }
        guard let points = radarPointsFromLayout(data.getItemLayout(idx)), points.count > 0 else {
            return nil
        }

        // const itemGroup = new graphic.Group();  const symbolGroup = new graphic.Group();
        let itemGroup = Group()
        let symbolGroup = Group()

        // --- polyline / polygon: shape.points = points --------------------------------------------
        var polylineShape = PolylineShape()
        polylineShape.points = points
        let polyline = Polyline(["shape": polylineShape as PathShape])
        polyline.name = "radarPolyline"

        var polygonShape = PolygonShape()
        polygonShape.points = points
        let polygon = Polygon(["shape": polygonShape as PathShape])
        polygon.name = "radarPolygon"

        // ENTRANCE points-grow (faithful upstream `getInitialPoints`): seed the live shape with the ring
        //   collapsed onto the radar center, then initProps the `points` back out to the real vertex ring.
        //   Passing `[[Double]]` under the "shape" sub-bag drives the keyed points animator (a full shape
        //   struct would snap). When animation is off, initProps snaps straight to the final ring.
        let finalPoints: [[Double]] = points.map { [$0.x, $0.y] }
        let collapsedPoints: [[Double]] = points.map { _ in [radarCx, radarCy] }
        for shapeEl in [polyline, polygon] {
            _ = shapeEl.attr(["shape": ["points": collapsedPoints] as [String: Any]])
            initProps(shapeEl, ["shape": ["points": finalPoints] as [String: Any]], seriesModel, idx)
        }

        // itemGroup.add(polyline); itemGroup.add(polygon); itemGroup.add(symbolGroup);  (child order matters)
        _ = itemGroup.add(polyline)
        _ = itemGroup.add(polygon)
        _ = itemGroup.add(symbolGroup)

        // --- symbols: one per vertex (skip the closing duplicate) ---------------------------------
        // Subtle upstream ordering: polygon/polyline initProps above uses setToFinal, then
        // updateSymbols receives `polyline.shape.points`. Those live points are already FINAL,
        // not the collapsed seed, so radar vertex symbols are full-size at their final positions
        // from t=0 while only the line/area grows outward. Pass final points as both old/new.
        updateSymbols(points, points, symbolGroup, data, seriesModel, idx, true)

        return itemGroup
    }

    // upstream diff `.update`: reuse the retained itemGroup — `updateProps` the polyline/polygon shape.points
    //   to the new vertex ring, and rebuild the vertex symbols. Styling is (re)applied by the post-diff
    //   `eachItemGraphicEl` pass.
    private func updateRadarItem(
        _ itemGroup: Group, _ data: SeriesData, _ seriesModel: RadarSeriesModel, _ idx: Int
    ) {
        // const target = { shape: { points: data.getItemLayout(newIdx) } };  if (!target.shape.points) return;
        guard let points = radarPointsFromLayout(data.getItemLayout(idx)), points.count > 0 else {
            return
        }
        guard let polyline = itemGroup.childAt(0) as? Polyline,
              let polygon = itemGroup.childAt(1) as? Polygon,
              let symbolGroup = itemGroup.childAt(2) as? Group else {
            return
        }
        // Capture before updateProps: its setToFinal contract stamps the final points immediately.
        let oldSymbolPoints = (polyline.shape as? PolylineShape)?.points

        // upstream: saveOldStyle(polygon); saveOldStyle(polyline); — snapshot the pre-restyle style so the
        //   post-diff styling pass's `useStyle` can tween a color change through the style transition.
        saveOldStyle(polygon)
        saveOldStyle(polyline)

        // MORPH the shape points. Target as `[[Double]]` — the shape the Animator's 2D-array interpolation
        //   consumes; a `[VectorArray]` target is not recognised and SNAPS (schedules 0 animators) instead.
        let finalPoints: [[Double]] = points.map { [$0.x, $0.y] }
        updateProps(polyline, ["shape": ["points": finalPoints] as [String: Any]], seriesModel, idx)
        updateProps(polygon, ["shape": ["points": finalPoints] as [String: Any]], seriesModel, idx)

        // Vertex symbols: upstream deliberately rerenders them all, placing each fresh local 2×2 symbol
        // at the old vertex and tweening its element x/y to the new vertex. This is also the entrance
        // contract: symbols move with the polygon from the radar center; they do not scale in at their
        // final coordinates.
        updateSymbols(oldSymbolPoints ?? [], points, symbolGroup, data, seriesModel, idx, false)
    }

    // Line/area half of the `eachItemGraphicEl` styling pass (color, lineStyle, areaStyle,
    //   emphasis/blur/select state styles, polygon.ignore).
    private func applyRadarItemStyles(
        _ polyline: Polyline, _ polygon: Polygon, _ itemModel: Model, _ color: Any?, _ decal: Any?
    ) {
        // polyline.useStyle(zrUtil.defaults(
        //     itemModel.getModel('lineStyle').getLineStyle(), { fill: 'none', stroke: color }));
        var lineStyleDict = itemModel.getModel("lineStyle").getLineStyle()
        if lineStyleDict["stroke"] == nil, let color = color { lineStyleDict["stroke"] = color }
        var polylineStyle = barStyleFromDict(lineStyleDict)
        polylineStyle.fill = nil   // upstream default `fill: 'none'`
        polyline.useStyle(polylineStyle)
        // The Polyline vertices close into a pentagon; `useStyle` runs `createStyle` which lays the style
        // over DEFAULT_PATH_STYLE (fill '#000') via `extendPathStyle`, and that helper SKIPS a nil `fill`
        // — so the intended `fill: 'none'` is dropped and the outline fills solid black UNDER the area
        // polygon. Clear it directly to bypass the merge.
        polyline.pathStyle.fill = nil

        // setStatesStylesFromModel(polyline, itemModel, 'lineStyle');
        // setStatesStylesFromModel(polygon, itemModel, 'areaStyle');
        states.setStatesStylesFromModel(polyline, itemModel, "lineStyle")
        states.setStatesStylesFromModel(polygon, itemModel, "areaStyle")

        // const areaStyleModel = itemModel.getModel('areaStyle');
        // const polygonIgnore = areaStyleModel.isEmpty() && areaStyleModel.parentModel.isEmpty();
        let areaStyleModel = itemModel.getModel("areaStyle")
        let polygonIgnore = areaStyleModel.isEmpty() && (areaStyleModel.parentModel?.isEmpty() ?? true)
        polygon.ignore = polygonIgnore

        // upstream per-state loop (RadarView.ts:209-217), polygon-ignore half: a state whose areaStyle is
        //   empty stays ignored, but ONLY when the normal state is ignored too ("Won't be ignore if normal
        //   state is not ignore"). The polyline/polygon per-state STYLE halves (lines 214-217) are already
        //   applied by setStatesStylesFromModel above; the per-state symbol itemStyle clone (lines 218-221)
        //   is applied in styleRadarSymbols.
        for stateName in states.SPECIAL_STATES {
            let stateModel = itemModel.getModel([stateName, "areaStyle"])
            let stateIgnore = stateModel.isEmpty() && (stateModel.parentModel?.isEmpty() ?? true)
            polygon.ensureState(stateName).ignore = stateIgnore && polygonIgnore
        }

        // polygon.useStyle(zrUtil.defaults(
        //     itemModel.getModel('areaStyle').getAreaStyle(),
        //     { fill: color, opacity: 0.7, decal: itemStyle.decal }));
        var areaStyleDict = areaStyleModel.getAreaStyle()
        if areaStyleDict["fill"] == nil, let color = color { areaStyleDict["fill"] = color }
        if areaStyleDict["opacity"] == nil { areaStyleDict["opacity"] = 0.7 }
        if areaStyleDict["decal"] == nil, let decal = decal { areaStyleDict["decal"] = decal }
        polygon.useStyle(barStyleFromDict(areaStyleDict))
        // Same guard: when the area has no explicit fill (and no series color), don't let the
        // default black survive the createStyle merge.
        if areaStyleDict["fill"] == nil { polygon.pathStyle.fill = nil }
    }

    // upstream `createSymbol(data, idx)` of `render`.
    private func createSymbol(_ data: SeriesData, _ idx: Int) -> Displayable? {
        let symbolType = (data.getItemVisual(idx, "symbol") as? String) ?? "circle"
        if symbolType == "none" {
            return nil
        }
        let symbolSize = symbol.normalizeSymbolSize(data.getItemVisual(idx, "symbolSize") ?? 0.0)
        // A `Path`, or a `ZRImage` for an `image://` symbol. Its style is set by `styleRadarSymbols`.
        guard let symbolPath = symbol.createSymbol(symbolType, -1, -1, 2, 2) as? Displayable else { return nil }
        let symbolRotate = number.optionNumber(data.getItemVisual(idx, "symbolRotate")) ?? 0
        symbolPath.name = "vertex"
        symbolPath.z2 = 100
        symbolPath.scaleX = symbolSize.0 / 2
        symbolPath.scaleY = symbolSize.1 / 2
        symbolPath.rotation = symbolRotate * Double.pi / 180
        return symbolPath
    }

    // upstream `updateSymbols(oldPoints, newPoints, symbolGroup, data, idx, isInit?)` of `render`.
    private func updateSymbols(
        _ oldPoints: [VectorArray], _ newPoints: [VectorArray], _ symbolGroup: Group,
        _ data: SeriesData, _ seriesModel: SeriesModel, _ idx: Int, _ isInit: Bool
    ) {
        // Simply rerender all
        _ = symbolGroup.removeAll()
        for i in 0..<Swift.max(newPoints.count - 1, 0) {
            guard let symbolPath = createSymbol(data, idx) else { continue }
            if i < oldPoints.count {
                symbolPath.x = oldPoints[i].x
                symbolPath.y = oldPoints[i].y
                let target = ["x": newPoints[i].x, "y": newPoints[i].y]
                if isInit {
                    initProps(symbolPath, target, seriesModel, idx)
                }
                else {
                    updateProps(symbolPath, target, seriesModel, idx)
                }
            }
            else {
                symbolPath.x = newPoints[i].x
                symbolPath.y = newPoints[i].y
            }
            _ = symbolGroup.add(symbolPath)
        }
    }

    // upstream `eachItemGraphicEl` styling loop, symbol half (RadarView.ts:235-265): for each vertex symbol
    //   apply the full itemStyle + palette color + strokeNoScale, the per-state itemStyle clone, and the
    //   value label. The symbols are stored untagged in `symbolGroup` in vertex order, so the enumeration
    //   index IS upstream's `symbolPath.__dimIdx` (the vertex→dimension index for the label value lookup).
    //   An `image://` symbol (the `symbolPath instanceof ZRImage` branch, upstream lines 236-244) keeps its
    //   own image style fields (image/x/y/width/height) and only takes the itemStyle on top — no setColor /
    //   strokeNoScale (a ZRImage has neither fill nor stroke).
    private func styleRadarSymbols(
        _ symbolGroup: Group, _ itemModel: Model, _ data: SeriesData, _ idx: Int,
        _ itemStyle: [String: Any]?, _ color: Any?
    ) {
        let paint = zrPaintFromStyleValue(color)
        // Int-boxed `opacity: 0` must survive (a bare `as? Double` returns nil and drops it).
        let opacity = number.optionNumber(itemStyle?["opacity"])
        for (i, child) in symbolGroup.childrenRef().enumerated() {
            guard let symbolPath = child as? Displayable else { continue }

            if let imageEl = symbolPath as? ZRenderKit.ZRImage {
                // upstream: const pathStyle = symbolPath.style;
                //   symbolPath.useStyle(zrUtil.extend({ image: pathStyle.image, x: pathStyle.x,
                //     y: pathStyle.y, width: pathStyle.width, height: pathStyle.height }, itemStyle));
                imageEl.useStyle(symbolImageStyleFromDict(imageEl.imageStyle, itemStyle))
            }
            else if let symbolPath = symbolPath as? Path {
                // symbolPath.useStyle(itemStyle); symbolPath.setColor(color); symbolPath.style.strokeNoScale = true;
                if let itemStyle = itemStyle {
                    symbolPath.useStyle(barStyleFromDict(itemStyle))
                }
                if let paint = paint, let ec = symbolPath as? ECSymbol {
                    ec.setColor(paint, nil)
                }
                symbolPath.pathStyle.strokeNoScale = true
            }

            // upstream lines 218-221: symbolPath.ensureState(stateName).style = zrUtil.clone(itemStateStyle).
            //   Swift style dicts are value types, so the assignment already copies.
            for stateName in states.SPECIAL_STATES {
                let itemStateStyle = itemModel.getModel([stateName, "itemStyle"]).getItemStyle()
                symbolPath.ensureState(stateName).style = itemStateStyle
            }

            // let defaultText = data.getStore().get(data.getDimensionIndex(symbolPath.__dimIdx), idx);
            //   (defaultText == null || isNaN(defaultText)) && (defaultText = '');
            let dimIndex = data.getDimensionIndex(Double(i))
            let defaultText = radarDefaultText(data.getStore().get(dimIndex, idx))

            // setLabelStyle(symbolPath, getLabelStatesModels(itemModel), { labelFetcher, labelDataIndex,
            //   labelDimIndex, defaultText, inheritColor, defaultOpacity });
            var opt = SetLabelStyleOpt()
            // `SetLabelStyleOpt.labelFetcher` is typed `LabelFetcher?` (labelStyle.swift); downcast to the
            //   protocol, not to `DataFormatMixin` — a closure-backed fetcher would otherwise be dropped.
            opt.labelFetcher = data.hostModel as? LabelFetcher
            opt.labelDataIndex = Double(idx)
            opt.labelDimIndex = Double(i)
            opt.defaultText = defaultText
            opt.inheritColor = color
            opt.defaultOpacity = opacity
            labelStyle.setLabelStyle(symbolPath, labelStyle.getLabelStatesModels(itemModel), opt)
        }
    }

    // upstream: remove() { this.group.removeAll(); this._data = null; }
    open override func remove(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        self.group.removeAll()
        self._data = nil
    }
}

// export default RadarView;  -> `open class RadarView` above.

// ---- helpers (not upstream functions) --------------------------------------------------------------

// `data.getItemLayout(idx)` stores the radarLayout point ring — an array of `[x, y]` vertices (stored as
//   `[VectorArray]`, `[[Double]]`, or `[[Any]]`). Coerce to `[VectorArray]`. Returns nil when there is no
//   layout (upstream `!points`).
private func radarPointsFromLayout(_ v: Any?) -> [VectorArray]? {
    if let pts = v as? [VectorArray] { return pts }
    if let arr = v as? [[Double]] {
        return arr.map { VectorArray($0.count > 0 ? $0[0] : 0, $0.count > 1 ? $0[1] : 0) }
    }
    if let arr = v as? [Any] {
        var out: [VectorArray] = []
        out.reserveCapacity(arr.count)
        for e in arr {
            guard let p = radarNumberArray(e), p.count >= 2 else { return nil }
            out.append(VectorArray(p[0], p[1]))
        }
        return out
    }
    return nil
}

// Coerce a dynamic `[x, y]`-ish array (stored as `[Double]`, `[Any]`, or `[NSNumber]`) to `[Double]`.
private func radarNumberArray(_ v: Any?) -> [Double]? {
    if let d = v as? [Double] { return d }
    if let p = v as? VectorArray { return [p.x, p.y] }
    if let arr = v as? [Any] { return arr.map { number.numberOrNaN($0) } }
    return nil
}

// upstream: `(defaultText == null || isNaN(defaultText)) && (defaultText = '')` then `defaultText as string`.
//   Stringify a store value for the vertex label; a null / NaN value becomes the empty string.
private func radarDefaultText(_ v: Any?) -> String {
    if let d = number.optionNumber(v) { return d.isNaN ? "" : number.jsNumberString(d) }
    return (v as? String) ?? ""
}
