// Ported from echarts/src/chart/graph/createView.ts — keep in sync with upstream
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

// FIXME Where to create the simple view coordinate system
// upstream imports:
//   import View from '../../coord/View';
//       -> coord/View.swift, wrapped by `GraphViewCoordSys`.
//   import {createBoxLayoutReference, getLayoutRect, applyPreserveAspect} from '../../util/layout';
//       -> `layout.createBoxLayoutReference` / `layout.getLayoutRect` / `layout.applyPreserveAspect`
//          (all ported in util/layout.swift; wired in `getViewRect` below).
//   import * as bbox from 'zrender/src/core/bbox';                   -> `bbox` (ZRenderKit Core/bbox.swift).
//   import GraphSeriesModel, { GraphNodeItemOption } from './GraphSeries';
//       -> note: GraphSeries.swift is ported; `GraphSeriesModel` referenced as sibling.
//          `GraphNodeItemOption` is a type-only generic — dropped.
//   import ExtensionAPI from '../../core/ExtensionAPI';              -> ExtensionAPI (core/ExtensionAPI.swift).
//   import GlobalModel from '../../model/Global';                    -> GlobalModel (model/Global.swift).
//   import { extend } from 'zrender/src/core/util';
//       -> note: not realized as `util.extend`. `aspect` is not a field of `BoxLayoutOptionMixin`,
//          so upstream's `extend(getBoxLayoutParams(), {aspect})` is realized by the inline
//          `[String: Any]` bag construction in `getViewRect` below (same idiom as geoCreator.swift).
//   import { injectCoordSysByOption } from '../../core/CoordinateSystem';
//       -> not used, see `createViewCoordSys`.
//   import { createViewCoordSysSimply } from '../../component/helper/roamHelper';
//       -> component/helper/roamHelper.swift.

// upstream the coordinate system of a graph is the `View` itself. The Swift `View` does not conform to
//   `CoordinateSystem` (see its class note), which the layout stages and the views of a series ask for.
public final class GraphViewCoordSys: CoordinateSystem {
    public let type: String = VIEW_COORD_SYS_TYPE
    public var dimensions: [DimensionName] = ["x", "y"]
    public var master: CoordinateSystemMaster? = nil
    public var model: ComponentModel? = nil

    public let view: View

    public init(_ view: View) {
        self.view = view
    }

    // A rect in DATA space. The circular and force layout stages lay the nodes out in it, and `dataToPoint` maps
    //   them to pixels.
    public func getBoundingRect() -> BoundingRect? { return self.view.getBoundingRect() }
    public func getViewRect() -> BoundingRect? { return self.view.getViewRect() }

    public func dataToPoint(_ data: CoordinateSystemDataCoord, _ opt: Any?) -> [Double] {
        guard let p = data as? [Any], p.count >= 2 else { return [Double.nan, Double.nan] }
        return self.view.dataToPoint([number.numberOrNaN(p[0]), number.numberOrNaN(p[1])], (opt as? Bool) ?? false)
    }

    public func pointToData(_ point: [Double], _ opt: Any?) -> Any? {
        return self.view.pointToData(point)
    }

    public func containPoint(_ point: [Double]) -> Bool {
        return self.view.containPoint(point)
    }
}

// function getViewRect(seriesModel, api, aspect)
private func getViewRect(_ seriesModel: GraphSeriesModel, _ api: ExtensionAPI, _ aspect: Double) -> LayoutRect {
    let layoutRef = layout.createBoxLayoutReference(seriesModel, api)
    // const option = extend(seriesModel.getBoxLayoutParams(), { aspect: aspect });
    //   `aspect` is not a field of `BoxLayoutOptionMixin`; rebuilt as a `[String: Any]` bag (+ aspect)
    //   so `layout.getLayoutRect`'s dynamic overload reads it, preserving upstream behavior
    //   (mirrors coord/geo/geoCreator.swift).
    let box = seriesModel.getBoxLayoutParams()
    var option: [String: Any] = [:]
    if let v = box.left { option["left"] = v }
    if let v = box.top { option["top"] = v }
    if let v = box.right { option["right"] = v }
    if let v = box.bottom { option["bottom"] = v }
    if let v = box.width { option["width"] = v }
    if let v = box.height { option["height"] = v }
    option["aspect"] = aspect
    let viewRect = layout.getLayoutRect(option, layoutRef.refContainer)
    // return applyPreserveAspect(seriesModel, viewRect, aspect);
    return layout.applyPreserveAspect(seriesModel, viewRect, aspect)
}

// export default function createViewCoordSys(ecModel, api)
@discardableResult
public func createViewCoordSys(_ ecModel: GlobalModel, _ api: ExtensionAPI) -> [GraphViewCoordSys] {
    var viewList: [GraphViewCoordSys] = []
    ecModel.eachSeriesByType("graph") { seriesModelBase, _ in
        let seriesModel = seriesModelBase as! GraphSeriesModel

        // `view` is the graph series' DEFAULT coordinate system. Do not replace an explicitly
        // injected external coordinate system (calendar/geo/cartesian2d/polar/matrix). Upstream's
        // `injectCoordSysByOption(... isDefaultDataCoordSys: true)` has exactly this guard; the
        // stand-in direct-assignment path below must preserve it as well.
        if let requested = seriesModel.get("coordinateSystem", false) as? String,
           !requested.isEmpty, requested != "view" {
            return
        }

        // injectCoordSysByOption({ targetModel: seriesModel, coordSysType: 'view',
        //   coordSysProvider: createViewCoordSys (inner), isDefaultDataCoordSys: true }). The driver
        //   calls this function in `render`, not through the CoordinateSystemManager.

        // `getData()` upstream, which creates the coordinate system before the data processors
        //   run. Here they have run already, and the nodes that the legend hides still count for the box.
        let data: SeriesData = seriesModel.getRawData()
        // const positions = data.mapArray(idx => [+itemModel.get('x'), +itemModel.get('y')]);
        let positionsAny = data.mapArray { args in
            let idx = Int(args[0] as! Double)
            let itemModel = data.getItemModel(idx)
            return [toNumber(itemModel.get("x")), toNumber(itemModel.get("y"))]
        }
        let positions: [[Double]] = positionsAny.map { $0 as! [Double] }

        // let min: number[] = []; let max: number[] = []; bbox.fromPoints(positions, min, max);
        //   `bbox.fromPoints` is value-returning in the port (out-params dropped, CONVENTIONS §3);
        //   `VectorArray` (SIMD2) mirrors the mutable `min`/`max` slots (indices [0]/[1] used below).
        //   DEVIATION-GUARD: upstream passes JS *empty arrays*; with no points `fromPoints` leaves them
        //   empty, so `max[0] - min[0]` is `undefined - undefined` = NaN, `aspect` is NaN and the
        //   `isNaN(aspect)` view-rect fallback below fires. `VectorArray` is a fixed SIMD2 that would
        //   read (0, 0) instead (deltas exactly 0 -> ±1 padding -> aspect 1, fallback skipped), so the
        //   empty case is seeded with NaN to reproduce upstream.
        //   (`fromPoints` itself mirrors `if (points.length === 0) return;` by returning the seeds
        //   unchanged, so seeding is the whole empty-case policy — no second branch here.)
        var (min, max) = bbox.fromPoints(
            positions,
            VectorArray(repeating: Double.nan),
            VectorArray(repeating: Double.nan)
        )

        // If width or height is 0
        if max[0] - min[0] == 0 {
            max[0] += 1
            min[0] -= 1
        }
        if max[1] - min[1] == 0 {
            max[1] += 1
            min[1] -= 1
        }
        let aspect = (max[0] - min[0]) / (max[1] - min[1])
        // FIXME If get view rect after data processed?
        let viewRect = getViewRect(seriesModel, api, aspect)
        // Position may be NaN (e.g., in force layout), use view rect instead
        if aspect.isNaN {
            min = VectorArray(viewRect.x, viewRect.y)
            max = VectorArray(viewRect.x + viewRect.width, viewRect.y + viewRect.height)
        }

        let bbWidth = max[0] - min[0]
        let bbHeight = max[1] - min[1]

        // a box without an extent, as for a chart of zero size, has no transform.
        let viewCoordSys = GraphViewCoordSys(createViewCoordSysSimply(
            seriesModel, api,
            min[0], min[1], bbWidth > 0 ? bbWidth : 1, bbHeight > 0 ? bbHeight : 1,
            viewRect
        ))
        seriesModel.coordinateSystem = viewCoordSys

        viewList.append(viewCoordSys)
    }

    return viewList
}

// upstream `+itemModel.get('x')` unary-plus numeric coercion. Delegates to the canonical JS
//   `Number(val)` helper `number.numberCoerce` (util/number.swift), which routes strings through
//   `number.jsNumber` ("Infinity"/"+Infinity"/"-Infinity", 0x/0o/0b radix literals, "" -> 0).
//   A missing or null coordinate is NaN: the model falls through to its parents, which have no `x`.
private func toNumber(_ value: Any?) -> Double {
    return number.numberCoerce(value)
}
