// Ported from echarts/src/chart/sankey/install.ts — keep in sync with upstream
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
//   import { EChartsExtensionInstallRegisters } from '../../extension';       -> ECharts.installOnce.
//   import SankeyView from './SankeyView';
//       -> sibling SankeyView.swift.
//   import SankeySeriesModel, { SERIES_TYPE_SANKEY } from './SankeySeries';   -> sibling SankeySeries.swift.
//   import { COMPONENT_MAIN_TYPE_SERIES, Payload } from '../../util/types';   -> util/types.swift.
//   import GlobalModel from '../../model/Global';                             -> GlobalModel (model/Global.swift).
//   import { registerRoamActionSimply } from '../../component/helper/roamHelper';
//       -> component/helper/roamHelper.swift, called by `installSankeyAction` (sankeyAction.swift).
//   import { sankeyLayoutStageHandler } from './sankeyLayout';
//       -> sibling sankeyLayout.swift.
//   import { sankeyVisualStageHandler } from './sankeyVisual';                -> sibling sankeyVisual.swift.

// interface SankeyDragNodePayload extends Payload { localX: number; localY: number }
//   type-only payload shape for the `dragNode` action (implemented in sankeyAction.swift installSankeyAction).

// export function install(registers: EChartsExtensionInstallRegisters) { ... }
// The registrations are in ECharts.installOnce; the `dragNode` action and `registerRoamActionSimply` are in
//   `installSankeyAction` (sankeyAction.swift). Preserved as commented source for the diffable surface:
//
//     export function install(registers) {
//         registers.registerChartView(SankeyView);                // -> SankeyView (SankeyView.swift)
//         registers.registerSeriesModel(SankeySeriesModel);       // -> SankeySeriesModel (SankeySeries.swift)
//
//         registers.registerLayout(sankeyLayoutStageHandler);     // -> sankeyLayoutStageHandler (sankeyLayout.swift)
//         registers.registerVisual(sankeyVisualStageHandler);     // -> sankeyVisualStageHandler (sankeyVisual.swift)
//
//         registers.registerAction({
//             type: 'dragNode',
//             event: 'dragnode',
//             // here can only use 'update' now, other value is not support in echarts.
//             update: 'update'
//         }, function (payload: SankeyDragNodePayload, ecModel: GlobalModel) {
//             ecModel.eachComponent({
//                 mainType: COMPONENT_MAIN_TYPE_SERIES,
//                 subType: SERIES_TYPE_SANKEY,
//                 query: payload
//             }, function (seriesModel: SankeySeriesModel) {
//                 seriesModel.setNodePosition(payload.dataIndex, [payload.localX, payload.localY]);
//             });
//         });
//
//         registerRoamActionSimply(registers, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_SANKEY);
//     }
