// Ported from echarts/src/component/axis/AxisView.ts — keep in sync with upstream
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

// import * as axisPointerModelHelper from '../axisPointer/modelHelper';
//   -> the free functions `fixValue` / `getAxisPointerModel` (component/axisPointer/modelHelper.swift).
// import ComponentView from '../../view/Component';        -> EChartsKit `ComponentView` (view/ComponentView.swift).
// import { AxisBaseModel } from '../../coord/AxisBaseModel'; -> EChartsKit `AxisBaseModel` (coord/AxisBaseModel.swift).
// import GlobalModel from '../../model/Global';            -> EChartsKit `GlobalModel` (model/Global.swift).
// import ExtensionAPI from '../../core/ExtensionAPI';      -> EChartsKit `ExtensionAPI` (core/ExtensionAPI.swift).
// import { Payload, Dictionary } from '../../util/types';  -> EChartsKit util/types.swift (`Payload`, `Dictionary<T>` = [String: T]).
// import type BaseAxisPointer from '../axisPointer/BaseAxisPointer';
//   -> component/axisPointer/BaseAxisPointer.swift.

// upstream:
//   const axisPointerClazz: Dictionary<AxisPointerConstructor> = {};
//
//   interface AxisPointerConstructor {
//       new(): BaseAxisPointer
//   }
//
// the `new(): BaseAxisPointer` constructor interface is modeled as a factory closure.
public typealias AxisPointerConstructor = () -> BaseAxisPointer

/**
 * Base class of AxisView.
 */
// CONVENTIONS §2/§4: reference type, subclassed by CartesianAxisView/... — `open class`.
open class AxisView: ComponentView {

    // upstream: static type = 'axis';
    public static let type = "axis"
    // upstream: type = AxisView.type;  (ComponentView has no `type`; declared fresh here, cf. ChartView.type)
    open var type: String = AxisView.type

    // module-level `const axisPointerClazz` (module-private in TS). Hoisted onto the class as a
    //   `private static` dictionary so the two static registry methods below can reach it.
    private static var axisPointerClazz: Dictionary<AxisPointerConstructor> = [:]

    /**
     * @private
     */
    // upstream: private _axisPointer: BaseAxisPointer;
    private var _axisPointer: BaseAxisPointer?

    /**
     * @protected
     */
    // upstream: axisPointerClass: string;  (protected — Swift has no `protected`, use `open` so
    //   subclasses can set it; see ComponentView §2 note).
    open var axisPointerClass: String?

    /**
     * @override
     */
    // upstream types `axisModel: AxisBaseModel`; Swift cannot narrow an override parameter
    //   (ComponentView.render takes ComponentModel), so the base type is kept and downcast where an
    //   AxisBaseModel is required. The render pipeline always passes an AxisBaseModel here.
    open override func render(_ axisModel: ComponentModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload) {
        // FIXME
        // This process should proformed after coordinate systems updated
        // (axis scale updated), and should be performed each time update.
        // So put it here temporarily, although it is not appropriate to
        // put a model-writing procedure in `view`.
        let axisBaseModel = axisModel as? AxisBaseModel
        if self.axisPointerClass != nil, let axisBaseModel = axisBaseModel {
            // axisPointerModelHelper.fixValue(axisModel);
            fixValue(axisBaseModel)
        }

        super.render(axisModel, ecModel, api, payload)

        if let axisBaseModel = axisBaseModel {
            self._doUpdateAxisPointerClass(axisBaseModel, api, true)
        }
    }

    /**
     * Action handler.
     */
    open func updateAxisPointer(
        _ axisModel: AxisBaseModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ payload: Payload
    ) {
        self._doUpdateAxisPointerClass(axisModel, api, false)
    }

    /**
     * @override
     */
    // upstream: ComponentView declares an optional `remove?`; the Swift ComponentView port does not
    //   surface it, so this is a fresh `open func` (not an `override`).
    open func remove(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        let axisPointer = self._axisPointer
        if let axisPointer = axisPointer {
            // axisPointer.remove(api);
            axisPointer.remove(api)
        }
    }

    /**
     * @override
     */
    open override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        self._disposeAxisPointer(api)
        super.dispose(ecModel, api)
    }

    private func _doUpdateAxisPointerClass(_ axisModel: AxisBaseModel, _ api: ExtensionAPI, _ forceRender: Bool? = nil) {
        guard let Clazz = AxisView.getAxisPointerClass(self.axisPointerClass) else {
            return
        }
        // const axisPointerModel = axisPointerModelHelper.getAxisPointerModel(axisModel);
        let axisPointerModel = getAxisPointerModel(axisModel)
        if let axisPointerModel = axisPointerModel {
            // (this._axisPointer || (this._axisPointer = new Clazz())).render(axisModel, axisPointerModel, api, forceRender)
            if self._axisPointer == nil {
                self._axisPointer = Clazz()
            }
            self._axisPointer?.render(axisModel, axisPointerModel, api, forceRender ?? false)
        }
        else {
            // this._disposeAxisPointer(api);
            self._disposeAxisPointer(api)
        }
    }

    private func _disposeAxisPointer(_ api: ExtensionAPI) {
        // this._axisPointer && this._axisPointer.dispose(api);
        self._axisPointer?.dispose(api)
        self._axisPointer = nil
    }

    public static func registerAxisPointerClass(_ type: String, _ clazz: @escaping AxisPointerConstructor) {
        if __DEV__ {
            if axisPointerClazz[type] != nil {
                // upstream throws. Here the new class replaces the old one, as in the release build.
                log.error("axisPointer " + type + " exists")
            }
        }
        axisPointerClazz[type] = clazz
    }

    public static func getAxisPointerClass(_ type: String?) -> AxisPointerConstructor? {
        // upstream: return type && axisPointerClazz[type];
        guard let type = type else {
            return nil
        }
        return axisPointerClazz[type]
    }

}

// export default AxisView;  -> `open class AxisView` above.
