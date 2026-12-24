// Ported from echarts/src/chart/boxplot/install.ts — keep in sync with upstream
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
//   import { EChartsExtensionInstallRegisters } from '../../extension';       -> see below
//   import BoxplotSeriesModel from './BoxplotSeries';                         -> sibling BoxplotSeries.swift
//   import BoxplotView from './BoxplotView';
//       -> sibling BoxplotView.swift; hosts the BoxPath custom shape.
//   import {boxplotLayoutStageHandler, registerBoxplotAxisHandlers} from './boxplotLayout';
//       -> sibling boxplotLayout.swift
//   import { boxplotTransform } from './boxplotTransform';
//       -> sibling boxplotTransform.swift: the `echarts:boxplot` dataset transform.

// export function install(registers: EChartsExtensionInstallRegisters) { ... }
// The registrars for models, views, layouts and transforms do not exist in this port;
//   core/ECharts.swift performs the registrations. Kept as commented source for diffs:
//
//     export function install(registers) {
//         registers.registerSeriesModel(BoxplotSeriesModel);
//         registers.registerChartView(BoxplotView);
//         registers.registerLayout(boxplotLayoutStageHandler);
//         registers.registerTransform(boxplotTransform);
//
//         registerBoxplotAxisHandlers(registers);
//     }
//
// Where core/ECharts.swift performs them:
//   - registerSeriesModel: `ComponentModel.registerClass(BoxplotSeriesModel.self)` in `installOnce()`
//   - registerChartView:   the `"boxplot"` entry of `_chartViewFactories`
//   - registerLayout:      the `boxplotLayout(ecModel)` call in the layout stage of `ECharts.render()`
//   - registerTransform:   `registerExternalTransform(boxplotTransform)` in `transformInstall`
//                            (component/transform/transformInstall.swift), called by `installOnce()`
//   - registerBoxplotAxisHandlers(registers): `registerBoxplotAxisHandlers(_registers)` in `installOnce()`;
//                            the axis-statistics processor of the bar handlers picks it up.
