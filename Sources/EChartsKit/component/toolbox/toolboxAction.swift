// Ported from echarts/src/component/toolbox/feature/Restore.ts + MagicType.ts (the action registrations) +
// core/echarts.ts's `restore` action registration — keep in sync with upstream.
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

// upstream:
//   - core/echarts.ts `registerAction({ type: 'restore', event: 'restore', update: 'prepareAndUpdate' },
//       function (payload, ecModel) { ecModel.resetOption('recreate'); })`
//   - MagicType.ts `registerAction({ type: 'changeMagicType', event: 'magicTypeChanged', update:
//       'prepareAndUpdate' }, function (payload, ecModel) { ecModel.mergeOption(payload.newOption); })`
//
// Like installBrushAction, this only registers the actions. `update: 'prepareAndUpdate'` collapses to the
// full `update()` that the driver runs after the handler: resetOption / mergeOption mutate the live ecModel
// in place, then the pipeline re-renders.
public func installToolboxActions(_ registers: EChartsExtensionInstallRegisters) {
    _ = registers

    // registerAction({type:'restore', event:'restore', update:'prepareAndUpdate'}, handler)
    var restoreInfo = ActionInfo(type: "restore")
    restoreInfo.event = "restore"
    restoreInfo.update = "prepareAndUpdate"
    registerAction(restoreInfo) { _, ecModel, _ in
        // ecModel.resetOption('recreate') — re-mount the OptionManager's base-option backup, discarding
        //   every interactive change (dataZoom window, magicType swap, …).
        _ = ecModel.resetOption("recreate")
        return nil
    }

    // component/helper/interactionMutex.ts self-registers `takeGlobalCursor` at module load
    //   (`registerAction({type:'takeGlobalCursor', event:'globalCursorTaken', update:'update'}, noop)`).
    //   The handler is a no-op: the payload is consumed by the `render` of the toolbox DataZoom feature and of
    //   BrushView, which enable their BrushController.
    var cursorInfo = ActionInfo(type: "takeGlobalCursor")
    cursorInfo.event = "globalCursorTaken"
    cursorInfo.update = "update"
    registerAction(cursorInfo) { _, _, _ in nil }

    // registerAction({type:'changeMagicType', event:'magicTypeChanged', update:'prepareAndUpdate'}, handler)
    var magicInfo = ActionInfo(type: "changeMagicType")
    magicInfo.event = "magicTypeChanged"
    magicInfo.update = "prepareAndUpdate"
    registerAction(magicInfo) { payload, ecModel, _ in
        // ecModel.mergeOption(payload.newOption)
        if let newOption = payload.other["newOption"] as? [String: Any] {
            ecModel.mergeOption(newOption)
        }
        return nil
    }

    var dataViewInfo = ActionInfo(type: "changeDataView")
    dataViewInfo.event = "dataViewChanged"
    dataViewInfo.update = "prepareAndUpdate"
    registerAction(dataViewInfo) { payload, ecModel, _ in
        if let newOption = payload.other["newOption"] as? [String: Any] {
            ecModel.mergeOption(newOption)
        }
        return nil
    }
}
