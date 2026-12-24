// Ported from echarts/src/component/dataZoom/roams.ts — keep in sync with upstream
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

// Only create one roam controller for each coordinate system.
// one roam controller might be referred by two inside data zoom
// components (for example, one for x and one for y). When user
// pan or zoom, only dispatch one action for those data zoom
// components.

import ZRenderKit

// upstream imports:
//   import RoamController, { RoamOption } from '../../component/helper/RoamController';
//   import * as throttleUtil from '../../util/throttle';             -> `throttleUtil`
//   import { makeInner } from '../../util/model';                    -> `model.makeInner`
//   import { Dictionary, RoamOptionMixin, ZRElementEvent } from '../../util/types';
//   import ExtensionAPI from '../../core/ExtensionAPI';              -> `ExtensionAPI`
//   import InsideZoomModel from './InsideZoomModel';                 -> `InsideZoomModel` (sibling)
//   import { each, curry, Curry1, HashMap, createHashMap, retrieve2 } from 'zrender/src/core/util';
//   import { DataZoomPayloadBatchItem, collectReferCoordSysModelInfo,
//       DataZoomCoordSysMainType, DataZoomReferCoordSysInfo } from './helper'; -> dataZoomHelper.swift
//   import { CoordinateSystemHostModel } from '../../coord/CoordinateSystem';
//   import { DataZoomGetRangeHandlers } from './InsideZoomView';
//   import { EChartsExtensionInstallRegisters } from '../../extension';

private final class DataZoomInfo {
    var getRange: DataZoomGetRangeHandlers?
    // note (ownership): weak, like `CoordSysRecord.model`.
    weak var model: InsideZoomModel?
    let dzReferCoordSysInfo: DataZoomReferCoordSysInfo

    init(dzReferCoordSysInfo: DataZoomReferCoordSysInfo, model: InsideZoomModel) {
        self.dzReferCoordSysInfo = dzReferCoordSysInfo
        self.model = model
    }
}

private final class CoordSysRecord {
    // key: dataZoom.uid
    var dataZoomInfoMap: HashMap<DataZoomInfo>?
    // note (ownership): the records hang on the api in a side table, so they must not keep the chart alive.
    weak var model: ComponentModel?     // CoordinateSystemHostModel
    let uid: String                     // `model.uid`
    // count: number
    // coordId: string
    let controller: RoamController
    // a throttled Swift function has no arguments (see util/throttle.swift), so the batch of the last
    //   call is kept here. As upstream, a call before the action was dispatched replaces the earlier batch.
    var batch: [PayloadItem] = []
    var dispatchAction: ThrottledFunction?

    init(model: ComponentModel, controller: RoamController) {
        self.model = model
        self.uid = model.uid
        self.controller = controller
    }
}


// const inner = makeInner<{
//     // key: coordSysModel.uid
//     coordSysRecordMap: HashMap<CoordSysRecord, string>;
// }, ExtensionAPI>();
private final class RoamsInnerStore {
    var coordSysRecordMap: HashMap<CoordSysRecord>?
}
private let inner: (ExtensionAPI) -> RoamsInnerStore = model.makeInner { RoamsInnerStore() }

// `import * as roams from './roams'` -> a namespace.
enum roams {

    static func setViewInfoToCoordSysRecord(
        _ api: ExtensionAPI,
        _ dataZoomModel: InsideZoomModel,
        _ getRange: DataZoomGetRangeHandlers
    ) {
        inner(api).coordSysRecordMap?.each { coordSysRecord, _ in
            if let dzInfo = coordSysRecord.dataZoomInfoMap?.get(dataZoomModel.uid) {
                dzInfo.getRange = getRange
            }
        }
    }

    static func disposeCoordSysRecordIfNeeded(_ api: ExtensionAPI, _ dataZoomModel: InsideZoomModel) {
        guard let coordSysRecordMap = inner(api).coordSysRecordMap else { return }
        coordSysRecordMap.each { coordSysRecord, _ in
            if let dataZoomInfoMap = coordSysRecord.dataZoomInfoMap {
                let dzUid = dataZoomModel.uid
                if dataZoomInfoMap.hasKey(dzUid) {
                    dataZoomInfoMap.removeKey(dzUid)
                    if dataZoomInfoMap.keys().isEmpty {
                        disposeCoordSysRecord(coordSysRecordMap, coordSysRecord)
                    }
                }
            }
        }
    }
}

private func disposeCoordSysRecord(
    _ coordSysRecordMap: HashMap<CoordSysRecord>,
    _ coordSysRecord: CoordSysRecord
) {
    coordSysRecordMap.removeKey(coordSysRecord.uid)
    // upstream lets a throttled action still be dispatched after this.
    coordSysRecord.dispatchAction = throttleUtil.clear(coordSysRecord.dispatchAction)
    coordSysRecord.controller.dispose()
}

private func createCoordSysRecord(
    _ api: ExtensionAPI, _ zr: ZRender, _ coordSysModel: ComponentModel
) -> CoordSysRecord {
    // These init props will never change after record created.
    // Must not do anything depends on coordSysRecord outside the event handler here,
    // because coordSysRecord not completed yet.
    let controller = RoamController(zr)
    let coordSysRecord = CoordSysRecord(model: coordSysModel, controller: controller)

    for eventName in ["pan", "zoom", "scrollMove"] {
        controller.on(eventName, { [weak coordSysRecord, weak api] event in
            guard let coordSysRecord = coordSysRecord, let api = api else { return }
            var batch: [PayloadItem] = []

            coordSysRecord.dataZoomInfoMap?.each { dzInfo, _ in
                guard let dzModel = dzInfo.model, let coordSysModel = coordSysRecord.model else { return }
                // Check whether the behaviors (zoomOnMouseWheel, moveOnMouseMove,
                // moveOnMouseWheel, ...) enabled.
                let option = dzModel.option as? [String: Any]
                if event.isAvailableBehavior?(RoamSettingLike(
                    zoomOnMouseWheel: option?["zoomOnMouseWheel"],
                    moveOnMouseMove: option?["moveOnMouseMove"],
                    moveOnMouseWheel: option?["moveOnMouseWheel"]
                )) != true {
                    return
                }

                let method = dzInfo.getRange?[eventName]
                let range = method?(
                    dzInfo.dzReferCoordSysInfo,
                    coordSysModel.mainType,
                    coordSysRecord.controller,
                    event
                )

                if !number.jsTruthy(dzModel.get("disabled", true)), let range = range {
                    var item = PayloadItem()
                    item.other["dataZoomId"] = dzModel.id
                    item.other["start"] = range[0]
                    item.other["end"] = range[1]
                    batch.append(item)
                }
            }

            if !batch.isEmpty {
                coordSysRecord.batch = batch
                if let dispatch = coordSysRecord.dispatchAction {
                    dispatch()
                }
                else {
                    dispatchAction(api, batch)
                }
            }
        })
    }

    return coordSysRecord
}

/**
 * This action will be throttled.
 */
private func dispatchAction(_ api: ExtensionAPI, _ batch: [PayloadItem]) {
    if !api.isDisposed() {
        var payload = Payload(type: "dataZoom")
        var animation = PayloadAnimationPart()
        animation.easing = .named("cubicOut")
        animation.duration = 100
        payload.animation = animation
        payload.batch = batch
        api.dispatchAction(payload)
    }
}

private func containsPoint(
    _ coordSysModel: ComponentModel?, _ e: ElementEvent, _ x: Double, _ y: Double
) -> Bool {
    return (coordSysModel as? CoordinateSystemHostModel)?.coordinateSystem?.containPoint([x, y]) ?? false
}

/**
 * Merge roamController settings when multiple dataZooms share one roamController.
 */
private func mergeControllerParams(
    _ dataZoomInfoMap: HashMap<DataZoomInfo>,
    _ coordSysRecord: CoordSysRecord,
    _ coordSysModel: ComponentModel,
    _ api: ExtensionAPI
) -> (controlType: Any?, opt: RoamOption) {
    var controlType: Any?
    // DO NOT use reserved word (true, false, undefined) as key literally. Even if encapsulated
    // as string, it is probably revert to reserved word by compress tool. See #7411.
    let prefix = "type_"
    let typePriority: [String: Double] = [
        "type_true": 2,
        "type_move": 1,
        "type_false": 0,
        "type_undefined": -1
    ]
    func priority(_ type: Any?) -> Double {
        return typePriority[prefix + (type.map { "\($0)" } ?? "undefined")]!
    }
    var preventDefaultMouseMove = true
    var cursorGrab: String?
    var cursorGrabbing: String?

    dataZoomInfoMap.each { dataZoomInfo, _ in
        guard let dataZoomModel = dataZoomInfo.model else { return }
        let oneType: Any = number.jsTruthy(dataZoomModel.get("disabled", true))
            ? false
            : number.jsTruthy(dataZoomModel.get("zoomLock", true))
            ? "move"
            : true
        if priority(oneType) > priority(controlType) {
            controlType = oneType
        }

        // Prevent default move event by default. If one false, do not prevent. Otherwise
        // users may be confused why it does not work when multiple insideZooms exist.
        preventDefaultMouseMove = preventDefaultMouseMove
            && number.jsTruthy(dataZoomModel.get("preventDefaultMouseMove", true))

        // Intuitively, use the last declared setting in ec option when this axis is covered
        // by multiple `dataZoom`s.
        cursorGrab = (dataZoomModel.get("cursorGrab", true) as? String) ?? cursorGrab
        cursorGrabbing = (dataZoomModel.get("cursorGrabbing", true) as? String) ?? cursorGrabbing
    }

    return (
        controlType: controlType,
        opt: RoamOption(
            component: coordSysModel,
            api: api,
            // weak, because the controller belongs to the record.
            isInSelf: { [weak coordSysModel] e, x, y in containsPoint(coordSysModel, e, x, y) },
            roamTrigger: nil,
            // RoamController will enable all of these functionalities,
            // and the final behavior is determined by its event listener
            // provided by each inside zoom.
            zoomOnMouseWheel: true,
            moveOnMouseMove: true,
            moveOnMouseWheel: true,
            preventDefaultMouseMove: preventDefaultMouseMove,
            cursorGrab: cursorGrab,
            cursorGrabbing: cursorGrabbing
        )
    )
}

func installDataZoomRoamProcessor(_ registers: EChartsExtensionInstallRegisters) {

    registers.registerUpdateLifecycle("coordsys:aftercreate") { (ecModel: GlobalModel, api: ExtensionAPI) in
        // a chart without a live zr has no pointer.
        guard let zr = api.getZr() as? ZRender else { return }

        let apiInner = inner(api)
        let coordSysRecordMap = apiInner.coordSysRecordMap ?? createHashMap()
        apiInner.coordSysRecordMap = coordSysRecordMap

        coordSysRecordMap.each { coordSysRecord, _ in
            // `coordSysRecordMap` always exists (because it holds the `roam controller`, which should
            // better not re-create each time), but clear `dataZoomInfoMap` each round of the workflow.
            coordSysRecord.dataZoomInfoMap = nil
        }

        ecModel.eachComponent(QueryConditionKindA(mainType: "dataZoom", subType: "inside")) { modelItem, _ in
            guard let dataZoomModel = modelItem as? InsideZoomModel else { return }
            let dzReferCoordSysWrap = collectReferCoordSysModelInfo(dataZoomModel)

            for dzCoordSysInfo in dzReferCoordSysWrap.infoList {

                let coordSysUid = dzCoordSysInfo.model.uid
                let coordSysRecord = coordSysRecordMap.get(coordSysUid)
                    ?? coordSysRecordMap.set(coordSysUid, createCoordSysRecord(api, zr, dzCoordSysInfo.model))

                let dataZoomInfoMap = coordSysRecord.dataZoomInfoMap ?? createHashMap()
                coordSysRecord.dataZoomInfoMap = dataZoomInfoMap
                // Notice these props might be changed each time for a single dataZoomModel.
                dataZoomInfoMap.set(dataZoomModel.uid, DataZoomInfo(
                    dzReferCoordSysInfo: dzCoordSysInfo,
                    model: dataZoomModel
                ))
            }
        }

        // (1) Merge dataZoom settings for each coord sys and set to the roam controller.
        // (2) Clear coord sys if not referred by any dataZoom.
        coordSysRecordMap.each { coordSysRecord, _ in
            let controller = coordSysRecord.controller

            guard let dataZoomInfoMap = coordSysRecord.dataZoomInfoMap,
                  let firstDzKey = dataZoomInfoMap.keys().first,
                  let firstDzInfo = dataZoomInfoMap.get(firstDzKey),
                  let coordSysModel = coordSysRecord.model else {
                disposeCoordSysRecord(coordSysRecordMap, coordSysRecord)
                return
            }

            let controllerParams = mergeControllerParams(dataZoomInfoMap, coordSysRecord, coordSysModel, api)
            controller.enable(controllerParams.controlType, controllerParams.opt)

            coordSysRecord.dispatchAction = throttleUtil.createOrUpdate(
                existing: coordSysRecord.dispatchAction,
                origin: { [weak coordSysRecord, weak api] in
                    if let coordSysRecord = coordSysRecord, let api = api {
                        dispatchAction(api, coordSysRecord.batch)
                    }
                },
                rate: number.optionNumber(firstDzInfo.model?.get("throttle", true)),
                throttleType: .fixRate
            )
        }
    }

}
