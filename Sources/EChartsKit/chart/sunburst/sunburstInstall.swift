// Ported from echarts/src/chart/sunburst/install.ts — keep in sync with upstream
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
//   import { EChartsExtensionInstallRegisters } from '../../extension';       -> not used, see below.
//   import SunburstView from './SunburstView';                               -> SunburstView.swift.
//   import SunburstSeriesModel from './SunburstSeries';                      -> SunburstSeries.swift.
//   import { sunburstVisualStageHandler } from './sunburstVisual';           -> sunburstVisual.swift.
//   import { installSunburstAction } from './sunburstAction';                -> sunburstAction.swift.
//   import { sunburstLayoutStageHandler } from './sunburstLayout';           -> sunburstLayout.swift.

// export function install(registers: EChartsExtensionInstallRegisters) { ... }
// core/ECharts.swift performs these registrations (`installOnce()`), and runs the layout and the visual
//   stage itself: the visual one before `performVisualMapStage`, so a visualMap-mapped color is not
//   overwritten by the palette fill (upstream priority: VISUAL.CHART 3000 < COMPONENT 4000).
//
//     export function install(registers) {
//         registers.registerChartView(SunburstView);
//         registers.registerSeriesModel(SunburstSeriesModel);
//         registers.registerLayout(sunburstLayoutStageHandler);
//         registers.registerVisual(sunburstVisualStageHandler);
//         installSunburstAction(registers);
//     }
