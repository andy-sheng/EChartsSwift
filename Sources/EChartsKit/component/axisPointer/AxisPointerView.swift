// Ported from echarts/src/component/axisPointer/AxisPointerView.ts — keep in sync with upstream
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

// upstream imports (resolved to the ported modules):
// import * as globalListener from './globalListener';        -> globalListener.swift (same module)
// import ComponentView from '../../view/Component';           -> view/ComponentView.swift
// import AxisPointerModel from './AxisPointerModel';          -> AxisPointerModel.swift (same module)
// import GlobalModel from '../../model/Global';               -> model/Global.swift
// import ExtensionAPI from '../../core/ExtensionAPI';         -> core/ExtensionAPI.swift
// import TooltipModel from '../tooltip/TooltipModel';         -> component/tooltip/TooltipModel.swift

// upstream: class AxisPointerView extends ComponentView { static type = 'axisPointer'; ... }
public final class AxisPointerView: ComponentView {

    // static type = 'axisPointer' as const;
    public static let type = "axisPointer"
    // type = AxisPointerView.type;
    public let type = "axisPointer"

    public override init() {
        super.init()
    }

    public override func render(
        _ globalAxisPointerModel: ComponentModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ payload: Payload
    ) {
        let globalTooltipModel = ecModel.getComponent("tooltip")
        // const triggerOn = globalAxisPointerModel.get('triggerOn')
        //     // mousewheel can change view by dataZoom.
        //     || (globalTooltipModel && globalTooltipModel.get('triggerOn') || 'mousemove|click|mousewheel');
        let ownTriggerOn = globalAxisPointerModel.get("triggerOn")
        let tooltipTriggerOn = globalTooltipModel?.get("triggerOn")
        let triggerOn = (number.jsTruthy(ownTriggerOn) ? ownTriggerOn as? String : nil)
            ?? (number.jsTruthy(tooltipTriggerOn) ? tooltipTriggerOn as? String : nil)
            ?? "mousemove|click|mousewheel"

        // Register global listener in AxisPointerView to enable
        // AxisPointerView to be independent to Tooltip.
        globalListener.register("axisPointer", api, { currTrigger, e, dispatchAction in
            // If 'none', it is not controlled by mouse totally.
            if triggerOn != "none"
                && (currTrigger == "leave" || triggerOn.contains(currTrigger)) {
                var payload = Payload(type: "updateAxisPointer")
                payload.other["currTrigger"] = currTrigger
                if let e = e {
                    payload.other["x"] = e.offsetX
                    payload.other["y"] = e.offsetY
                }
                dispatchAction(payload)
            }
        })
    }

    // upstream: remove(ecModel, api) { globalListener.unregister('axisPointer', api); }
    //   `ComponentView` declares no `remove` here, and the driver never calls it.

    public override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        globalListener.unregister("axisPointer", api)
    }
}

// export default AxisPointerView;  -> `final class AxisPointerView` above.
