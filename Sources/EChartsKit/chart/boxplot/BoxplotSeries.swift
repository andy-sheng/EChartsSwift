// Ported from echarts/src/chart/boxplot/BoxplotSeries.ts — keep in sync with upstream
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
//   import SeriesModel from '../../model/Series';                        -> SeriesModel (model/Series.swift).
//   import {WhiskerBoxCommonMixin} from '../helper/whiskerBoxCommon';    -> chart/helper/whiskerBoxCommon.swift.
//   import { ... option mixins ... } from '../../util/types';            -> util/types.swift (type-only; the
//       dynamic option tree is the `[String: Any]` bag, CONVENTIONS §2).
//   import type Axis2D from '../../coord/cartesian/Axis2D';              -> Axis2D (coord/cartesian/Axis2D.swift).
//   import Cartesian2D from '../../coord/cartesian/Cartesian2D';         -> Cartesian2D (coord/cartesian/Cartesian2D.swift).
//   import { mixin } from 'zrender/src/core/util';                       -> protocol conformance (no runtime mixin).
//   import tokens from '../../visual/tokens';
//       -> visual/tokens.swift; the values are inlined in `defaultOption`.

// ============================================================================
// The following upstream `interface` declarations describe the (dynamic) option tree.
// Per CONVENTIONS §2, the option tree is the `[String: Any]` bag; these types are kept as
// documentation only (the diffable surface) — no Swift types are emitted for them.
// ============================================================================
//
// // [min,  Q1,  median (or Q2),  Q3,  max]
// type BoxplotDataValue = OptionDataValueNumeric[];
// export interface BoxplotStateOption<TCbParams = never> {
//     itemStyle?: ItemStyleOption<TCbParams>
//     label?: SeriesLabelOption
// }
// export interface BoxplotDataItemOption
//     extends BoxplotStateOption, StatesOptionMixin<BoxplotStateOption, ExtraStateOption> {
//     value: BoxplotDataValue
// }
// interface ExtraStateOption {
//     emphasis?: { focus?: DefaultEmphasisFocus; scale?: boolean }
// }
// export interface BoxplotSeriesOption
//     extends SeriesOption<...>, BoxplotStateOption<CallbackDataParams>,
//     SeriesOnCartesianOptionMixin, SeriesEncodeOptionMixin {
//     type?: 'boxplot'
//     coordinateSystem?: 'cartesian2d'
//     layout?: LayoutOrient
//     clip?: boolean;
//     boxWidth?: (string | number)[]    // [min, max] can be percent of band width.
//     data?: (BoxplotDataValue | BoxplotDataItemOption)[]
// }

// upstream: export const SERIES_TYPE_BOXPLOT = 'boxplot';
public let SERIES_TYPE_BOXPLOT = "boxplot"

// upstream: class BoxplotSeriesModel extends SeriesModel<BoxplotSeriesOption>
//   The generic `Opts` is dropped per CONVENTIONS §2 (the dynamic option tree is the `[String: Any]`
//   bag). `open class` to match the port's model style (Series/Component are `open`).
open class BoxplotSeriesModel: SeriesModel, WhiskerBoxCommonMixin {

    // upstream: static readonly type = 'series.' + SERIES_TYPE_BOXPLOT;  /  type = BoxplotSeriesModel.type;
    public override class var type: ComponentFullType { return "series." + SERIES_TYPE_BOXPLOT }

    // upstream: static readonly dependencies = ['xAxis', 'yAxis', 'grid'];
    public override class var dependencies: [String] { return ["xAxis", "yAxis", "grid"] }

    // upstream (instance field): coordinateSystem: Cartesian2D;
    //   The base `SeriesModel.coordinateSystem` is `Any?` (the coord layer is dynamically assigned); the
    //   boxplot layout narrows it to `Cartesian2D` at the call site. No override needed.

    // TODO (upstream)
    // box width represents group size, so dimension should have 'size'.

    /**
     * @see <https://en.wikipedia.org/wiki/Box_plot>
     * The meanings of 'min' and 'max' depend on user,
     * and echarts do not need to know it.
     * @readOnly
     */
    // upstream instance field `defaultValueDimensions = [ {name,defaultTooltip}, ... ]`.
    //   Read by the folded `getInitialData` (was on WhiskerBoxCommonMixin). Each element is a
    //   `CoordDimensionDimsDefItem` (the `{ name, defaultTooltip }` inline object).
    open var defaultValueDimensions: [CoordDimensionDimsDefItem] = [
        CoordDimensionDimsDefItem(name: "min", defaultTooltip: true),
        CoordDimensionDimsDefItem(name: "Q1", defaultTooltip: true),
        CoordDimensionDimsDefItem(name: "median", defaultTooltip: true),
        CoordDimensionDimsDefItem(name: "Q3", defaultTooltip: true),
        CoordDimensionDimsDefItem(name: "max", defaultTooltip: true)
    ]

    // upstream: dimensions: string[];  (populated by createSeriesDataSimply → SeriesData.dimensions)

    // upstream instance field: visualDrawType = 'stroke' as const;
    //   The base `SeriesModel.visualDrawType` is a stored `open var` defaulting to 'fill'; a subclass
    //   field can't re-default a stored property, so it is flipped in the `init` override below
    //   (same pattern ScatterSeries.swift uses for `hasSymbolVisual`).
    open override func `init`(_ option: ModelOption?, _ parentModel: Model? = nil, _ ecModel: GlobalModel? = nil, _ rest: Any...) {
        super.`init`(option, parentModel, ecModel)
        self.visualDrawType = "stroke"
    }

    // upstream: static defaultOption: BoxplotSeriesOption = { ... }
    open override class var defaultOption: ModelOption? {
        return [
            // zlevel: 0,
            "z": 2.0,
            "coordinateSystem": "cartesian2d",
            "legendHoverLink": true,

            // layout: null,
            "clip": true,
            "boxWidth": [7.0, 50.0],

            "itemStyle": [
                "color": "#fff",   // tokens.color.neutral00
                "borderWidth": 1.0
            ] as [String: Any],

            "emphasis": [
                "scale": true,

                "itemStyle": [
                    "borderWidth": 2.0,
                    "shadowBlur": 5.0,
                    "shadowOffsetX": 1.0,
                    "shadowOffsetY": 1.0,
                    "shadowColor": "rgba(0,0,0,0.2)"   // tokens.color.shadow
                ] as [String: Any]
            ] as [String: Any],

            "animationDuration": 800.0
        ] as [String: Any]
    }

    // ========================================================================
    // upstream: mixin(BoxplotSeriesModel, WhiskerBoxCommonMixin, true)  -> chart/helper/whiskerBoxCommon.swift
    // ========================================================================

    // upstream: private _baseAxisDim: string;
    public var _baseAxisDim: String = ""

    // upstream: private _layout: CommonOption['layout'];
    public var _layout: String?

    open override func getInitialData(_ option: ModelOption?, _ ecModel: GlobalModel?) -> SeriesData? {
        return self.whiskerBoxGetInitialData(option, ecModel)
    }

    open override func getBaseAxis() -> Any? {
        return self.whiskerBoxGetBaseAxis()
    }
}

// export default BoxplotSeriesModel;  -> `open class BoxplotSeriesModel` above.
