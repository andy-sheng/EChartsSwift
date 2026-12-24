// Ported from echarts/src/chart/effectScatter/EffectScatterView.ts — keep in sync with upstream.
//
// Upstream EffectScatterView delegates ENTIRELY to `SymbolDraw(EffectSymbol)` — the SAME SymbolDraw
// enter/update/leave diff as ScatterView, but each symbol is an `EffectSymbol` (helper/EffectSymbol) that
// renders the base symbol PLUS the animated expanding-ring RIPPLE (the `rippleEffect` option: period /
// scale / brushType / number, shown on 'render' or 'emphasis'). It also runs the `pointsLayout` stage and a
// `createCoordSysClipAreaSimply` clip shape.
//
// DEVIATION (identical to ScatterView): the `pointsLayout`
//   DRAWING placement is inlined per coord system as `getSymbolPoint` (the stage itself is still run by the
//   driver and by updateTransform, for the item layout the brush selector reads).

import Foundation
import ZRenderKit

// upstream imports:
//   import SymbolDraw from '../helper/SymbolDraw';                 -> SymbolDraw (chart/helper/SymbolDraw.swift).
//   import EffectSymbol from '../helper/EffectSymbol';             -> EffectSymbol (chart/helper/EffectSymbolElement.swift).
//   import * as matrix from 'zrender/src/core/matrix';            -> zrender matrix (used by _updateGroupTransform).
//   import pointsLayout from '../../layout/points';                -> `pointsLayout` (layout/points.swift). The stage is
//       run by the driver (its setItemLayout feeds the brush selector) and re-run by updateTransform below; this view's
//       per-datum DRAWING placement is inlined as getSymbolPoint (same dims, incl. the stackResultDimension substitution).
//   import ChartView from '../../view/Chart';                      -> ChartView (view/Chart.swift).
//   import GlobalModel from '../../model/Global';                  -> GlobalModel (model/Global.swift).
//   import ExtensionAPI from '../../core/ExtensionAPI';            -> ExtensionAPI (core/ExtensionAPI.swift).
//   import { StageHandlerProgressExecutor } from '../../util/types';  -> type-only.
//   import { createCoordSysClipAreaSimply } from '../helper/createClipPathFromCoordSys';
//       -> chart/helper/createClipPathFromCoordSys.swift; `createSymbolDrawOpt` below bridges its area into
//          SymbolClipShape via EffectScatterClipShape.
//   import { SymbolDrawUpdateOpt } from '../helper/baseDraw';      -> SymbolDrawUpdateOpt (chart/helper/SymbolDraw.swift).

// upstream: class EffectScatterView extends ChartView { static readonly type = 'effectScatter'; type = ...; ... }
open class EffectScatterView: ChartView {

    // upstream: static readonly type = 'effectScatter';  /  readonly type = EffectScatterView.type;
    //   Instance `type` string used as the chart-view factory key. The base `ChartView.type` is a settable
    //   stored `var` (default "chart"), so it is assigned in `init` (can't override a read-write stored
    //   property with a read-only computed one).
    public static let type = "effectScatter"

    public override init() {
        super.init()
        self.type = EffectScatterView.type
    }

    // upstream: init() { this._symbolDraw = new SymbolDraw(EffectSymbol); }
    //   The shared SymbolDraw drives per-point EffectSymbol elements (enter/update/leave diff); each
    //   EffectSymbol builds the base symbol + animated ripple rings.
    private var _data: SeriesData?
    private var _symbolDraw: SymbolDraw?

    // upstream: render(seriesModel, ecModel, api) {
    //     const data = seriesModel.getData();
    //     const effectSymbolDraw = this._symbolDraw;
    //     effectSymbolDraw.updateData(data, createSymbolDrawOpt(seriesModel));
    //     this.group.add(effectSymbolDraw.group);
    // }
    open override func render(
        _ seriesModel: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        let data = seriesModel.getData()
        let store = data.getStore()

        // Per-datum point placement. Upstream `pointsLayout` (layout/points.ts) is generic over the coord
        //   system: it maps `coordSys.dimensions` to data dims and calls `coordSys.dataToPoint(point)`.
        //   The render below inlines that for cartesian2d, polar, geo,
        //   calendar, singleAxis (the upstream `dimLen === 1` branch) and matrix. Each branch returns a
        //   `(Int) -> [Double]` that yields the [x, y] pixel for datum i.
        let pointAt: (Int) -> [Double]
        if let coord = seriesModel.coordinateSystem as? Cartesian2D {
            let baseAxis = coord.getBaseAxis()
            let valueAxis = coord.getOtherAxis(baseAxis)
            //   Stacked series: `pointsLayout` substitutes a stacked dim with the `stackResultDimension`
            //   (layout/points.swift, the two `isDimensionStacked` guards) BEFORE `dataToPoint`. The
            //   inlined placement does the same via `pointDimensionIndex`, so the drawn ripple
            //   and the stage's `setItemLayout` (the brush hit region) land on the same pixel.
            let baseDimIdx = pointDimensionIndex(data, baseAxis.dim)
            let valueDimIdx = pointDimensionIndex(data, valueAxis.dim)
            let isValueAxisH = valueAxis.isHorizontal()
            pointAt = { i in
                let baseVal = number.numberOrNaN(store.get(baseDimIdx, i))
                let value = number.numberOrNaN(store.get(valueDimIdx, i))
                return isValueAxisH ? coord.dataToPoint([value, baseVal]) : coord.dataToPoint([baseVal, value])
            }
        }
        else if let coord = seriesModel.coordinateSystem as? Polar {
            // Polar dims are ["radius", "angle"] (polarDimensions); `dataToPoint([radiusVal, angleVal])`
            //   dispatches radius→dataToRadius and angle→dataToAngle in that order. Map the data dims by
            //   the coord dim name (mirrors pointsLayout's `map(coordSys.dimensions, data.mapDimension)`).
            let radiusDimIdx = pointDimensionIndex(data, "radius")
            let angleDimIdx = pointDimensionIndex(data, "angle")
            pointAt = { i in
                let radiusVal = number.numberOrNaN(store.get(radiusDimIdx, i))
                let angleVal = number.numberOrNaN(store.get(angleDimIdx, i))
                return coord.dataToPoint([radiusVal, angleVal])
            }
        }
        else if let geo = seriesModel.coordinateSystem as? Geo {
            // Geo effectScatter (mirrors ScatterView): each datum is [lng, lat]; project via
            //   geo.dataToPoint (projection + view transform). The geo coord dims are ["lng", "lat"].
            let lngIdx = pointDimensionIndex(data, "lng")
            let latIdx = pointDimensionIndex(data, "lat")
            pointAt = { i in
                let lng = number.numberOrNaN(store.get(lngIdx, i))
                let lat = number.numberOrNaN(store.get(latIdx, i))
                return geo.dataToPoint([lng, lat], false) ?? [Double.nan, Double.nan]
            }
        }
        else if let cal = seriesModel.coordinateSystem as? Calendar {
            // Calendar effectScatter (mirrors ScatterView): the 'time' dim locates the day cell, and
            //   `dataToPoint(date)` returns its center (NaN for dates outside this calendar's range, so
            //   a `calendarIndex`-routed series only ripples the days in its own panel).
            let timeIdx = pointDimensionIndex(data, "time")
            pointAt = { i in cal.dataToPoint(store.get(timeIdx, i)) }
        }
        else if let single = seriesModel.coordinateSystem as? Single {
            // singleAxis effectScatter — upstream `pointsLayout` `dimLen === 1` branch (layout/points.ts):
            //   `coordSys.dimensions` is ["single"], so exactly ONE store dim (the value on the single axis)
            //   is mapped and `coordSys.dataToPoint(x)` places it on the axis, centering the cross span.
            let singleDim = single.dimensions.first ?? "single"
            let dimIdx = pointDimensionIndex(data, singleDim)
            pointAt = { i in
                let x = number.numberOrNaN(store.get(dimIdx, i))
                return single.dataToPoint(x)
            }
        }
        else if let matrix = seriesModel.coordinateSystem as? Matrix {
            // Matrix effectScatter (mirrors ScatterView): the x/y locators address a cell, and
            //   `dataToPoint` returns its center.
            guard let dataDimX = data.mapDimension("x"), let dataDimY = data.mapDimension("y") else { return }
            pointAt = { i in matrix.dataToPoint([data.get(dataDimX, i) as Any, data.get(dataDimY, i) as Any]) }
        }
        else {
            // Not a coord system that can place a point.
            return
        }

        // upstream: `effectSymbolDraw.updateData(data, createSymbolDrawOpt(seriesModel));
        //            this.group.add(effectSymbolDraw.group);`
        //   The shared SymbolDraw owns its group (added once) and diffs old→new data into EffectSymbol
        //   elements — each builds the base Symbol child + the animated ripple ring group.
        let symbolDraw = self._symbolDraw ?? SymbolDraw({ data, idx, scope, opts in
            EffectSymbol(data, idx, scope, opts)
        })
        if self._symbolDraw == nil {
            self._symbolDraw = symbolDraw
            _ = self.group.add(symbolDraw.group)
        }

        // upstream: `effectSymbolDraw.updateData(data, createSymbolDrawOpt(seriesModel))` — the render opt
        //   carries the coord-area clipShape (createCoordSysClipAreaSimply). pointsLayout stores per-item
        //   layouts upstream; the port computes points on the fly per coord system, so ALSO feed them to
        //   SymbolDraw via getSymbolPoint (deviation).
        var opt = createSymbolDrawOpt(seriesModel)
        opt.getSymbolPoint = { i in pointAt(i) }
        symbolDraw.updateData(data, opt)

        // note (deviation): the pointsLayout stage is run by the driver (its `setItemLayout` feeds the brush
        //   selector); this view does not read it back (same as ScatterView).
        self._data = data
    }

    // upstream: updateTransform(seriesModel, ecModel, api) {
    //     const data = seriesModel.getData();
    //     this.group.dirty();
    //     const res = pointsLayout('').reset(seriesModel, ecModel, api) as StageHandlerProgressExecutor;
    //     if (res.progress) { res.progress({ start: 0, end: data.count(), count: data.count() }, data); }
    //     this._symbolDraw.updateLayout(createSymbolDrawOpt(seriesModel));
    // }
    //   Called on roam pan/zoom to reposition ripples without a full render. DRAWING is already correct
    //   without the re-layout (the getSymbolPoint closure SymbolDraw captured at updateData time reads the
    //   live coordSys, a reference type whose roam transform is updated in place), but the pointsLayout
    //   re-run is still REQUIRED for faithfulness: it refreshes `data.setItemLayout(i, point)`, which
    //   `EffectScatterSeriesModel#brushSelector` reads — without it a brush after a roam would select at
    //   the PRE-roam pixel positions.
    open override func updateTransform(
        _ seriesModel: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) -> Bool? {
        let data = seriesModel.getData()
        self.group.dirty()
        // const res = pointsLayout('').reset(seriesModel, ecModel, api) as StageHandlerProgressExecutor;
        // if (res.progress) { res.progress({start: 0, end: data.count(), count: data.count()}, data); }
        if let res = pointsLayout("").reset?(seriesModel, ecModel, api, payload)
            as? StageHandlerProgressExecutor,
           let progress = res.progress {
            let count = Double(data.count())
            progress(StageHandlerProgressParams(start: 0, end: count, count: count), data)
        }
        self._symbolDraw?.updateLayout(createSymbolDrawOpt(seriesModel))
        // upstream returns void from an IMPLEMENTED hook → `false` (handled in place, no re-render).
        //   `nil` is reserved for "the view has NO hook" (the base), which makes the driver fall back
        //   to a FULL render — returning it here would re-render on every roam/dataZoom transform
        //   frame, exactly what upstream's `result && result.update` avoids (echarts.ts:1974-1990).
        return false
    }

    // upstream: _updateGroupTransform(seriesModel) {
    //     const coordSys = seriesModel.coordinateSystem;
    //     if (coordSys && coordSys.getRoamTransform) {
    //         this.group.transform = matrix.clone(coordSys.getRoamTransform());
    //         this.group.decomposeTransform();
    //     }
    // }
    //   Applies the coord system's roam transform to the whole symbol group. `getRoamTransform` is an
    //   optional coord-sys method (protocol default returns nil); the `coordSys.getRoamTransform` truthy
    //   guard maps to the non-nil result.
    private func _updateGroupTransform(_ seriesModel: SeriesModel) {
        guard let coordSys = seriesModel.coordinateSystem as? CoordinateSystem,
              let roam = coordSys.getRoamTransform() else {
            return
        }
        self.group.transform = matrix.clone(roam)
        self.group.decomposeTransform()
    }

    // upstream: remove(ecModel, api) { this._symbolDraw && this._symbolDraw.remove(true); }
    open override func remove(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        self._symbolDraw?.remove(true)
    }
}

// upstream helper (not exported): createSymbolDrawOpt(seriesModel) -> { clipShape: createCoordSysClipAreaSimply(seriesModel) }.
//   createCoordSysClipAreaSimply returns a
//   `CoordinateSystemClipArea?`; SymbolDraw's opt wants a `SymbolClipShape?`. The two protocols share the
//   `contain(x, y)` contract, so bridge via EffectScatterClipShape below (matches the `clip: true` default).
private func createSymbolDrawOpt(_ seriesModel: SeriesModel) -> SymbolDrawUpdateOpt {
    var opt = SymbolDrawUpdateOpt()
    if let area = createCoordSysClipAreaSimply(seriesModel) {
        opt.clipShape = EffectScatterClipShape(area: area)
    }
    return opt
}

// Bridges a `CoordinateSystemClipArea` (from createCoordSysClipAreaSimply) into the `SymbolClipShape`
//   SymbolDraw's `symbolNeedsDraw` gate expects — both declare `contain(_:_:) -> Bool`.
private struct EffectScatterClipShape: SymbolClipShape {
    let area: CoordinateSystemClipArea
    func contain(_ x: Double, _ y: Double) -> Bool { area.contain(x, y) }
}

// export default EffectScatterView;  -> `open class EffectScatterView` above.
