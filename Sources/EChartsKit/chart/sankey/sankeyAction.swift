// Ported from echarts/src/chart/sankey/install.ts (the inline `dragNode` action) — keep in sync with upstream.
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

// upstream imports (chart/sankey/install.ts):
//   import {registerRoamActionSimply} from '../../component/helper/roamHelper';
//       -> component/helper/roamHelper.swift.
//   import { COMPONENT_MAIN_TYPE_SERIES, Payload } from '../../util/types';   -> Payload (util/types.swift).
//   import SankeySeriesModel, { SERIES_TYPE_SANKEY } from './SankeySeries';   -> sibling SankeySeries.swift.
//   import { EChartsExtensionInstallRegisters } from '../../extension';       -> EChartsExtensionInstallRegisters.

// upstream: interface SankeyDragNodePayload extends Payload { localX: number; localY: number }
//   The port carries `dataIndex` / `localX` / `localY` (+ the `seriesId` query) on the dynamic `Payload.other` bag.

// upstream: the `dragNode` action + roam action are registered inline inside `install(registers)`. Mirrored
//   as an `installSankeyAction` helper (same shape as `installTreeAction`), invoked from ECharts.installOnce.
public func installSankeyAction(_ registers: EChartsExtensionInstallRegisters) {
    _ = registers

    // registers.registerAction({ type: 'dragNode', event: 'dragnode', update: 'update' },
    //     function (payload, ecModel) { ... })
    //   The re-render after the handler reads each node's `localX`/`localY` (kept by setNodePosition below),
    //   so the dragged node moves and its edges follow.
    var info = ActionInfo(type: "dragNode")
    info.event = "dragnode"
    info.update = "update"
    registerAction(info) { payload, ecModel, _ in
        // upstream: ecModel.eachComponent({ mainType: COMPONENT_MAIN_TYPE_SERIES, subType: SERIES_TYPE_SANKEY,
        //     query: payload }, function (seriesModel: SankeySeriesModel) {
        //         seriesModel.setNodePosition(payload.dataIndex, [payload.localX, payload.localY]); });
        guard let dataIndex = number.optionInt(payload.other["dataIndex"]) else { return nil }
        let localX = number.optionNumber(payload.other["localX"]) ?? 0
        let localY = number.optionNumber(payload.other["localY"]) ?? 0

        ecModel.eachComponent(
            QueryConditionKindA(mainType: "series", query: payload.other, subType: SERIES_TYPE_SANKEY)
        ) { s, _ in
            guard let seriesModel = s as? SankeySeriesModel else { return }
            // seriesModel.setNodePosition(payload.dataIndex, [payload.localX, payload.localY]);
            seriesModel.setNodePosition(dataIndex, [localX, localY])
        }
        return nil
    }

    // registerRoamActionSimply(registers, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_SANKEY);
    registerRoamActionSimply(registers, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_SANKEY)
}
