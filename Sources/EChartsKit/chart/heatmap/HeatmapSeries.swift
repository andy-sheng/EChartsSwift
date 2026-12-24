// Ported from echarts/src/chart/heatmap/HeatmapSeries.ts — keep in sync with upstream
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
//   import SeriesModel from '../../model/Series';                 -> SeriesModel (model/Series.swift).
//   import createSeriesData from '../helper/createSeriesData';    -> `createSeriesData` (sibling chart/helper/createSeriesData.swift).
//   import CoordinateSystem from '../../core/CoordinateSystem';   -> core/CoordinateSystemManager.swift (the coord-creator registry).
//   import { ... option mixins ... } from '../../util/types';     -> util/types.swift (type-only; the dynamic
//                                                                    option tree is `[String: Any]`, CONVENTIONS §2).
//   import GlobalModel from '../../model/Global';                 -> GlobalModel (model/Global.swift).
//   import SeriesData from '../../data/SeriesData';               -> SeriesData (data/SeriesData.swift).
//   import type Geo from '../../coord/geo/Geo';                   -> coord/geo/Geo.swift.
//   import type Cartesian2D from '../../coord/cartesian/Cartesian2D';  -> coord/cartesian/Cartesian2D.swift.
//   import type Calendar from '../../coord/calendar/Calendar';    -> coord/calendar/Calendar.swift.
//   import Matrix from '../../coord/matrix/Matrix';               -> coord/matrix/Matrix.swift.
//   import tokens from '../../visual/tokens';
//       -> visual/tokens.swift; `tokens.color.primary` is inlined as its resolved constant in `defaultOption`:
//            tokens.color.primary = color.neutral80 = '#3c3c41'

// ============================================================================
// The following upstream type/`interface` declarations describe the (dynamic) option tree.
// Per CONVENTIONS §2, the option tree is the `[String: Any]` bag; these types are kept as
// documentation only (the diffable surface) — no Swift types are emitted for them.
// ============================================================================
//
// type HeatmapDataValue = OptionDataValue[];
//
// export interface HeatmapStateOption<TCbParams = never> {
//     // Available on cartesian2d coordinate system
//     itemStyle?: ItemStyleOption<TCbParams> & { borderRadius?: number | number[] }
//     label?: SeriesLabelOption
// }
// interface HeatmapStatesMixin {
//     emphasis?: DefaultStatesMixinEmphasis
// }
// export interface HeatmapDataItemOption extends HeatmapStateOption,
//     StatesOptionMixin<HeatmapStateOption, HeatmapStatesMixin> {
//     value: HeatmapDataValue
// }
// export interface HeatmapSeriesOption
//     extends SeriesOption<HeatmapStateOption<CallbackDataParams>, HeatmapStatesMixin>,
//     HeatmapStateOption<CallbackDataParams>,
//     SeriesOnCartesianOptionMixin, SeriesOnGeoOptionMixin,
//     ComponentOnCalendarOptionMixin, ComponentOnMatrixOptionMixin,
//     SeriesEncodeOptionMixin {
//     type?: 'heatmap'
//     coordinateSystem?: 'cartesian2d' | 'geo' | 'calendar' | 'matrix'
//     // Available on geo coordinate system
//     blurSize?: number
//     pointSize?: number
//     maxOpacity?: number
//     minOpacity?: number
//     data?: (HeatmapDataItemOption | HeatmapDataValue)[]
// }

// upstream: class HeatmapSeriesModel extends SeriesModel<HeatmapSeriesOption>
//   The generic `Opts` is dropped per CONVENTIONS §2 (the dynamic option tree is the `[String: Any]`
//   bag). `open class` to match the port's model style (Series/Component are `open`).
open class HeatmapSeriesModel: SeriesModel {

    // upstream: static readonly type = 'series.heatmap';  /  readonly type = HeatmapSeriesModel.type;
    //   The static drives the instance `type` (inherited `var type { Self.type }` from ComponentModel).
    public override class var type: ComponentFullType { return "series.heatmap" }

    // upstream: static readonly dependencies = ['grid', 'geo', 'calendar', 'matrix'];
    public override class var dependencies: [String] {
        return ["grid", "geo", "calendar", "matrix"]
    }

    // upstream: coordinateSystem: Cartesian2D | Geo | Calendar | Matrix;
    //   (declared on SeriesModel base.)

    // upstream:
    //   getInitialData(option, ecModel): SeriesData {
    //       return createSeriesData(null, this, { generateCoord: 'value' });
    //   }
    open override func getInitialData(_ option: ModelOption?, _ ecModel: GlobalModel?) -> SeriesData? {
        return createSeriesData(nil, self, CreateSeriesDataOpt(generateCoord: "value"))
    }

    // upstream:
    //   preventIncremental() {
    //       const coordSysCreator = CoordinateSystem.get(this.get('coordinateSystem'));
    //       if (coordSysCreator && coordSysCreator.dimensions) {
    //           return coordSysCreator.dimensions[0] === 'lng' && coordSysCreator.dimensions[1] === 'lat';
    //       }
    //   }
    // `CoordinateSystem.get` is the coord-creator registry (core/CoordinateSystemManager.swift).
    // `preventIncremental` is a real `open func` slot on the base `SeriesModel` CLASS BODY
    //   (model/Series.swift), so this `override` is dynamically dispatched. Upstream feature-detects the
    //   optional method (`upstream: progressive && !(seriesModel.preventIncremental && seriesModel.preventIncremental())`);
    //   here `Scheduler.restorePipelines` calls it unconditionally
    //   (`jsTruthy(progressive) && !seriesModel.preventIncremental()`), the base `false` standing in for the
    //   "absent" branch. Same contract as LinesSeries.preventIncremental. Upstream returns undefined (falsy)
    //   when the guard fails; the Swift `false` is the equivalent falsy value.
    open override func preventIncremental() -> Bool {
        guard let coordType = self.get("coordinateSystem") as? String,
              let coordSysCreator = CoordinateSystemManager.get(coordType),
              let dimensions = coordSysCreator.dimensions, dimensions.count >= 2 else {
            return false
        }
        return dimensions[0] == "lng" && dimensions[1] == "lat"
    }

    // upstream: static defaultOption: HeatmapSeriesOption = { ... }
    open override class var defaultOption: ModelOption? {
        return [

            "coordinateSystem": "cartesian2d",

            // zlevel: 0,

            "z": 2.0,

            // Cartesian coordinate system
            // xAxisIndex: 0,
            // yAxisIndex: 0,

            // Geo coordinate system
            "geoIndex": 0.0,

            "blurSize": 30.0,

            "pointSize": 20.0,

            "maxOpacity": 1.0,

            "minOpacity": 0.0,

            "select": [
                "itemStyle": [
                    "borderColor": "#3c3c41"   // tokens.color.primary
                ] as [String: Any]
            ] as [String: Any]
        ] as [String: Any]
    }
}

// export default HeatmapSeriesModel;  -> `open class HeatmapSeriesModel` above.
