// Ported from echarts/src/chart/lines/install.ts — keep in sync with upstream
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
//   import { EChartsExtensionInstallRegisters } from '../../extension';   -> the registration is in core/ECharts.swift.
//   import LinesView from './LinesView';
//       -> chart/lines/LinesView.swift.
//   import LinesSeriesModel from './LinesSeries';                         -> sibling LinesSeries.swift.
//   import linesLayout from './linesLayout';                             -> sibling linesLayout.swift.
//   import linesVisual from './linesVisual';
//       -> sibling linesVisual.swift. Upstream's stage writes NO color: `reset` normalizes
//          `get('symbol')`/`get('symbolSize')` into pairs and stores
//          `data.setVisual('fromSymbol'/'toSymbol'/'fromSymbolSize'/'toSymbolSize', …)`, then returns a
//          per-item `dataEach` (only when `data.hasItemOption`) writing the same four via `setItemVisual`.
//          Those four visuals feed the endpoint symbol markers of `ECLine`; a polyline has none.
//          The palette stroke color comes from the shared dataColorPaletteTask / visual+style stage
//          (lineStyle → stroke), exactly as for the line chart — NOT from linesVisual.

// export function install(registers: EChartsExtensionInstallRegisters) { ... }
// The registration is in core/ECharts.swift, see INTEGRATION SURFACE below.
//
//     export function install(registers) {
//         registers.registerChartView(LinesView);
//         registers.registerSeriesModel(LinesSeriesModel);
//         registers.registerLayout(linesLayout);
//         registers.registerVisual(linesVisual);
//     }
//
// INTEGRATION SURFACE (in core/ECharts.swift):
//   - registerSeriesModel: `ComponentModel.registerClass(LinesSeriesModel.self)` inside `installOnce()`
//                                                                (chart/lines/LinesSeries.swift)
//   - registerChartView:   `"lines": { LinesView() },` — an entry in the `_chartViewFactories` stored
//                          property's dictionary literal, NOT in `installOnce()`
//                                                                (chart/lines/LinesView.swift)
//   - registerLayout:      `runSeriesStageHandler(linesLayout, ecModel, api)` in the LAYOUT section of
//                          `render()`                            (chart/lines/linesLayout.swift)
//   - registerVisual:      `runSeriesStageHandler(linesVisual, ecModel, api)` immediately after the
//                          `linesLayout` call in the LAYOUT section of `render()` (same direct-drive
//                          convention as candlestickVisual/treemapVisual)
//                                                                (chart/lines/linesVisual.swift)
