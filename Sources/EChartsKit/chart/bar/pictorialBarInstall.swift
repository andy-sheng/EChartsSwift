// Ported from echarts/src/chart/bar/installPictorialBar.ts — keep in sync with upstream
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
//   import { EChartsExtensionInstallRegisters } from '../../extension';
//   import PictorialBarView from './PictorialBarView';                 -> sibling PictorialBarView.swift.
//   import PictorialBarSeriesModel from './PictorialBarSeries';        -> sibling PictorialBarSeries.swift.
//   import { createProgressiveLayout, createCrossSeriesLayoutHandler, registerBarGridAxisHandlers }
//       from '../../layout/barGrid';                                   -> layout/barGrid.swift.
//   import { SERIES_TYPE_PICTORIAL_BAR } from '../../layout/barCommon';  -> layout/barCommon.swift.

// export function install(registers) { ... }
// The driver does the registration (core/ECharts.swift, same convention as boxplotInstall.swift), see
//   INTEGRATION SURFACE below. Preserved as commented source for the diffable surface:
//
//     export function install(registers) {
//         registers.registerChartView(PictorialBarView);
//         registers.registerSeriesModel(PictorialBarSeriesModel);
//
//         registers.registerLayout(
//             registers.PRIORITY.VISUAL.LAYOUT, createCrossSeriesLayoutHandler(SERIES_TYPE_PICTORIAL_BAR)
//         );
//         // Do layout after other overall layout, which can prepare some information.
//         registers.registerLayout(
//             registers.PRIORITY.VISUAL.PROGRESSIVE_LAYOUT, createProgressiveLayout(SERIES_TYPE_PICTORIAL_BAR)
//         );
//
//         registerBarGridAxisHandlers(registers);
//     }
//
// INTEGRATION SURFACE (core/ECharts.swift; bullets in upstream `install()` order):
//   - registerChartView:   `_chartViewFactories["pictorialBar"]`
//   - registerSeriesModel: `ComponentModel.registerClass(PictorialBarSeriesModel.self)` in `installOnce()`
//   - registerLayout(PRIORITY.VISUAL.LAYOUT): `ECharts._pictorialBarLayoutHandler`
//   - registerLayout(PRIORITY.VISUAL.PROGRESSIVE_LAYOUT): `ECharts._pictorialBarProgressiveLayoutHandler`,
//                          run right after the cross-series handler. For the guard around both and the order
//                          of the layout stages see the notes at the `if` in the layout stage.
//   - registerBarGridAxisHandlers(registers): called once from the bar wiring, it registers BOTH the "bar"
//                          and the "pictorialBar" axis handlers.
