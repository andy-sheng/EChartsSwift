// Ported from echarts/src/chart/tree/treeAction.ts — keep in sync with upstream.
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
//   import {registerRoamActionSimply} from '../../component/helper/roamHelper';
//       -> component/helper/roamHelper.swift.
//   import { COMPONENT_MAIN_TYPE_SERIES, Payload } from '../../util/types';   -> Payload (util/types.swift).
//   import TreeSeriesModel, { SERIES_TYPE_TREE } from './TreeSeries';         -> siblings.
//   import { EChartsExtensionInstallRegisters } from '../../extension';       -> EChartsExtensionInstallRegisters.

// upstream: export interface TreeExpandAndCollapsePayload extends Payload { dataIndex: number }
//   The port carries `dataIndex` (and the `seriesId` query) on the dynamic `Payload.other` bag.

// upstream: export function installTreeAction(registers: EChartsExtensionInstallRegisters)
public func installTreeAction(_ registers: EChartsExtensionInstallRegisters) {
    _ = registers

    // registers.registerAction({ type: 'treeExpandAndCollapse', event: 'treeExpandAndCollapse',
    //     update: 'update' }, function (payload, ecModel) { ... })
    //   `registerAction` is module-level, so `registers` is not used. `update:'update'` collapses to the full
    //   `update()` the driver runs after the handler (which re-runs treeLayout, so a now-collapsed subtree's
    //   nodes lose their layout and stop rendering — the symbolNeedsDraw gate in TreeView drops them).
    var info = ActionInfo(type: "treeExpandAndCollapse")
    info.event = "treeExpandAndCollapse"
    info.update = "update"
    registerAction(info) { payload, ecModel, _ in
        // upstream: ecModel.eachComponent({ mainType: COMPONENT_MAIN_TYPE_SERIES, subType: SERIES_TYPE_TREE,
        //     query: payload }, function (seriesModel: TreeSeriesModel) { ... })
        guard let dataIndex = number.optionInt(payload.other["dataIndex"]) else { return nil }

        ecModel.eachComponent(
            QueryConditionKindA(mainType: "series", query: payload.other, subType: SERIES_TYPE_TREE)
        ) { s, _ in
            guard let seriesModel = s as? TreeSeriesModel else { return }

            // const tree = seriesModel.getData().tree;
            // const node = tree.getNodeByDataIndex(dataIndex);
            // node.isExpand = !node.isExpand;
            // upstream also collapses the virtual root, which is not drawn, and fails in the layout.
            guard let node = seriesModel.getData().tree?.getNodeByDataIndex(dataIndex), node.parentNode != nil
            else { return }
            node.isExpand = !node.isExpand
        }
        return nil
    }

    // registerRoamActionSimply(registers, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_TREE);
    registerRoamActionSimply(registers, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_TREE)
}
