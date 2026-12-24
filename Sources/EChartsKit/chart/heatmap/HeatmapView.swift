// Ported (STATIC SUBSET) from echarts/src/chart/heatmap/HeatmapView.ts — keep in sync with upstream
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
//   import * as graphic from '../../util/graphic';                    -> `Rect` is the ZRenderKit shape.
//   import { toggleHoverEmphasis } from '../../util/states';          -> `util/states` (util/states.swift);
//   import HeatmapLayer from './HeatmapLayer';                        -> HeatmapBlurLayer.swift (sibling).
//   import * as zrUtil from 'zrender/src/core/util';                 -> stdlib / `util` (ZRenderKit).
//   import ChartView from '../../view/Chart';                        -> `ChartView` (view/Chart.swift).
//   import HeatmapSeriesModel, { HeatmapDataItemOption } from './HeatmapSeries';  -> `HeatmapSeriesModel` (sibling).
//   import type GlobalModel from '../../model/Global';               -> `GlobalModel`.
//   import type ExtensionAPI from '../../core/ExtensionAPI';         -> `ExtensionAPI`.
//   import type VisualMapModel from '../../component/visualMap/VisualMapModel';  -> `VisualMapModel`.
//   import type PiecewiseModel / ContinuousModel;                    -> component/visualMap/{PiecewiseModel,ContinuousModel}.swift.
//   import { GeoLikeCoordSys, isCoordinateSystemType, isGeoLikeCoordSys } from '../../coord/CoordinateSystem';
//     -> `as? Cartesian2D` / `is Geo` casts.
//   import { StageHandlerProgressParams, Dictionary, OptionDataValue } from '../../util/types';  -> util/types.swift.
//   import type Cartesian2D from '../../coord/cartesian/Cartesian2D'; -> `Cartesian2D`.
//   import type Calendar from '../../coord/calendar/Calendar';        -> coord/calendar/Calendar.swift.
//   import { setLabelStyle, getLabelStatesModels } from '../../label/labelStyle';
//     -> `labelStyle.setLabelStyle` / `labelStyle.getLabelStatesModels` (label/labelStyle.swift).
//   import type Element from 'zrender/src/Element';                   -> `Element` (ZRenderKit).
//   import type Matrix from '../../coord/matrix/Matrix';              -> coord/matrix/Matrix.swift.
//   import { calcBandWidth } from '../../coord/axisBand';             -> `calcBandWidth` (coord/axisBand.swift).
//   import { getIncrementalId } from '../../util/model';              -> `model.getIncrementalId` (util/modelUtil.swift).

// upstream: function getIsInContinuousRange(dataExtent, range) { ... }
//   Returns a predicate over a NORMALIZED value (0..1): true iff it lands inside the visualMap
//   `range` mapped into normalized space. Feeds `_renderOnGeo` (the blurred HeatmapLayer).
private func getIsInContinuousRange(_ dataExtent: [Double], _ rangeIn: [Double]) -> (Double) -> Bool {
    let dataSpan = dataExtent[1] - dataExtent[0]
    // range = [(range[0]-dataExtent[0])/dataSpan, (range[1]-dataExtent[0])/dataSpan];
    let r0 = (rangeIn[0] - dataExtent[0]) / dataSpan
    let r1 = (rangeIn[1] - dataExtent[0]) / dataSpan
    // return function (val) { return val >= range[0] && val <= range[1]; };
    return { val in val >= r0 && val <= r1 }
}

// upstream: function getIsInPiecewiseRange(dataExtent, pieceList, selected) { ... }
//   `pieceList` is each piece's `[lo, hi]` interval; `selected` is a per-piece-index selected flag.
//   The upstream `lastIndex` scan optimization is dropped (a plain scan is result-identical).
private func getIsInPiecewiseRange(
    _ dataExtent: [Double], _ pieceList: [[Double]], _ selected: [Bool]
) -> (Double) -> Bool {
    let dataSpan = dataExtent[1] - dataExtent[0]
    // pieceList = map(pieceList, piece => ({ interval: [(lo-e0)/span, (hi-e0)/span] }));
    let normed = pieceList.map { p -> [Double] in
        [(p[0] - dataExtent[0]) / dataSpan, (p[1] - dataExtent[0]) / dataSpan]
    }
    let len = normed.count
    return { val in
        for i in 0..<len {
            let interval = normed[i]
            if interval[0] <= val && val <= interval[1] {
                return i < selected.count ? selected[i] : true
            }
        }
        return false
    }
}

// upstream: class HeatmapView extends ChartView { static readonly type = 'heatmap'; type = HeatmapView.type; ... }
open class HeatmapView: ChartView {

    // upstream: static readonly type = 'heatmap';  /  readonly type = HeatmapView.type;
    //   The base `ChartView.type` is a settable stored `var` (default "chart"), so it is assigned in
    //   `init` (can't override a read-write stored property with a read-only computed one) — same as
    //   ScatterView.
    public static let type = "heatmap"

    public override init() {
        super.init()
        self.type = HeatmapView.type
    }

    // upstream: private _hmLayer: HeatmapLayer;
    //   The canvas-blur layer used by the geo path (`_renderOnGeo`) — ported as `HeatmapLayer`
    //   (chart/heatmap/HeatmapBlurLayer.swift). Cached across renders like upstream.
    private var _hmLayer: HeatmapLayer?

    // upstream: private _progressiveEls: Element[];
    private var _progressiveEls: [Element]?

    // Persistent per-cell rects for the CARTESIAN grid morph path (L5 transition fidelity). Keyed by
    //   DATA index. On a merge-mode setOption value change that keeps the same cell count, the existing
    //   cell Rect is REUSED and its fill (and geometry, if the grid resized) is `updateProps`-morphed to
    //   the new visualMap color instead of `group.removeAll()`-rebuilding and snapping. `_prevCellCount`
    //   (the DATA count of the previous cartesian render) gates morph-vs-rebuild; a cell-count change (or
    //   a first render / incremental render / a non-cartesian branch) rebuilds fresh and resets these.
    private var _cellRects: [Int: Rect] = [:]
    private var _prevCellCount: Int = -1

    // Drop the persistent cartesian cell state — called when a non-cartesian branch (calendar/geo) or an
    //   incremental render wipes the group, so a later cartesian render can't reuse detached rects.
    private func _resetCellState() {
        self._cellRects = [:]
        self._prevCellCount = -1
    }

    // upstream: render(seriesModel, ecModel, api) { ... }
    open override func render(
        _ seriesModel: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        // upstream typed `seriesModel: HeatmapSeriesModel`; the base override is typed `SeriesModel`.
        let seriesModel = seriesModel as! HeatmapSeriesModel

        // let visualMapOfThisSeries;
        // ecModel.eachComponent('visualMap', function (visualMap) {
        //     visualMap.eachTargetSeries(function (targetSeries) {
        //         if (targetSeries === seriesModel) { visualMapOfThisSeries = visualMap; }
        //     });
        // });
        var visualMapOfThisSeries: VisualMapModel? = nil
        ecModel.eachComponent("visualMap") { (componentModel: ComponentModel, _ idx: Double) in
            guard let visualMap = componentModel as? VisualMapModel else { return }
            visualMap.eachTargetSeries { targetSeries in
                if targetSeries === seriesModel {
                    visualMapOfThisSeries = visualMap
                }
            }
        }

        // if (__DEV__) { if (!visualMapOfThisSeries) { throw new Error('Heatmap must use with visualMap'); } }
        if __DEV__ {
            if visualMapOfThisSeries == nil {
                // Go on as the production build of upstream does: the cells get the color of the series.
                log.error("Heatmap must use with visualMap", true)
            }
        }

        // Clear previously rendered progressive elements.
        self._progressiveEls = nil

        // const coordSys = seriesModel.coordinateSystem;
        // if (coordSys.type === 'cartesian2d' || 'calendar' || 'matrix') { this._renderOnGridLike(...); }
        // else if (isGeoLikeCoordSys(coordSys)) { this._renderOnGeo(...); }
        let coordSys = seriesModel.coordinateSystem
        if coordSys is Cartesian2D {
            // `_renderOnGridLike` empties the group itself on this path, unless it can reuse
            //   the cells of the last render.
            self._renderOnGridLike(seriesModel, api, 0, seriesModel.getData().count(), false)
            return
        }

        _ = self.group.removeAll()
        self._resetCellState()
        if coordSys is Calendar || coordSys is Matrix {
            self._renderOnGridLike(seriesModel, api, 0, seriesModel.getData().count(), false)
        }
        else if let geo = coordSys as? Geo, let visualMapOfThisSeries = visualMapOfThisSeries {
            self._renderOnGeo(geo, seriesModel, visualMapOfThisSeries, api)
        }
    }

    // upstream: incrementalPrepareRender(seriesModel, ecModel, api) { this.group.removeAll(); }
    open override func incrementalPrepareRender(
        _ seriesModel: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        _ = self.group.removeAll()
        // Incremental mode appends rects untracked; drop the morph state so a later full render rebuilds.
        self._resetCellState()
    }

    // upstream: incrementalRender(params, seriesModel, ecModel, api) { ... }
    open override func incrementalRender(
        _ params: StageHandlerProgressParams, _ seriesModel: SeriesModel, _ ecModel: GlobalModel,
        _ api: ExtensionAPI, _ payload: Payload
    ) {
        let seriesModel = seriesModel as! HeatmapSeriesModel
        // const coordSys = seriesModel.coordinateSystem;
        // if (coordSys) { if (isGeoLikeCoordSys) { this.render(...); } else { ...; this._renderOnGridLike(...); } }
        guard let coordSys = seriesModel.coordinateSystem else { return }
        // geo does not support incremental rendering?
        if coordSys is Geo {
            self.render(seriesModel, ecModel, api, payload)
        }
        else {
            self._progressiveEls = []
            // params.start/.end are `Double` (TaskProgressParams); the grid loop indexes `Int`.
            self._renderOnGridLike(seriesModel, api, Int(params.start), Int(params.end), true)
        }
    }

    open override func eachRendered(_ cb: (_ el: Element) -> Bool) {
        traverseElements(self._progressiveEls ?? [self.group], cb)
    }

    // upstream: _renderOnGridLike(seriesModel, api, start, end, useIncremental?) { ... }
    func _renderOnGridLike(
        _ seriesModel: HeatmapSeriesModel,
        _ api: ExtensionAPI,
        _ start: Int,
        _ end: Int,
        _ useIncremental: Bool
    ) {
        // const coordSys = seriesModel.coordinateSystem as Cartesian2D | Calendar | Matrix;
        // const isCartesian2d = isCoordinateSystemType<Cartesian2D>(coordSys, 'cartesian2d');
        // const isMatrix = isCoordinateSystemType<Matrix>(coordSys, 'matrix');
        let cartesian = seriesModel.coordinateSystem as? Cartesian2D
        let matrix = seriesModel.coordinateSystem as? Matrix
        let calendar = seriesModel.coordinateSystem as? Calendar
        // let width; let height; let xAxisExtent; let yAxisExtent;
        var width = Double.nan
        var height = Double.nan
        var xAxisExtent: [Double] = [Double.nan, Double.nan]
        var yAxisExtent: [Double] = [Double.nan, Double.nan]

        if let cartesian = cartesian {
            // const xAxis = coordSys.getAxis('x'); const yAxis = coordSys.getAxis('y');
            guard let xAxis = cartesian.getAxis("x"), let yAxis = cartesian.getAxis("y") else { return }

            // upstream throws in the development build. Its production build goes on; without a band the cells
            //   get no geometry, so the series is left out here, see PORTING.md §15.
            if !(xAxis.type == "category" && yAxis.type == "category") {
                if __DEV__ {
                    log.error("Heatmap on cartesian must have two category axes")
                }
                _ = self.group.removeAll()
                self._resetCellState()
                return
            }
            if __DEV__ {
                if !(xAxis.onBand && yAxis.onBand) {
                    log.error("Heatmap on cartesian must have two axes with boundaryGap true")
                }
            }

            // add 0.5px to avoid the gaps
            // width = calcBandWidth(xAxis).w + .5;  height = calcBandWidth(yAxis).w + .5;
            width = calcBandWidth(xAxis).w + 0.5
            height = calcBandWidth(yAxis).w + 0.5
            // xAxisExtent = xAxis.scale.getExtent();  yAxisExtent = yAxis.scale.getExtent();
            xAxisExtent = xAxis.scale.getExtent()
            yAxisExtent = yAxis.scale.getExtent()
        }

        let group = self.group
        let data = seriesModel.getData()

        // upstream creates every cell again. Here a full render on a cartesian keeps the rects
        //   of the last one when the number of items is the same (a merge that only changes values), so
        //   that the colour, and the geometry after a resize, change with the update animation.
        let canMorph = cartesian != nil && !useIncremental
            && !self._cellRects.isEmpty && self._prevCellCount == data.count()
        if cartesian != nil && !useIncremental && !canMorph {
            _ = group.removeAll()
            self._cellRects = [:]
        }

        // The kept rects are animated only if the series is.
        let animatesKeptCells = canMorph && seriesModel.isAnimationEnabled() == true

        var emphasisStyle = seriesModel.getModel(["emphasis", "itemStyle"]).getItemStyle()
        var blurStyle = seriesModel.getModel(["blur", "itemStyle"]).getItemStyle()
        var selectStyle = seriesModel.getModel(["select", "itemStyle"]).getItemStyle()
        // let borderRadius = seriesModel.get(['itemStyle', 'borderRadius']);
        var borderRadius = seriesModel.get(["itemStyle", "borderRadius"])
        // let labelStatesModels = getLabelStatesModels(seriesModel);
        var labelStatesModels = labelStyle.getLabelStatesModels(seriesModel)
        // const emphasisModel = seriesModel.getModel('emphasis');
        let emphasisModel = seriesModel.getModel(["emphasis"])
        var focus: InnerFocus? = emphasisModel.get("focus")
        var blurScope = (emphasisModel.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
        var emphasisDisabled = number.jsTruthy(emphasisModel.get("disabled"))

        // const dataDims = (isCartesian2d || isMatrix) ? [mapDimension('x'), mapDimension('y'), mapDimension('value')]
        //     : [mapDimension('time'), mapDimension('value')];
        // The dimensions come from the data: without data, or with too short items, some are missing. A
        //   missing dimension reads as `undefined`, as in upstream.
        let dataDims: [DimensionName?] = (cartesian != nil || matrix != nil)
            ? [
                data.mapDimension("x"),
                data.mapDimension("y"),
                data.mapDimension("value")
            ]
            : [
                data.mapDimension("time"),
                data.mapDimension("value")
            ]
        func getValue(_ dimIdx: Int, _ idx: Int) -> Any? {
            return dataDims[dimIdx].flatMap { data.get($0, idx) }
        }
        // The three values of a cell on a cartesian are read as numbers.
        let store = data.getStore()
        let dimIndices = cartesian != nil ? dataDims.map { $0.map { data.getDimensionIndex($0) } ?? -1 } : []
        let numericDataToPoint = cartesian?.makeNumericDataToPoint()

        // A reused group has other cells than before.
        var cellsChanged = false
        // for (let idx = start; idx < end; idx++) { ... }
        for idx in stride(from: start, to: end, by: 1) {
            // const style = data.getItemVisual(idx, 'style');
            // note (language diff): the item visual 'style' is a `[String: Any]` bag; `barStyleFromDict`
            //   turns it into the typed style of a path.
            let style = barStyleFromDict(data.getItemVisual(idx, "style"))
            let shape: RectLike
            let z2: Double

            if let numericDataToPoint = numericDataToPoint {
                let dataDimX = store.getNumeric(dimIndices[0], idx)
                let dataDimY = store.getNumeric(dimIndices[1], idx)

                // Ignore empty data and out of extent data
                if store.getNumeric(dimIndices[2], idx).isNaN
                    || dataDimX.isNaN
                    || dataDimY.isNaN
                    || dataDimX < xAxisExtent[0]
                    || dataDimX > xAxisExtent[1]
                    || dataDimY < yAxisExtent[0]
                    || dataDimY > yAxisExtent[1] {
                    // A reused cell that has no value any more goes away.
                    if canMorph, self._cellRects.removeValue(forKey: idx) != nil { cellsChanged = true }
                    continue
                }

                // const point = coordSys.dataToPoint([dataDimX, dataDimY]);
                let point = numericDataToPoint(VectorArray(dataDimX, dataDimY))
                shape = BoundingRect(point[0] - width / 2, point[1] - height / 2, width, height)
                z2 = 0
            }
            else if let matrix = matrix {
                // const shape = coordSys.dataToLayout([data.get(dataDims[0], idx), data.get(dataDims[1], idx)]).rect;
                // if (zrUtil.eqNaN(shape.x)) { continue; }
                guard let rect = matrix.dataToLayout([getValue(0, idx) as Any, getValue(1, idx) as Any]).rect,
                      !rect.x.isNaN, !rect.y.isNaN else {
                    continue
                }
                shape = rect
                z2 = 1
            }
            else if let calendar = calendar { // Calendar
                // Ignore empty data
                if number.numberOrNaN(getValue(1, idx)).isNaN {
                    continue
                }
                // const layout = coordSys.dataToLayout([data.get(dataDims[0], idx)]);
                // const shape = layout.contentRect || layout.rect;
                // The result type and `nil as Bool?` select the overload that takes a date.
                let layout: CoordinateSystemDataLayout =
                    calendar.dataToLayout(getValue(0, idx) as OptionDataValueDate?, nil as Bool?)
                guard let rect = layout.contentRect ?? layout.rect,
                      !rect.x.isNaN, !rect.y.isNaN else {
                    continue
                }
                shape = rect
                z2 = 1
            }
            else {
                return
            }

            // Optimization for large dataset
            if data.hasItemOption {
                let itemModel = data.getItemModel(idx)
                let emphasisModel = itemModel.getModel("emphasis")
                emphasisStyle = emphasisModel.getModel("itemStyle").getItemStyle()
                blurStyle = itemModel.getModel(["blur", "itemStyle"]).getItemStyle()
                selectStyle = itemModel.getModel(["select", "itemStyle"]).getItemStyle()

                // Each item value struct in the data would be firstly
                // {
                //     itemStyle: { borderRadius: [30, 30] },
                //     value: [2022, 02, 22]
                // }
                borderRadius = itemModel.get(["itemStyle", "borderRadius"])

                focus = emphasisModel.get("focus")
                blurScope = (emphasisModel.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
                emphasisDisabled = number.jsTruthy(emphasisModel.get("disabled"))

                labelStatesModels = labelStyle.getLabelStatesModels(itemModel)
            }

            // rect.shape.r = borderRadius;
            let r = borderRadius == nil ? nil : barRectRadiusFromOption(borderRadius)

            var rectShape = RectShape()
            rectShape.x = shape.x
            rectShape.y = shape.y
            rectShape.width = shape.width
            rectShape.height = shape.height
            rectShape.r = r

            let rect: Rect
            if canMorph, !animatesKeptCells, let old = self._cellRects[idx] {
                // What `updateProps` below does without an animation.
                rect = old
                states.resetKeptElement(rect)
                rect.stopAnimation()
                rect.useStyle(style)
                rect.setShape(rectShape)
            }
            else if canMorph, let old = self._cellRects[idx] {
                rect = old
                states.resetKeptElement(rect)
                // Everything that is not animated takes its new value now; a colour, opacity and geometry
                //   start from the current one.
                var instantStyle = style
                var styleProps: [String: Any] = ["opacity": style.opacity ?? 1]
                instantStyle.opacity = rect.pathStyle?.opacity
                // The animator takes a colour as a string.
                if case let .string(fill)? = style.fill {
                    instantStyle.fill = rect.pathStyle?.fill
                    styleProps["fill"] = fill
                }
                rect.useStyle(instantStyle)
                if var rectShape = rect.shape as? RectShape {
                    rectShape.r = r
                    _ = rect.setShape(rectShape)
                }

                updateProps(
                    rect,
                    [
                        "shape": [
                            "x": shape.x, "y": shape.y, "width": shape.width, "height": shape.height
                        ] as [String: Any],
                        "style": styleProps
                    ],
                    seriesModel, idx
                )
            }
            else {
                // rect = new graphic.Rect({ z2, shape, style });
                rect = Rect(["shape": rectShape as PathShape])
                rect.z2 = z2
                rect.useStyle(style)
                // Name the cell 'item' (as PieView/BarView/FunnelView do; upstream leaves it unset).
                rect.name = "item"
            }

            // Swift-only: a function, so that the text is not made when no state shows the label.
            let defaultText: DefaultTextFn = { _, _, _ in
                // const rawValue = seriesModel.getRawValue(idx) as OptionDataValue[];
                // if (rawValue && rawValue[2] != null) { defaultText = rawValue[2] + ''; }
                if let rawValue = seriesModel.getRawValue(Double(idx)) as? [Any],
                   rawValue.count > 2,
                   let text = format._strOrNil(rawValue[2]) {
                    return text
                }
                return "-"
            }

            var labelOpt = SetLabelStyleOpt()
            labelOpt.labelFetcher = seriesModel
            labelOpt.labelDataIndex = Double(idx)
            labelOpt.defaultOpacity = style.opacity
            labelOpt.defaultText = defaultText
            labelStyle.setLabelStyle(rect, labelStatesModels, labelOpt)

            rect.ensureState("emphasis").style = emphasisStyle
            rect.ensureState("blur").style = blurStyle
            rect.ensureState("select").style = selectStyle

            states.toggleHoverEmphasis(rect, focus, blurScope, emphasisDisabled)

            // rect.incremental = getIncrementalId(seriesModel, useIncremental);
            // `useIncremental` is `undefined` in a full render upstream, and `nil` stands for it.
            rect.incremental = model.getIncrementalId(seriesModel, useIncremental ? true : nil)
            // PENDING
            if useIncremental {
                // Rect must use hover layer if it's incremental.
                rect.ensureState("emphasis").hoverLayer = 2   // graphic.HOVER_LAYER_FOR_INCREMENTAL
            }

            if canMorph {
                if rect.parent == nil { cellsChanged = true }
            }
            else {
                _ = group.add(rect)
            }
            if cartesian != nil && !useIncremental {
                self._cellRects[idx] = rect
            }
            // data.setItemGraphicEl(idx, rect);
            data.setItemGraphicEl(idx, rect)

            // if (this._progressiveEls) { this._progressiveEls.push(rect); }
            if self._progressiveEls != nil {
                self._progressiveEls!.append(rect)
            }
        }

        if cellsChanged {
            // The cells are in the order of the data. One pass, because `remove` and `addBefore` search the children.
            _ = group.removeAll()
            for idx in stride(from: start, to: end, by: 1) {
                _ = group.add(self._cellRects[idx])
            }
        }
        if cartesian != nil && !useIncremental {
            self._prevCellCount = data.count()
        }
    }

    // upstream: _renderOnGeo(geo, seriesModel, visualMapModel, api) { ... }
    //   The geo/large blurred `HeatmapLayer` path: each datum's [lng,lat,value] is projected to a
    //   viewport pixel, stamped as a radial-alpha blob by `HeatmapLayer`, and the accumulated alpha
    //   is colorized by the visualMap gradient into a `CGImage`, blitted via a single `ZRImage`.
    func _renderOnGeo(
        _ geo: Geo,
        _ seriesModel: HeatmapSeriesModel,
        _ visualMapModel: VisualMapModel,
        _ api: ExtensionAPI
    ) {
        // const inRangeVisuals = visualMapModel.targetVisuals.inRange;
        // const outOfRangeVisuals = visualMapModel.targetVisuals.outOfRange;
        guard let inRangeVisuals = visualMapModel.targetVisuals["inRange"] as? [String: VisualMapping],
              let colorMappingIn = inRangeVisuals["color"] else {
            // Data range must have color visuals — nothing to colorize.
            return
        }
        let outOfRangeVisuals = visualMapModel.targetVisuals["outOfRange"] as? [String: VisualMapping]
        let colorMappingOut = outOfRangeVisuals?["color"]

        let data = seriesModel.getData()

        // const hmLayer = this._hmLayer || (this._hmLayer = new HeatmapLayer());
        let hmLayer = self._hmLayer ?? HeatmapLayer()
        self._hmLayer = hmLayer
        // hmLayer.blurSize/pointSize/minOpacity/maxOpacity = seriesModel.get(...)
        hmLayer.blurSize = number.optionNumber(seriesModel.get("blurSize")) ?? 30
        hmLayer.pointSize = number.optionNumber(seriesModel.get("pointSize")) ?? 20
        hmLayer.minOpacity = number.optionNumber(seriesModel.get("minOpacity")) ?? 0
        hmLayer.maxOpacity = number.optionNumber(seriesModel.get("maxOpacity")) ?? 1

        // const rect = geo.getViewRect().clone(); rect.applyTransform(geo.getRoamTransform());
        let rect = geo.getViewRect().clone()
        let roamTransform = geo.getRoamTransform()
        rect.applyTransform(roamTransform)

        // Clamp on viewport
        let x = Swift.max(rect.x, 0)
        let y = Swift.max(rect.y, 0)
        let x2 = Swift.min(rect.width + rect.x, api.getWidth())
        let y2 = Swift.min(rect.height + rect.y, api.getHeight())
        let width = x2 - x
        let height = y2 - y
        // A canvas of no or an unknown size stays empty.
        guard width > 0, height > 0 else { return }

        // const dims = [mapDimension('lng'), mapDimension('lat'), mapDimension('value')];
        let dims: [Any] = ["lng", "lat", "value"].compactMap { data.mapDimension($0) }
        // No item is long enough to have a place and a value.
        guard dims.count == 3 else { return }

        // const points = data.mapArray(dims, (lng, lat, value) => { const pt = geo.dataToPoint([lng, lat]);
        //   pt[0] -= x; pt[1] -= y; pt.push(value); return pt; });
        let points: [[Double]] = data.mapArray(dims) { args -> Any? in
            let lng = number.numberOrNaN(args.count > 0 ? args[0] : nil)
            let lat = number.numberOrNaN(args.count > 1 ? args[1] : nil)
            let value = number.numberOrNaN(args.count > 2 ? args[2] : nil)
            let pt = geo.dataToPoint([lng, lat] as Any) ?? [0, 0]
            let px = (pt.count > 0 ? pt[0] : 0) - x
            let py = (pt.count > 1 ? pt[1] : 0) - y
            return [px, py, value]
        }.compactMap { $0 as? [Double] }

        // const dataExtent = visualMapModel.getExtent();
        let dataExtent = visualMapModel.getExtent()

        // const isInRange = type === 'visualMap.continuous' ? getIsInContinuousRange(...) : getIsInPiecewiseRange(...);
        let isInRange: (Double) -> Bool
        if visualMapModel.type == "visualMap.continuous", let cm = visualMapModel as? ContinuousModel {
            let range = heatmapCoerceDoubleArray(cm.get("range")) ?? dataExtent
            isInRange = getIsInContinuousRange(dataExtent, range)
        }
        else if let pm = visualMapModel as? PiecewiseModel {
            var pieceIntervals: [[Double]] = []
            var selected: [Bool] = []
            // upstream getIsInPiecewiseRange returns `selected[i]` where `i` is the loop position in the
            //   ORIGINAL pieceList and `selected` is `option.selected` (a Dictionary). A numeric key coerces
            //   to its string form, so upstream keys `option.selected` by the piece's array position. The
            //   port pre-resolves that into a `[Bool]` in piece order (the helper then reads it by index).
            let selectedDict = pm.get("selected") as? [String: Any]
            for (i, piece) in pm.getPieceList().enumerated() {
                let interval = heatmapCoerceDoubleArray(piece["interval"]) ?? [Double.nan, Double.nan]
                pieceIntervals.append(interval)
                let sel = selectedDict?[String(i)]
                selected.append((sel as? Bool) ?? true)
            }
            isInRange = getIsInPiecewiseRange(dataExtent, pieceIntervals, selected)
        }
        else {
            isInRange = { _ in true }
        }

        // hmLayer.update(points, width, height, inRangeVisuals.color.getNormalizer(),
        //   { inRange: ...getColorMapper(), outOfRange: ...getColorMapper() }, isInRange);
        let normalizer = colorMappingIn.getNormalizer()
        let noopMapper: ColorMapper = { _, _, _ in [0.0, 0.0, 0.0, 0.0] as Any }
        let colorFunc: [String: ColorMapper] = [
            "inRange": colorMappingIn.getColorMapper?() ?? noopMapper,
            "outOfRange": colorMappingOut?.getColorMapper?() ?? noopMapper
        ]

        let cgImage = hmLayer.update(
            points,
            Int(width.rounded()),
            Int(height.rounded()),
            { (v: Double) in normalizer(v) },
            colorFunc,
            isInRange
        )
        guard let cgImage = cgImage else {
            // Empty viewport / no colorized output.
            return
        }

        // const img = new graphic.Image({ style: { width, height, x, y, image: hmLayer.canvas }, silent: true });
        var style = ImageStyleProps()
        style.width = width
        style.height = height
        style.x = x
        style.y = y
        style.image = .image(cgImage)
        let img = ZRImage()
        img.useStyle(style)
        img.silent = true
        // this.group.add(img);
        _ = self.group.add(img)
    }
}

// `[Double]` of an option value (visualMap `range` / a piece `interval`); what is not a number is NaN.
private func heatmapCoerceDoubleArray(_ v: Any?) -> [Double]? {
    guard let arr = v as? [Any] else { return nil }
    return arr.map { number.numberOrNaN($0) }
}

// export default HeatmapView;  -> `open class HeatmapView` above.
