// Ported from echarts/src/chart/scatter/ScatterView.ts — keep in sync with upstream.

import Foundation
import ZRenderKit

// upstream imports:
//   import SymbolDraw from '../helper/SymbolDraw';                 -> SymbolDraw (chart/helper/SymbolDraw.swift).
//   import LargeSymbolDraw from '../helper/LargeSymbolDraw';       -> LargeSymbolDraw (chart/helper/LargeSymbolDraw.swift).
//   import pointsLayout from '../../layout/points';                -> `pointsLayout` (layout/points.swift) is run by the driver for the brush selector; this view places its points itself.
//   import ChartView from '../../view/Chart';                      -> ChartView (view/Chart.swift).
//   import { getIncrementalId } from '../../util/model';           -> unused, see the TODO about incrementalRender below.
//   import { createCoordSysClipAreaSimply } from '../helper/createClipPathFromCoordSys';
//       -> createCoordSysClipAreaSimply (chart/helper/createClipPathFromCoordSys.swift).
//   import { ISymbolDraw, SymbolDrawUpdateOpt } from '../helper/baseDraw';  -> SymbolDrawUpdateOpt (chart/helper/SymbolDraw.swift).

// upstream: class ScatterView extends ChartView { static readonly type = 'scatter'; type = ScatterView.type; ... }
open class ScatterView: ChartView {

    // upstream: static readonly type = 'scatter';  /  type = ScatterView.type;
    //   Instance `type` string used as the chart-view factory key. The base `ChartView.type` is a
    //   settable stored `var` (default "chart"), so it is assigned in `init` (can't override a
    //   read-write stored property with a read-only computed one).
    public static let type = "scatter"

    public override init() {
        super.init()
        self.type = ScatterView.type
    }

    // The shared `SymbolDraw` (chart/helper) drives per-point symbols (enter/update/leave diff,
    //   emphasis hover-scale, symbolRotate/offset/keepAspect, symbol labels). The large-mode fast path
    //   (`large: true` past `largeThreshold`) instead routes to `LargeSymbolDraw` (a SINGLE path that
    //   paints every point).
    private var _data: SeriesData?
    private var _symbolDraw: SymbolDraw?
    // upstream: private _largeSymbolDraw: LargeSymbolDraw; private _isLargeDraw: boolean;
    private var _largeSymbolDraw: LargeSymbolDraw?
    private var _isLargeDraw: Bool = false

    // upstream: render(seriesModel, ecModel, api) {
    //     const data = seriesModel.getData();
    //     const symbolDraw = this._updateSymbolDraw(data, seriesModel);
    //     symbolDraw.updateData(data, createSymbolDrawOpt(seriesModel));
    //     this._finished = true;
    // }
    open override func render(
        _ seriesModel: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        let data = seriesModel.getData()
        let store = data.getStore()

        // Per-datum point placement. Upstream `pointsLayout` (layout/points.ts) is generic over the coord
        //   system: it maps `coordSys.dimensions` to data dims and calls `coordSys.dataToPoint(point)`.
        //   Here each branch returns a `(Int) -> [Double]` that yields the [x, y] pixel for datum i.
        // upstream/echarts/src/layout/points.ts:50-56: a STACKED scatter series substitutes the stacked
        //   base/value (or radius/angle, or single) dim with `stackResultDimension` before dataToPoint:
        //   `if (isDimensionStacked(data, dims[i])) dims[i] = stackResultDim;`. Done here via
        //   `pointDimensionIndex` (layout/points.swift), per coord-dim below, so a stacked scatter plots at
        //   its stacked positions.
        let basePointAt: (Int) -> [Double]
        // The jitter base axis (cartesian2d ordinal / singleAxis), captured so the `jitterLayout`
        //   post-pass below can spread overlapping points (upstream chart/scatter/jitterLayout.ts).
        var jitterBaseAxis: Axis?
        if let coord = seriesModel.coordinateSystem as? Cartesian2D {
            let baseAxis = coord.getBaseAxis()
            let valueAxis = coord.getOtherAxis(baseAxis)
            let baseDimIdx = pointDimensionIndex(data, baseAxis.dim)
            let valueDimIdx = pointDimensionIndex(data, valueAxis.dim)
            let isValueAxisH = valueAxis.isHorizontal()
            jitterBaseAxis = baseAxis
            let dataToPoint = coord.makeNumericDataToPoint()
            basePointAt = { i in
                let baseVal = store.getNumeric(baseDimIdx, i)
                let value = store.getNumeric(valueDimIdx, i)
                let point = dataToPoint(isValueAxisH ? VectorArray(value, baseVal) : VectorArray(baseVal, value))
                return [point[0], point[1]]
            }
        }
        else if let coord = seriesModel.coordinateSystem as? Polar {
            // Polar dims are ["radius", "angle"] (polarDimensions); `dataToPoint([radiusVal, angleVal])`
            //   dispatches radius→dataToRadius and angle→dataToAngle in that order. Map the data dims by
            //   the coord dim name (mirrors pointsLayout's `map(coordSys.dimensions, data.mapDimension)`).
            let radiusDimIdx = pointDimensionIndex(data, "radius")
            let angleDimIdx = pointDimensionIndex(data, "angle")
            basePointAt = { i in
                let radiusVal = number.numberOrNaN(store.get(radiusDimIdx, i))
                let angleVal = number.numberOrNaN(store.get(angleDimIdx, i))
                return coord.dataToPoint([radiusVal, angleVal])
            }
        }
        else if let geo = seriesModel.coordinateSystem as? Geo {
            // Geo scatter: each datum is [lng, lat]; project via geo.dataToPoint (projection + view
            //   transform). The geo coord dims are ["lng", "lat"].
            let lngIdx = pointDimensionIndex(data, "lng")
            let latIdx = pointDimensionIndex(data, "lat")
            basePointAt = { i in
                let point = geo.dataToPoint(VectorArray(store.getNumeric(lngIdx, i), store.getNumeric(latIdx, i)), false)
                return point.map { [$0[0], $0[1]] } ?? [Double.nan, Double.nan]
            }
        }
        else if let cal = seriesModel.coordinateSystem as? Calendar {
            // Calendar scatter (pointsLayout generic path): the coord dims are ["time", "value"]; the
            //   'time' dim (the date) locates the day cell. `dataToPoint(date)` returns the cell center;
            //   with the default clamp it returns NaN for dates outside this calendar's `range`, so a
            //   `calendarIndex`-routed series only draws the days that fall in its own panel. Calendar
            //   scatter never jitters (jitterBaseAxis stays nil), so basePointAt passes straight through.
            let timeIdx = pointDimensionIndex(data, "time")
            basePointAt = { i in cal.dataToPoint(store.get(timeIdx, i)) }
        }
        else if let single = seriesModel.coordinateSystem as? Single {
            // singleAxis scatter — upstream `pointsLayout` `dimLen === 1` branch (layout/points.ts:73-77):
            //   `coordSys.dimensions` is ["single"], so exactly ONE store dim (the value on the single axis)
            //   is mapped and `coordSys.dataToPoint(x)` places it on the axis, centering the cross span.
            //   The 2nd data dim (e.g. the punch-card count) drives symbolSize only, not position.
            let singleDim = single.dimensions.first ?? "single"
            let dimIdx = pointDimensionIndex(data, singleDim)
            jitterBaseAxis = single.getBaseAxis()
            basePointAt = { i in
                let x = number.numberOrNaN(store.get(dimIdx, i))
                return single.dataToPoint(x)
            }
        }
        else if let matrix = seriesModel.coordinateSystem as? Matrix {
            // Matrix scatter — upstream `pointsLayout` generic path. Matrix `dimensions` is
            //   ['x','y','value'], but pointsLayout caps the mapped coord dims to the first two
            //   (`.slice(0, 2)`), so only x/y drive position (value drives symbolSize/visual). Each
            //   datum's x/y locators (category names or numeric locators) address a matrix cell, and
            //   `dataToPoint([xLocator, yLocator])` returns that cell's center. Mirror HeatmapView's
            //   matrix branch (raw `data.get` locators — NOT parsed store ordinals — so
            //   parseCoordRangeOption resolves category names). Matrix scatter never jitters
            //   (jitterBaseAxis stays nil), so basePointAt passes straight through.
            guard let dataDimX = data.mapDimension("x"), let dataDimY = data.mapDimension("y") else { return }
            basePointAt = { i in
                let xVal = data.get(dataDimX, i)
                let yVal = data.get(dataDimY, i)
                return matrix.dataToPoint([xVal as Any, yVal as Any])
            }
        }
        else {
            // TODO: other coordinate systems (one that the app registers) are not supported.
            return
        }

        // upstream `jitterLayout` (chart/scatter/jitterLayout.ts): a stage handler that runs AFTER
        //   pointsLayout and, when the base axis has `jitter > 0`, spreads overlapping points along the
        //   FLOATING axis (x for a category/single-x base, y for a value/single-y base) so a stack of
        //   coincident points reads as a distribution. The port computes points on the fly, so apply the
        //   same transform here as a one-shot pre-pass: precompute every jittered point into an array and
        //   serve it (the offset is random per point, so it must be frozen, not recomputed per lookup).
        let pointAt = jitterScatterPoints(seriesModel, data, store, jitterBaseAxis, basePointAt)

        // upstream `_updateSymbolDraw`: `isLargeDraw = pipelineContext.large`
        let isLargeDraw = seriesModel.pipelineContext?.large ?? false

        if isLargeDraw {
            // upstream: symbolDraw = this._largeSymbolDraw = new LargeSymbolDraw(); (swap views on toggle)
            if self._largeSymbolDraw == nil || self._isLargeDraw != isLargeDraw {
                self._symbolDraw?.remove()
                self._symbolDraw = nil
                _ = self.group.removeAll()
                let lsd = LargeSymbolDraw()
                self._largeSymbolDraw = lsd
                _ = self.group.add(lsd.group)
            }
            self._isLargeDraw = true
            let largeDraw = self._largeSymbolDraw!

            // `LargeSymbolDraw.updateData` reads the packed `points` ([x0,y0,x1,y1,...]) that the `pointsLayout`
            //   stage has stored. They are only packed here when they are not there (a coordinate system that the
            //   stage does not support) or not the ones to draw (`jitter`).
            let isJittered = jitterBaseAxis.map { needFixJitter(seriesModel, $0) } ?? false
            let hasPoints = !isJittered && (data.getLayout("points") as? [Double])?.count == store.count() * 2
            if !hasPoints {
                var packed = [Double](repeating: 0, count: store.count() * 2)
                for i in 0..<store.count() {
                    let p = pointAt(i)
                    packed[i * 2] = p.count > 0 ? p[0] : Double.nan
                    packed[i * 2 + 1] = p.count > 1 ? p[1] : Double.nan
                }
                data.setLayout("points", packed)
            }

            var opt = SymbolDrawUpdateOpt()
            // upstream `createSymbolDrawOpt`: clip out-of-bounds points to the coord-sys area (default
            //   `clip: true`). createCoordSysClipAreaSimply returns a CoordinateSystemClipArea whose
            //   `contain` gates each point; cast to the SymbolClipShape witness (as in LineView).
            opt.clipShape = createCoordSysClipAreaSimply(seriesModel) as? SymbolClipShape
            opt.getSymbolPoint = { i in pointAt(i) }
            largeDraw.updateData(data, opt)
            self._data = data
            return
        }

        // Toggle back from large → normal: drop the large draw + reset the group.
        if self._isLargeDraw {
            self._largeSymbolDraw?.remove()
            self._largeSymbolDraw = nil
            _ = self.group.removeAll()
            self._isLargeDraw = false
        }

        // upstream: `const symbolDraw = this._updateSymbolDraw(data, seriesModel);
        //            symbolDraw.updateData(data, createSymbolDrawOpt(seriesModel));`
        //   The shared SymbolDraw owns its own group (added once to the view group) and diffs old→new
        //   data into Symbol elements — each Symbol handles its style, emphasis hover-scale,
        //   symbolRotate/offset/keepAspect, entrance scale-in and the per-point label.
        let symbolDraw = self._symbolDraw ?? SymbolDraw()
        if self._symbolDraw == nil {
            self._symbolDraw = symbolDraw
            _ = self.group.removeAll()
            _ = self.group.add(symbolDraw.group)
        }

        // pointsLayout stores per-item layouts upstream; the port computes points on the fly per coord
        //   system, so feed them to SymbolDraw via getSymbolPoint.
        var opt = SymbolDrawUpdateOpt()
        // upstream `createSymbolDrawOpt`: clip out-of-bounds points to the coord-sys area (default
        //   `clip: true`) — see the large branch above.
        opt.clipShape = createCoordSysClipAreaSimply(seriesModel) as? SymbolClipShape
        opt.getSymbolPoint = { i in pointAt(i) }
        symbolDraw.updateData(data, opt)

        // TODO: incrementalPrepareRender/incrementalRender (`progressive`) and updateTransform are not ported:
        //   the points are always drawn in one pass, and a roam renders the series again.
        self._data = data
    }

    // upstream: remove(ecModel, api) { this._symbolDraw && this._symbolDraw.remove(true); this._symbolDraw = null; }
    //   `remove` only fires when the series is filtered out (e.g. by legend). The base drops the group
    //   wholesale; ScatterView instead animates the leave via SymbolDraw/LargeSymbolDraw so the symbols
    //   fade out. The port holds the normal + large draws in two fields (upstream stores whichever in
    //   `_symbolDraw`), so remove both.
    open override func remove(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        self._symbolDraw?.remove(true)
        self._largeSymbolDraw?.remove()
        self._symbolDraw = nil
        self._largeSymbolDraw = nil
    }
}

// upstream chart/scatter/jitterLayout.ts — the jitter stage handler, applied as a one-shot pre-pass over
//   the computed points. Returns `basePointAt` unchanged when the axis has no jitter, otherwise a closure
//   backed by a frozen array of jittered points (the random offset must be stable across getSymbolPoint
//   lookups). `jitterOnY` floats y (value/single-y base), `jitterOnX` floats x (category/single-x base).
private func jitterScatterPoints(
    _ seriesModel: SeriesModel,
    _ data: SeriesData,
    _ store: DataStore,
    _ baseAxis: Axis?,
    _ basePointAt: @escaping (Int) -> [Double]
) -> (Int) -> [Double] {
    guard let baseAxis = baseAxis, needFixJitter(seriesModel, baseAxis) else {
        return basePointAt
    }

    // const dim = baseAxis.dim; const orient = (baseAxis as SingleAxis).orient;
    let dim = baseAxis.dim
    let orient = (baseAxis as? SingleAxis)?.orient
    // const isSingleY = orient === 'horizontal' && baseAxis.type !== 'category'
    //     || orient === 'vertical' && baseAxis.type === 'category';
    let isSingleY = (orient == .horizontal && baseAxis.type != "category")
        || (orient == .vertical && baseAxis.type == "category")
    // const jitterOnY = dim === 'y' || (dim === 'single' && isSingleY);
    // const jitterOnX = dim === 'x' || (dim === 'single' && !isSingleY);
    let jitterOnY = dim == "y" || (dim == "single" && isSingleY)
    let jitterOnX = dim == "x" || (dim == "single" && !isSingleY)
    if !jitterOnY && !jitterOnX {
        return basePointAt
    }

    // Fresh RNG + overlap accumulator per series pass (upstream's makeInner lives on the axis instance,
    //   which the port rebuilds each render — reset explicitly so re-render is reproducible).
    resetJitterRandom()
    resetJitterStore(baseAxis)

    let n = store.count()
    var jittered: [[Double]] = []
    jittered.reserveCapacity(n)
    for i in 0..<n {
        var layout = basePointAt(i)
        if layout.count >= 2 && !layout[0].isNaN && !layout[1].isNaN {
            // const rawSize = data.getItemVisual(i, 'symbolSize');
            // const size = rawSize instanceof Array ? (rawSize[1] + rawSize[0]) / 2 : rawSize;
            let sz = Symbol.getSymbolSize(data, i)
            let size = (sz[0] + sz[1]) / 2
            if jitterOnY {
                // x is fixed, and y is floating.
                layout[1] = fixJitter(baseAxis, layout[0], layout[1], size / 2)
            }
            else {
                // y is fixed, and x is floating.
                layout[0] = fixJitter(baseAxis, layout[1], layout[0], size / 2)
            }
        }
        jittered.append(layout)
    }

    return { i in (i >= 0 && i < jittered.count) ? jittered[i] : basePointAt(i) }
}

// export default ScatterView;  -> `open class ScatterView` above.
