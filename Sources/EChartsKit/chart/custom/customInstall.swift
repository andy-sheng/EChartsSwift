// Ported from echarts/src/chart/custom/install.ts — keep in sync with upstream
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
//   import CustomSeriesModel from './CustomSeries';                       -> sibling CustomSeries.swift.
//   import CustomChartView from './CustomView';                          -> sibling CustomView.swift.

// export function install(registers: EChartsExtensionInstallRegisters) {
//     registers.registerChartView(CustomChartView);
//     registers.registerSeriesModel(CustomSeriesModel);
// }
// The registration is in core/ECharts.swift:
//     - ComponentModel.registerClass(CustomSeriesModel.self)      // registerSeriesModel(CustomSeriesModel)
//     - _chartViewFactories["custom"] = { CustomView() }          // registerChartView(CustomChartView)
//   Preserved as commented source for the diffable surface:
//
//     export function install(registers) {
//         registers.registerChartView(CustomChartView);
//         registers.registerSeriesModel(CustomSeriesModel);
//     }
