// Ported from echarts/src/chart/graph/graphHelper.ts — keep in sync with upstream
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
//   import GraphSeriesModel from './GraphSeries';
//       -> note: `GraphSeries.swift` is ported; `getNodeGlobalScale` is still typed against
//          the base `SeriesModel` (it only touches `.coordinateSystem`, an `Any?` on SeriesModel).
//   import { calcCompensationScaleToPreserveNodeSize, isViewCoordSys } from '../../coord/View';
//       -> coord/View.swift; the cast to `GraphViewCoordSys` (createView.swift).
//   import { GraphNode } from '../../data/Graph';   -> data/Graph.swift (sibling port)

// Free-function module `graphHelper.ts` -> caseless enum namespace `graphHelper` (CONVENTIONS §2).
// Named exports: `getNodeGlobalScale`, `getSymbolSize`. Call sites:
//   upstream `getNodeGlobalScale(...)` -> `graphHelper.getNodeGlobalScale(...)`, etc.
public enum graphHelper {

    // export function getNodeGlobalScale(seriesModel: GraphSeriesModel)
    // upstream parameter type is `GraphSeriesModel`; typed as the base `SeriesModel`
    //   (only `.coordinateSystem` is accessed). `GraphSeries.swift` is ported.
    public static func getNodeGlobalScale(_ seriesModel: SeriesModel) -> Double {
        let coordSys = seriesModel.coordinateSystem
        // return isViewCoordSys(coordSys)
        //     ? calcCompensationScaleToPreserveNodeSize(coordSys, seriesModel)
        //     // Geo coord sys do not use `Transformable`.
        //     // PENDING: historially `nodeScaleRatio` has not been applied on
        //     // geo based graph series.
        //     : 1;
        if let coordSys = coordSys as? GraphViewCoordSys {
            return calcCompensationScaleToPreserveNodeSize(coordSys.view, seriesModel)
        }
        return 1
    }

    // export function getSymbolSize(node: GraphNode)
    public static func getSymbolSize(_ node: GraphNode) -> Double {
        var symbolSize = node.getVisual("symbolSize")
        // if (symbolSize instanceof Array) { symbolSize = (symbolSize[0] + symbolSize[1]) / 2; }
        if util.isArray(symbolSize) {
            let pair = number.optionPair(symbolSize)
            symbolSize = (number.numberCoerce(pair[0]) + number.numberCoerce(pair[1])) / 2
        }
        // return +symbolSize;
        return number.numberCoerce(symbolSize)
    }
}
