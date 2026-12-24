// Ported from echarts/src/chart/candlestick/CandlestickSeries.ts — keep in sync with upstream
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
//   import SeriesModel from '../../model/Series';                    -> SeriesModel (model/Series.swift).
//   import {WhiskerBoxCommonMixin} from '../helper/whiskerBoxCommon';
//     -> chart/helper/whiskerBoxCommon.swift.
//   import { OptionDataValue, ... } from '../../util/types';         -> util/types.swift (type-only surface).
//   import SeriesData from '../../data/SeriesData';                  -> SeriesData (data/SeriesData.swift).
//   import Cartesian2D from '../../coord/cartesian/Cartesian2D';     -> Cartesian2D (coord/cartesian/Cartesian2D.swift).
//   import { BrushCommonSelectorsForSeries } from '../../component/brush/selector';
//     -> `BrushCommonSelectorsForSeries` (component/brush/selector.swift).
//   import { mixin } from 'zrender/src/core/util';                   -> protocol conformance (no runtime mixin).
//   import type Axis2D from '../../coord/cartesian/Axis2D';          -> Axis2D (coord/cartesian/Axis2D.swift).

// upstream: type CandlestickDataValue = OptionDataValue[];
// upstream interfaces `CandlestickItemStyleOption` / `CandlestickStateOption` /
//   `CandlestickDataItemOption` / `ExtraStateOption` / `CandlestickSeriesOption` describe the dynamic
//   option shape; per CONVENTIONS §2 the option tree is the dynamic `[String: Any]` bag (accessed via
//   `Model.get`), so no standalone Swift structs are emitted (mirrors BaseBarSeries.swift). The key
//   fields (itemStyle.color/color0/borderColor/borderColor0/borderColorDoji, layout, clip, barWidth,
//   large, ...) are read by name in candlestickLayout/candlestickVisual.

// upstream: export const SERIES_TYPE_CANDLESTICK = 'candlestick';
public let SERIES_TYPE_CANDLESTICK = "candlestick"

// upstream: class CandlestickSeriesModel extends SeriesModel<CandlestickSeriesOption>
open class CandlestickSeriesModel: SeriesModel, WhiskerBoxCommonMixin {

    // upstream: static readonly type = 'series.' + SERIES_TYPE_CANDLESTICK; readonly type = ...
    open override class var type: ComponentFullType { return "series." + SERIES_TYPE_CANDLESTICK }

    // upstream: static readonly dependencies = ['xAxis', 'yAxis', 'grid'];
    open override class var dependencies: [String] { return ["xAxis", "yAxis", "grid"] }

    // upstream: coordinateSystem: Cartesian2D;   (narrows the inherited `Any?`; downcast at use sites).

    // upstream: dimensions: string[];   (assigned by SeriesData; not stored here.)

    // upstream:
    //   defaultValueDimensions = [
    //       {name: 'open', defaultTooltip: true}, {name: 'close', defaultTooltip: true},
    //       {name: 'lowest', defaultTooltip: true}, {name: 'highest', defaultTooltip: true}
    //   ];
    // (This is the `WhiskerBoxCommonMixin.defaultValueDimensions` slot; supplied by the concrete series.)
    open var defaultValueDimensions: [CoordDimensionDimsDefItem] = [
        CoordDimensionDimsDefItem(name: "open", defaultTooltip: true),
        CoordDimensionDimsDefItem(name: "close", defaultTooltip: true),
        CoordDimensionDimsDefItem(name: "lowest", defaultTooltip: true),
        CoordDimensionDimsDefItem(name: "highest", defaultTooltip: true)
    ]

    // upstream: static defaultOption: CandlestickSeriesOption = { ... }
    open override class var defaultOption: ModelOption? {
        return [
            // zlevel: 0,
            "z": 2.0,
            "coordinateSystem": "cartesian2d",
            "legendHoverLink": true,

            // xAxisIndex: 0,
            // yAxisIndex: 0,

            "layout": NSNull(),  // 'horizontal' or 'vertical'

            "clip": true,

            "itemStyle": [
                "color": "#eb5454",       // positive
                "color0": "#47b262",      // negative
                "borderColor": "#eb5454",
                "borderColor0": "#47b262",
                "borderColorDoji": NSNull(),  // when close === open
                // borderColor: '#d24040',
                // borderColor0: '#398f4f',
                "borderWidth": 1.0
            ] as [String: Any],

            "emphasis": [
                "itemStyle": [
                    "borderWidth": 2.0
                ] as [String: Any]
            ] as [String: Any],

            "barMaxWidth": NSNull(),
            "barMinWidth": NSNull(),
            "barWidth": NSNull(),

            "large": true,
            "largeThreshold": 600.0,

            "progressive": 3e3,
            "progressiveThreshold": 1e4,
            "progressiveChunkMode": "mod",

            "animationEasing": "linear",
            "animationDuration": 300.0
        ] as [String: Any]
    }

    /**
     * Get dimension for shadow in dataZoom
     * @return dimension name
     */
    // upstream: getShadowDim() { return 'open'; }
    open func getShadowDim() -> String {
        return "open"
    }

    // upstream:
    //   brushSelector(dataIndex, data, selectors): boolean {
    //       const itemLayout = data.getItemLayout(dataIndex);
    //       return itemLayout && selectors.rect(itemLayout.brushRect);
    //   }
    //   `itemLayout.brushRect` is the per-candle hit rect written by candlestickLayout.
    open override var brushSelector: BrushSelectorFn? {
        return { dataIndex, data, selectors, _ in
            guard let itemLayout = data.getItemLayout(dataIndex) as? CandlestickItemLayout else {
                return false
            }
            return selectors.rect(itemLayout.brushRect)
        }
    }

    // ========================================================================
    // upstream: mixin(CandlestickSeriesModel, WhiskerBoxCommonMixin, true)  -> chart/helper/whiskerBoxCommon.swift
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

// export default CandlestickSeriesModel;  -> `open class CandlestickSeriesModel` above.

// SeriesModel.registerClass(CandlestickSeriesModel) is a side-effecting import-time registration upstream;
//   Swift has no import-time hook. ECharts.swift registers the class itself.
