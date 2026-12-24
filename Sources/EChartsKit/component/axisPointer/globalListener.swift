// Ported from echarts/src/component/axisPointer/globalListener.ts — keep in sync with upstream.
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
//
// ============================================================================
// WHAT THIS FILE IS
// ============================================================================
// The zr-level mouse binding that drives the axisPointer/tooltip `trigger:"axis"` path. Upstream
// `register(key, api, handler)` binds ONE set of zr listeners (`click`/`mousemove`/`mousewheel`/
// `globalout`) that fan every registered `handler(currTrigger, event, dispatchAction)` out, then merges
// their `showTip`/`hideTip` intents so only the LAST one is actually dispatched (a tooltip and an
// axisPointer both want to show/hide — the "final stage" resolves the conflict).
//
// `AxisPointerView` and `TooltipView` register here from their `render`, as upstream. A chart without a live zr
// (the headless driver) has no pointer input, so for it `register` does nothing.
//
// THROTTLE: none in this file, as upstream: `useHandler`'s zr listener calls every `record.handler(...)`
//   synchronously. `BaseAxisPointer._updateHandle` throttles its own dispatch.
//
// import * as zrUtil from 'zrender/src/core/util';   -> Swift stdlib / ZRenderKit
// import env from 'zrender/src/core/env';            -> (skipped; native)
// import {makeInner} from '../../util/model';        -> `model.makeInner` (util/modelUtil.swift)
// import ExtensionAPI from '../../core/ExtensionAPI';-> core/ExtensionAPI.swift

import Foundation
import ZRenderKit

// upstream: type Handler = (currTrigger, event: ZRElementEvent, dispatchAction) => void
public typealias AxisPointerGlobalHandler = (
    _ currTrigger: String,
    _ event: ElementEvent?,
    _ dispatchAction: @escaping (Payload) -> Void
) -> Void

// upstream: interface Record { handler }
final class GlobalListenerRecord {
    var handler: AxisPointerGlobalHandler
    init(_ handler: @escaping AxisPointerGlobalHandler) { self.handler = handler }
}

// upstream: interface InnerStore { initialized; records }
final class GlobalListenerInnerStore {
    var initialized: Bool = false
    // `HashMap` keeps insertion order, as a JS object. The last `showTip` of a pass wins.
    let records: HashMap<GlobalListenerRecord> = createHashMap()
    init() {}
}

// upstream: interface Pendings { showTip: ShowTipPayload[]; hideTip: HideTipPayload[] }
final class GlobalListenerPendings {
    var showTip: [Payload] = []
    var hideTip: [Payload] = []
    init() {}
}

// upstream: const inner = makeInner<InnerStore, ZRenderType>();  (keyed on the live zr)
private let globalListenerInner: (ZRender) -> GlobalListenerInnerStore =
    model.makeInner { GlobalListenerInnerStore() }

// upstream `import * as globalListener` namespace → caseless enum (avoids polluting the global scope
//   with `register`/`unregister`, mirroring the `modelHelper` / `model` enum convention).
public enum globalListener {

    /**
     * @param {string} key
     * @param {module:echarts/ExtensionAPI} api
     * @param {Function} handler
     *      param: {string} currTrigger
     *      param: {Array.<number>} point
     */
    public static func register(
        _ key: String,
        _ api: ExtensionAPI,
        _ handler: @escaping AxisPointerGlobalHandler
    ) {
        // upstream: if (env.node) return;  — here: a chart without a live zr.
        guard let zr = api.getZr() as? ZRender else {
            return
        }

        initGlobalListeners(zr, api)

        // upstream: const record = inner(zr).records[key] || (inner(zr).records[key] = {}); record.handler = handler;
        let inner = globalListenerInner(zr)
        if let record = inner.records.get(key) {
            record.handler = handler
        }
        else {
            inner.records.set(key, GlobalListenerRecord(handler))
        }
    }

    // upstream: function initGlobalListeners(zr, api)
    private static func initGlobalListeners(_ zr: ZRender, _ api: ExtensionAPI) {
        let inner = globalListenerInner(zr)
        if inner.initialized {
            return
        }

        inner.initialized = true

        useHandler("click", { doEnter("click", $0, $1, $2) })
        useHandler("mousemove", { doEnter("mousemove", $0, $1, $2) })
        // For example, dataZoom may update series layout while mousewheel,
        // axisPointer and tooltip need to follow that updates, otherwise,
        // the highlighted items (by axisPointer) may have no chance to be
        // downplay.
        useHandler("mousewheel", { doEnter("mousewheel", $0, $1, $2) })
        // useHandler('mouseout', onLeave);
        useHandler("globalout", { record, _, dispatchAction in onLeave(record, dispatchAction) })

        func useHandler(
            _ eventType: String,
            _ cb: @escaping (GlobalListenerRecord, ElementEvent?, @escaping (Payload) -> Void) -> Void
        ) {
            // note (ownership, PORTING.md §17): the listener belongs to the zr, so it refers to it weakly.
            zr.on(eventType, { [weak zr, weak api] _, args in
                guard let zr = zr, let api = api else { return nil }
                let dis = makeDispatchAction(api)
                let e = args.first as? ElementEvent

                globalListenerInner(zr).records.each { record, _ in
                    cb(record, e, dis.dispatchAction)
                }

                dispatchTooltipFinally(dis.pendings, api)
                return nil
            }, nil)
        }
    }

    // upstream: function dispatchTooltipFinally(pendings, api)
    private static func dispatchTooltipFinally(_ pendings: GlobalListenerPendings, _ api: ExtensionAPI) {
        let showLen = pendings.showTip.count
        let hideLen = pendings.hideTip.count

        var actuallyPayload: Payload?
        if showLen > 0 {
            actuallyPayload = pendings.showTip[showLen - 1]
        }
        else if hideLen > 0 {
            actuallyPayload = pendings.hideTip[hideLen - 1]
        }
        if var actuallyPayload = actuallyPayload {
            actuallyPayload.other["dispatchAction"] = nil
            api.dispatchAction(actuallyPayload)
        }
    }

    private static func onLeave(
        _ record: GlobalListenerRecord,
        _ dispatchAction: @escaping (Payload) -> Void
    ) {
        record.handler("leave", nil, dispatchAction)
    }

    private static func doEnter(
        _ currTrigger: String,
        _ record: GlobalListenerRecord,
        _ e: ElementEvent?,
        _ dispatchAction: @escaping (Payload) -> Void
    ) {
        record.handler(currTrigger, e, dispatchAction)
    }

    // upstream: function makeDispatchAction(api)
    private static func makeDispatchAction(
        _ api: ExtensionAPI
    ) -> (dispatchAction: (Payload) -> Void, pendings: GlobalListenerPendings) {
        let pendings = GlobalListenerPendings()
        // FIXME
        // better approach?
        // 'showTip' and 'hideTip' can be triggered by axisPointer and tooltip,
        // which may be conflict, (axisPointer call showTip but tooltip call hideTip);
        // So we have to add "final stage" to merge those dispatched actions.
        func dispatchAction(_ payload: Payload) {
            if payload.type == "showTip" {
                pendings.showTip.append(payload)
            }
            else if payload.type == "hideTip" {
                pendings.hideTip.append(payload)
            }
            else {
                // upstream: payload.dispatchAction = dispatchAction;
                var payload = payload
                payload.other["dispatchAction"] = dispatchAction as (Payload) -> Void
                api.dispatchAction(payload)
            }
        }

        return (dispatchAction, pendings)
    }

    /**
     * @param {string} key
     * @param {module:echarts/ExtensionAPI} api
     */
    public static func unregister(_ key: String, _ api: ExtensionAPI) {
        // upstream: if (env.node) return;
        guard let zr = api.getZr() as? ZRender else {
            return
        }
        // upstream sets records[key] = null (kept in the map). Here we remove it (the fan-out skips missing).
        globalListenerInner(zr).records.removeKey(key)
    }
}
