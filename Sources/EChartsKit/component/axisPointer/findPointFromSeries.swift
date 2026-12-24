// Ported from echarts/src/component/axisPointer/findPointFromSeries.ts — keep in sync with upstream.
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
//
// ============================================================================
// WHAT THIS FILE IS
// ============================================================================
// `findPointFromSeries(finder, ecModel)` → the pixel `point: [x, y]` (+ optional graphic `el`) for a
// series datum, resolved through the series' coordinate system `dataToPoint`. It is the data-driven
// position source for a `showTip`/`updateAxisPointer` that carries a `{seriesIndex, dataIndex}` finder
// but no explicit `x`/`y` (upstream `axisTrigger` calls this when `payload.x/y` are illegal — see
// axisTrigger.swift).
//
// import * as zrUtil from 'zrender/src/core/util';           -> ZRenderKit / Swift stdlib map
// import * as modelUtil from '../../util/model';             -> `model` caseless enum (util/modelUtil.swift)
// import GlobalModel from '../../model/Global';              -> GlobalModel (model/Global.swift)
// import Element from 'zrender/src/Element';                 -> ZRenderKit.Element
// import { Payload } from '../../util/types';                -> Payload (util/types.swift)

import Foundation
import ZRenderKit

// upstream: the `finder` param object `{seriesIndex?, dataIndex?, dataIndexInside?, name?, isStacked?}`.
//   `dataIndex`/`dataIndexInside` are `number | number[]`; `name` is `string | string[]` — erased to `Any?`
//   (they flow straight into `modelUtil.queryDataIndex`'s payload-bag lookup).
public struct FindPointFinder {
    public var seriesIndex: Double?
    public var dataIndex: Any?          // number | number[]
    public var dataIndexInside: Any?    // number | number[]
    public var name: Any?               // string | string[]
    public var isStacked: Bool?
    public init(
        seriesIndex: Double? = nil,
        dataIndex: Any? = nil,
        dataIndexInside: Any? = nil,
        name: Any? = nil,
        isStacked: Bool? = nil
    ) {
        self.seriesIndex = seriesIndex
        self.dataIndex = dataIndex
        self.dataIndexInside = dataIndexInside
        self.name = name
        self.isStacked = isStacked
    }
}

/**
 * @param finder contains {seriesIndex, dataIndex, dataIndexInside}
 * @param ecModel
 * @return  {point: [x, y], el: ...} point Will not be null.
 */
// upstream: export default function findPointFromSeries(finder, ecModel): { point: number[], el?: Element }
@discardableResult
public func findPointFromSeries(
    _ finder: FindPointFinder,
    _ ecModel: GlobalModel
) -> (point: [Double], el: Element?) {
    var point: [Double] = []
    let seriesIndex = finder.seriesIndex

    // upstream: if (seriesIndex == null || !(seriesModel = ecModel.getSeriesByIndex(seriesIndex))) return {point: []};
    guard let seriesIndex = seriesIndex,
          let seriesModel = ecModel.getSeriesByIndex(seriesIndex) else {
        return (point: [], el: nil)
    }

    let data = seriesModel.getData()

    // upstream: const dataIndex = modelUtil.queryDataIndex(data, finder as Payload);
    //   `queryDataIndex` reads `dataIndexInside` / `dataIndex` / `name` off the payload bag, so pack the
    //   finder fields into a throwaway `Payload.other`.
    var qp = Payload(type: "")
    if let v = finder.dataIndexInside { qp.other["dataIndexInside"] = v }
    if let v = finder.dataIndex { qp.other["dataIndex"] = v }
    if let v = finder.name { qp.other["name"] = v }
    let dataIndexAny = model.queryDataIndex(data, qp)

    // upstream: if (dataIndex == null || dataIndex < 0 || zrUtil.isArray(dataIndex)) return {point: []};
    if dataIndexAny is [Any] {
        return (point: [], el: nil)
    }
    guard let dataIndexD = number.optionNumber(dataIndexAny), dataIndexD >= 0 else {
        return (point: [], el: nil)
    }
    let dataIndex = Int(dataIndexD)

    let el = data.getItemGraphicEl(dataIndex)
    let coordSys = seriesModel.coordinateSystem

    // upstream: if (seriesModel.getTooltipPosition) { point = seriesModel.getTooltipPosition(dataIndex) || []; }
    //   an optional method of `SeriesModel` upstream. Only these two series have it, with
    //   parameters of different types, so they are named here instead of behind a common protocol.
    if let mapSeries = seriesModel as? MapSeriesModel {
        point = mapSeries.getTooltipPosition(dataIndex) ?? []
    }
    else if let radarSeries = seriesModel as? RadarSeriesModel {
        point = radarSeries.getTooltipPosition(Double(dataIndex)) ?? []
    }
    // upstream: else if (coordSys && coordSys.dataToPoint) { ... }
    else if let coordSys = coordSys, let (dimensions, dataToPoint) = getDataToPoint(coordSys) {
        if finder.isStacked == true,
           let (baseAxis, valueAxis) = getBaseAndOtherAxis(coordSys) {
            let valueAxisDim = valueAxis.dim
            let baseAxisDim = baseAxis.dim
            // upstream: const baseDataOffset = valueAxisDim === 'x' || valueAxisDim === 'radius' ? 1 : 0;
            let baseDataOffset = (valueAxisDim == "x" || valueAxisDim == "radius") ? 1 : 0
            let baseDim = data.mapDimension(baseAxisDim)
            // upstream: const stackedData = []; stackedData[baseDataOffset] = data.get(baseDim, dataIndex);
            //   stackedData[1 - baseDataOffset] = data.get(getCalculationInfo('stackResultDimension'), dataIndex);
            var stackedData: [ScaleDataValue] = [Double.nan, Double.nan]
            if let baseDim = baseDim, let v = data.get(baseDim, dataIndex) {
                stackedData[baseDataOffset] = v
            }
            if let stackResultDim = data.getCalculationInfo("stackResultDimension") as? String,
               let v = data.get(stackResultDim, dataIndex) {
                stackedData[1 - baseDataOffset] = v
            }
            // upstream: point = coordSys.dataToPoint(stackedData) || [];
            point = dataToPoint(stackedData)
        }
        else {
            // upstream: point = coordSys.dataToPoint(
            //     data.getValues(zrUtil.map(coordSys.dimensions, dim => data.mapDimension(dim)), dataIndex)
            // ) || [];
            // a dimension that the data does not have (a `lines` series has none of them) keeps
            //   its place and reads as NaN, as `undefined` does upstream, so that the point has both
            //   coordinates and is an invalid point instead of a too short array.
            let values: [ScaleDataValue] = dimensions.map { dim in
                guard let dataDim = data.mapDimension(dim) else { return Double.nan }
                return data.getValues([dataDim], dataIndex)[0]
            }
            point = dataToPoint(values)
        }
    }
    // upstream: else if (el) { const rect = el.getBoundingRect().clone(); rect.applyTransform(el.transform);
    //   point = [rect.x + rect.width / 2, rect.y + rect.height / 2]; }
    else if let el = el, let rect = el.getBoundingRect()?.clone() {
        rect.applyTransform(el.transform)
        point = [rect.x + rect.width / 2, rect.y + rect.height / 2]
    }

    return (point: point, el: el)
}

// upstream: `coordSys && coordSys.dataToPoint`, and `coordSys.dimensions`.
//   most coordinate systems take other parameters in `dataToPoint` than the protocol
//   `CoordinateSystem` has, so the concrete types are named here.
//   Radar and Parallel are missing because their `dataToPoint` needs an axis as second parameter.
//   `View` (graph, tree, sankey) is missing because the data of these series has no such dimensions:
//   upstream gets an invalid point there, and the center of the graphic element is the better answer.
private func getDataToPoint(
    _ coordSys: Any
) -> (dimensions: [DimensionName], dataToPoint: ([ScaleDataValue]) -> [Double])? {
    if let cartesian = coordSys as? Cartesian2D { return (cartesian.dimensions, { cartesian.dataToPoint($0) }) }
    if let polar = coordSys as? Polar { return (polar.dimensions, { polar.dataToPoint($0) }) }
    if let single = coordSys as? Single { return (single.dimensions, { single.dataToPoint($0) }) }
    if let geo = coordSys as? Geo { return (geo.dimensions, { geo.dataToPoint($0) ?? [] }) }
    if let calendar = coordSys as? Calendar { return (calendar.dimensions, { calendar.dataToPoint($0, nil) }) }
    if let matrix = coordSys as? Matrix { return (matrix.dimensions, { matrix.dataToPoint($0, nil) }) }
    return nil
}

// upstream: coordSys.getBaseAxis() and coordSys.getOtherAxis(baseAxis), which cartesian2d and polar have.
private func getBaseAndOtherAxis(_ coordSys: Any) -> (baseAxis: Axis, otherAxis: Axis)? {
    if let cartesian = coordSys as? Cartesian2D {
        let baseAxis = cartesian.getBaseAxis()
        return (baseAxis, cartesian.getOtherAxis(baseAxis))
    }
    if let polar = coordSys as? Polar {
        let baseAxis = polar.getBaseAxis()
        return (baseAxis, polar.getOtherAxis(baseAxis))
    }
    return nil
}
