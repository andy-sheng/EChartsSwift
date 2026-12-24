// Ported from echarts/src/model/referHelper.ts — keep in sync with upstream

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

/**
 * Helper for model references.
 * There are many manners to refer axis/coordSys.
 */

// TODO
// merge relevant logic to this file?
// check: "modelHelper" of tooltip and "BrushTargetManager".

import ZRenderKit  // upstream: createHashMap, retrieve, each, HashMap from 'zrender/src/core/util'

// upstream imports (translated against the conventional public API of sibling files):
//   import {createHashMap, retrieve, each, HashMap} from 'zrender/src/core/util';
//       -> ZRenderKit.util.{retrieve, each}; HashMap/createHashMap are the EChartsKit shims
//          in util/modelUtil.swift.
//   import SeriesModel from './Series';                          -> SeriesModel (model/Series.swift)
//   import type PolarModel from '../coord/polar/PolarModel';     -> PolarModel (coord/polar/PolarModel.swift)
//   import type { SeriesOption, SeriesOnCartesianOptionMixin } from '../util/types';  -> generics dropped
//   import type { AxisBaseModel } from '../coord/AxisBaseModel'; -> AxisBaseModel (coord/AxisBaseModel.swift)
//   import { SINGLE_REFERRING } from '../util/model';            -> model.SINGLE_REFERRING (util/modelUtil.swift)
//   import { ParallelSeriesOption } from '../chart/parallel/ParallelSeries';  -> generics dropped
//   import ParallelModel from '../coord/parallel/ParallelModel'; -> ParallelModel (coord/parallel/ParallelModel.swift)
//   import ParallelAxisModel from '../coord/parallel/AxisModel'; -> ParallelAxisModel (coord/parallel/ParallelAxisModel.swift)
//   import MatrixModel from '../coord/matrix/MatrixModel';       -> MatrixModel (coord/matrix/MatrixModel.swift)
//   import type Model from './Model';                            -> Model (model/Model.swift)
//   import { AxisBaseOptionCommon } from '../coord/axisCommonTypes';            -> coord/axisCommonTypes.swift
//   import { AxisModelExtendedInCreator } from '../coord/axisModelCreator';     -> coord/axisModelCreator.swift (see FetcherAxisModel)

/**
 * @class
 * For example:
 * {
 *     coordSysName: 'cartesian2d',
 *     coordSysDims: ['x', 'y', ...],
 *     axisMap: HashMap({
 *         x: xAxisModel,
 *         y: yAxisModel
 *     }),
 *     categoryAxisMap: HashMap({
 *         x: xAxisModel,
 *         y: undefined
 *     }),
 *     // The index of the first category axis in `coordSysDims`.
 *     // `null/undefined` means no category axis exists.
 *     firstCategoryDimIndex: 1,
 *     // To replace user specified encode.
 * }
 */

public final class SeriesModelCoordSysInfo {

    public var coordSysName: String

    public var coordSysDims: [String] = []

    public var axisMap: HashMap<FetcherAxisModel> = createHashMap()

    public var categoryAxisMap: HashMap<FetcherAxisModel> = createHashMap()

    public var firstCategoryDimIndex: Double?   // upstream `number`, may be null/undefined

    public init(_ coordSysName: String) {
        self.coordSysName = coordSysName
    }
}

// upstream: type SupportedCoordSys = 'cartesian2d' | 'polar' | 'singleAxis' | 'geo' | 'parallel' | 'matrix';
public typealias SupportedCoordSys = String                                // string union narrowed to String
// upstream: type FetcherAxisModel = Model<Pick<AxisBaseOptionCommon,'type'>> & Pick<AxisModelExtendedInCreator,'getOrdinalMeta'>;
// the structural `Model & {getOrdinalMeta}` is collapsed to the common base `Model` — both the
//   generated axis models (AxisBaseModel, via AxisModelExtendedInCreator) AND `MatrixDimensionModel` are
//   `Model`s and expose `getOrdinalMeta`; the consumer (createSeriesData) reaches it via a cast to whichever
//   provides it.
public typealias FetcherAxisModel = Model
// upstream: type Fetcher = (seriesModel, result, axisMap, categoryAxisMap) => void;
public typealias Fetcher = (
    _ seriesModel: SeriesModel,
    _ result: SeriesModelCoordSysInfo,
    _ axisMap: HashMap<FetcherAxisModel>,
    _ categoryAxisMap: HashMap<FetcherAxisModel>
) -> Void

// returns `undefined` when no fetcher matches the coordSysName, hence Optional.
public func getCoordSysInfoBySeries(_ seriesModel: SeriesModel) -> SeriesModelCoordSysInfo? {
    let coordSysName = seriesModel.get("coordinateSystem") as? SupportedCoordSys ?? ""  // as SupportedCoordSys
    let result = SeriesModelCoordSysInfo(coordSysName)
    let fetch = fetchers[coordSysName]
    if let fetch = fetch {
        fetch(seriesModel, result, result.axisMap, result.categoryAxisMap)
        return result
    }
    return nil
}

// upstream throws when a referenced axis or coordinate system does not exist and the page can go on.
//   Nothing catches here, so the error is logged and the missing axis is left out of the maps; `ECharts.update`
//   then leaves the series out, because it gets no coordinate system either.
// TODO: refactor them to static member of each coord sys, rather than hard code here.
private let fetchers: [SupportedCoordSys: Fetcher] = [

    "cartesian2d": { seriesModel, result, axisMap, categoryAxisMap in
        let xAxisModel = seriesModel.getReferringComponents("xAxis", model.SINGLE_REFERRING).models.first as? AxisBaseModel
        let yAxisModel = seriesModel.getReferringComponents("yAxis", model.SINGLE_REFERRING).models.first as? AxisBaseModel

        if __DEV__ {
            if xAxisModel == nil {
                log.error("xAxis \"\(util.retrieve(seriesModel.get("xAxisIndex"), seriesModel.get("xAxisId"), 0 as Any) ?? 0)\" not found")
            }
            if yAxisModel == nil {
                // (Upstream uses `xAxisIndex` here too — preserved faithfully.)
                log.error("yAxis \"\(util.retrieve(seriesModel.get("xAxisIndex"), seriesModel.get("yAxisId"), 0 as Any) ?? 0)\" not found")
            }
        }

        result.coordSysDims = ["x", "y"]
        if let xAxisModel = xAxisModel { axisMap.set("x", xAxisModel) }
        if let yAxisModel = yAxisModel { axisMap.set("y", yAxisModel) }

        if let xAxisModel = xAxisModel, isCategory(xAxisModel) {
            categoryAxisMap.set("x", xAxisModel)
            result.firstCategoryDimIndex = 0
        }
        if let yAxisModel = yAxisModel, isCategory(yAxisModel) {
            categoryAxisMap.set("y", yAxisModel)
            if result.firstCategoryDimIndex == nil { result.firstCategoryDimIndex = 1 }
        }
    },

    "singleAxis": { seriesModel, result, axisMap, categoryAxisMap in
        let singleAxisModel = seriesModel.getReferringComponents(
            "singleAxis", model.SINGLE_REFERRING
        ).models.first as? AxisBaseModel

        if __DEV__ {
            if singleAxisModel == nil {
                log.error("singleAxis should be specified.")
            }
        }

        result.coordSysDims = ["single"]
        if let singleAxisModel = singleAxisModel { axisMap.set("single", singleAxisModel) }

        if let singleAxisModel = singleAxisModel, isCategory(singleAxisModel) {
            categoryAxisMap.set("single", singleAxisModel)
            result.firstCategoryDimIndex = 0
        }
    },

    "polar": { seriesModel, result, axisMap, categoryAxisMap in
        let polarModel = seriesModel.getReferringComponents("polar", model.SINGLE_REFERRING).models.first as? PolarModel
        let radiusAxisModel = polarModel?.findAxisModel("radiusAxis")
        let angleAxisModel = polarModel?.findAxisModel("angleAxis")

        if __DEV__ {
            if angleAxisModel == nil {
                log.error("angleAxis option not found")
            }
            if radiusAxisModel == nil {
                log.error("radiusAxis option not found")
            }
        }

        result.coordSysDims = ["radius", "angle"]
        if let radiusAxisModel = radiusAxisModel { axisMap.set("radius", radiusAxisModel) }
        if let angleAxisModel = angleAxisModel { axisMap.set("angle", angleAxisModel) }

        if let radiusAxisModel = radiusAxisModel, isCategory(radiusAxisModel) {
            categoryAxisMap.set("radius", radiusAxisModel)
            result.firstCategoryDimIndex = 0
        }
        if let angleAxisModel = angleAxisModel, isCategory(angleAxisModel) {
            categoryAxisMap.set("angle", angleAxisModel)
            if result.firstCategoryDimIndex == nil { result.firstCategoryDimIndex = 1 }
        }
    },

    "geo": { seriesModel, result, axisMap, categoryAxisMap in
        result.coordSysDims = ["lng", "lat"]
    },

    "parallel": { seriesModel, result, axisMap, categoryAxisMap in
        // upstream `ComponentModel.ecModel` is non-null; `Model.ecModel` is `GlobalModel?` in the port.
        let ecModel = seriesModel.ecModel!
        let parallelModel = ecModel.getComponent(
            "parallel", seriesModel.get("parallelIndex") as? Double
        ) as? ParallelModel
        let coordSysDims = parallelModel?.dimensions ?? []   // upstream `.slice()` (value copy); parallelModel assumed non-null
        result.coordSysDims = coordSysDims

        util.each(parallelModel?.parallelAxisIndex) { axisIndex, index in
            guard let axisModel = ecModel.getComponent("parallelAxis", axisIndex) as? ParallelAxisModel else { return }
            let axisDim = coordSysDims[index]
            axisMap.set(axisDim, axisModel)

            if isCategory(axisModel) {
                categoryAxisMap.set(axisDim, axisModel)
                if result.firstCategoryDimIndex == nil {
                    result.firstCategoryDimIndex = Double(index)
                }
            }
        }
    },

    "matrix": { seriesModel, result, axisMap, categoryAxisMap in
        let matrixModel = seriesModel.getReferringComponents(
            "matrix", model.SINGLE_REFERRING
        ).models.first as? MatrixModel

        if __DEV__ {
            if matrixModel == nil {
                log.error("matrix coordinate system should be specified.")
            }
        }

        result.coordSysDims = ["x", "y"]
        // upstream:
        //   const xModel = matrixModel.getDimensionModel('x');
        //   const yModel = matrixModel.getDimensionModel('y');
        //   axisMap.set('x', xModel); axisMap.set('y', yModel);
        //   categoryAxisMap.set('x', xModel); categoryAxisMap.set('y', yModel);
        // A MatrixDimensionModel is a `Model` and exposes
        //   `getOrdinalMeta()`, so a custom series on a matrix coord collects its two dims' categories.
        if let matrixModel = matrixModel {
            let xModel = matrixModel.getDimensionModel("x")
            let yModel = matrixModel.getDimensionModel("y")
            axisMap.set("x", xModel)
            axisMap.set("y", yModel)
            categoryAxisMap.set("x", xModel)
            categoryAxisMap.set("y", yModel)
        }
    },
]

private func isCategory(_ axisModel: AxisBaseModel) -> Bool {
    return (axisModel.get("type") as? String) == "category"
}
