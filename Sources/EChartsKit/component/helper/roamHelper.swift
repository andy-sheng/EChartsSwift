// Ported from echarts/src/component/helper/roamHelper.ts — keep in sync with upstream.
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

/**
 * An abstraction for some similar impl in roaming.
 *
 * Require action like `registerRoamActionSimply`.
 */
public func updateRoamControllerSimply(
    // `RoamHostComponentOrSeries` upstream.
    _ componentOrSeries: ComponentModel,
    _ api: ExtensionAPI,
    _ controller: RoamController,

    // Can use `createIsInSelfByPointerCheckerEl`
    _ isInSelf: @escaping (ElementEvent, Double, Double) -> Bool,
    _ clipRect: BoundingRect?,

    _ extraOnRoam: ((_ roamOp: String) -> Void)? = nil,
    _ roamTypeDefault: Any? = nil,
    _ geoBackwardCompat: Bool = false
) {
    guard getOwnRoamViewCoordSys(componentOrSeries) != nil else {
        controller.disable()
        return
    }

    // retrieve2(componentOrSeries.get('roam'), roamTypeDefault)
    let roam = componentOrSeries.get("roam")

    controller.enable(
        // NOTE:
        //  If roamTypeDefault is null/undefined, roamType will be set as true.
        // PENDING:
        //  In MapSeries case, it has long been retrieving `roam` option from the first MapSeries
        //  that are not filtered out by a legend. But that requires `roam: true` to be set in all
        //  MapSeries option, otherwise if a legend hides the `roam: true` MapSeries, the map can
        //  not be roamed unexpectedly.
        util.isNull(roam) ? roamTypeDefault : roam,
        RoamOption(
            component: componentOrSeries,
            api: api,
            isInSelf: isInSelf,
            isInClip: { _, x, y in
                return clipRect == nil || clipRect!.contain(x, y)
            },
            roamTrigger: componentOrSeries.get("roamTrigger") as? String
        )
    )

    // note (ownership, PORTING §17): not the model itself, the controller stores the two listeners below.
    let mainType = componentOrSeries.mainType
    let subType = componentOrSeries.subType
    let id = componentOrSeries.id

    func dispatchAction(_ extra: [String: Any]) {
        var payload = payloadDisableAnimation(
            Payload(type: makeViewCoordSysActionType(mainType, subType, ROAM_ACTION_TYPE_SUFFIX))
        )
        payload.other = extra
        if geoBackwardCompat {
            payload.other["componentType"] = mainType
        }
        // Like `seriesId`, `geoId`.
        payload.other[mainType + "Id"] = id

        api.dispatchAction(payload)
    }

    controller
        .off("pan")
        .off("zoom")
        // NOTICE: 'pan' and 'zoom' listener should do nothing except `api.dispatchAction`,
        // the rest logic should be performed in the action handler and `updateTransform`;
        // otherwise, it can cause inconsistency if users trigger this action explicitly.
        .on("pan", { event in
            extraOnRoam?("pan")
            dispatchAction([
                "dx": event.dx,
                "dy": event.dy
            ])
        })
        .on("zoom", { event in
            extraOnRoam?("zoom")
            dispatchAction([
                "zoom": event.scale,
                "originX": event.originX,
                "originY": event.originY
            ])
        })
}

public func createIsInSelfByPointerCheckerEl(
    _ pointerCheckerEl: Group
) -> (ElementEvent, Double, Double) -> Bool {
    // note (ownership, PORTING §17): weak. A view owns the element and the controller that stores this closure.
    return { [weak pointerCheckerEl] _, x, y in
        guard let pointerCheckerEl = pointerCheckerEl, let rect = pointerCheckerEl.getBoundingRect() else {
            return false
        }
        let tmpRectCII = rect.clone()
        tmpRectCII.applyTransform(pointerCheckerEl.getComputedTransform())
        return tmpRectCII.contain(x, y)
    }
}

public func registerRoamActionSimply(
    _ registers: EChartsExtensionInstallRegisters,
    _ mainType: ComponentMainType,
    _ subType: ComponentSubType?,
    // 'none' upstream, for all of them. GraphView does not support that, see the registration in `ECharts`.
    _ update: String = "none"
) {
    let actionType = makeViewCoordSysActionType(mainType, subType, ROAM_ACTION_TYPE_SUFFIX)

    var info = ActionInfo(type: actionType)
    info.event = actionType
    // If `mainType` is a coord sys, 'update:' should be 'updateTransform' to
    // broadcast the update. But currently there is no such case required.
    // If 'updateTransform' is used, the owner of VIEW_COORD_SYS update firstly
    // in the action handler as follows, and then series and components laid
    // out on this VIEW_COORD_SYS update in `View['updateTransform']`.
    info.update = update
    registerAction(info) { payload, ecModel, api in
        ecModel.eachComponent(
            model.makeQueryConditionKindA(payload, mainType, subType),
            { componentOrSeries, _ in
                ownRoamModelCoordSysUpdateInAction(RoamPayload(payload), componentOrSeries)
                ownRoamViewUpdateDirectlyInAction(payload, componentOrSeries, ecModel, api)
            }
        )
        return nil
    }
}

private func makeViewCoordSysActionType(
    _ mainType: ComponentMainType,
    _ subType: ComponentSubType?,
    _ suffix: String
) -> String {
    // e.g. 'treeRoam', 'sankeyRoam', 'geoRoam'
    return (
        mainType != COMPONENT_MAIN_TYPE_SERIES ? mainType
        : subType == "map" ? "geo" // Historical setting.
        : (subType ?? "")
    ) + suffix
}

public func isRoamPayloadHasZoom(_ payload: RoamPayload) -> Bool {
    return payload.zoom != nil
}

public func createViewCoordSysSimply(
    _ componentOrSeries: ComponentModel,
    _ api: ExtensionAPI,
    // VIEW_COORD_SYS DataRect init:
    _ x: Double,
    _ y: Double,
    _ width: Double,
    _ height: Double,
    // VIEW_COORD_SYS ViewRect init:
    // Use DataRect by default, which means DataRect is in pixel space.
    _ viewRect: RectLike? = nil
) -> View {
    let viewCoordSys = View(
        nil,
        useLegacyViewCoordSysCenterBase(componentOrSeries.ecModel, api)
    )

    viewCoordSysSetBoundingRect(viewCoordSys, x, y, width, height)

    if let viewRect = viewRect {
        viewCoordSysSetViewRect(viewCoordSys, viewRect.x, viewRect.y, viewRect.width, viewRect.height)
    }
    else {
        viewCoordSysSetViewRect(viewCoordSys, x, y, width, height)
    }

    viewCoordSysSetRoamOptionFromModel(viewCoordSys, componentOrSeries)

    return viewCoordSys
}
