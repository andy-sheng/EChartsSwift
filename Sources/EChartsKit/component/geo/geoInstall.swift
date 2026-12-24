// Ported from echarts/src/component/geo/install.ts — keep in sync with upstream.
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

// only the actions of `install`. The registrations of the coordinate system, the model, the view and the
//   maps are in ECharts.installOnce, as for the other components.
public func installGeoActions(_ registers: EChartsExtensionInstallRegisters) {
    _ = registers

    func makeAction(
        _ method: @escaping (_ geoModel: GeoModel, _ name: String?) -> Void,
        _ actionInfo: ActionInfo
    ) {
        var actionInfo = actionInfo
        actionInfo.update = "geo:updateSelectStatus"
        registerAction(actionInfo) { payload, ecModel, _ in
            var selected: [String: Bool] = [:]
            var allSelected: [[String: Any]] = []
            let payloadName = payload.other["name"]

            ecModel.eachComponent(
                QueryConditionKindA(mainType: "geo", query: payload.other),
                { cmpt, _ in
                    guard let geoModel = cmpt as? GeoModel else { return }
                    method(geoModel, model.convertOptionIdName(payloadName, nil))
                    // there is no coordinate system for a map that is not registered.
                    let regions = (geoModel.coordinateSystem as? Geo)?.regions ?? []

                    // upstream collects the names from `selected`, which has them in the order of the regions.
                    // Notice: there might be duplicated name in different regions.
                    var names: [String] = []
                    for region in regions {
                        if selected.updateValue(geoModel.isSelected(region.name), forKey: region.name) == nil {
                            names.append(region.name)
                        }
                    }
                    allSelected.append([
                        "geoIndex": geoModel.componentIndex,
                        // Use singular, the same naming convention as the event `selectchanged`.
                        "name": names.filter { selected[$0] == true }
                    ])
                }
            )

            return [
                "selected": selected,
                "allSelected": allSelected,
                "name": payloadName as Any
            ]
        }
    }

    var toggleSelect = ActionInfo(type: "geoToggleSelect")
    toggleSelect.event = "geoselectchanged"
    makeAction({ $0.toggleSelected($1) }, toggleSelect)

    var select = ActionInfo(type: "geoSelect")
    select.event = "geoselected"
    makeAction({ $0.select($1) }, select)

    var unSelect = ActionInfo(type: "geoUnSelect")
    unSelect.event = "geounselected"
    makeAction({ $0.unSelect($1) }, unSelect)

    /**
     * @payload
     * @property {string} [componentType=series]
     * @property {number} [dx]
     * @property {number} [dy]
     * @property {number} [zoom]
     * @property {number} [originX]
     * @property {number} [originY]
     */
    var geoRoam = ActionInfo(type: "geoRoam")
    geoRoam.event = "geoRoam"
    geoRoam.update = "updateTransform"
    registerAction(geoRoam) { payload, ecModel, api in
        // `payload.componentType` is supported only for backward compatibility.
        let hasGeoQuery = ["geoId", "geoName", "geoIndex"].contains { !util.isNull(payload.other[$0]) }
        let mainType = (payload.other["componentType"] as? String)
            ?? (hasGeoQuery ? "geo" : COMPONENT_MAIN_TYPE_SERIES)
        let isSeries = mainType == COMPONENT_MAIN_TYPE_SERIES
        if mainType != "geo" && !isSeries {
            return nil
        }
        let subType: ComponentSubType? = isSeries ? "map" : nil

        ecModel.eachComponent(
            model.makeQueryConditionKindA(payload, mainType, subType),
            { componentOrSeries, _ in
                let mapSeries = componentOrSeries as? MapSeriesModel
                // Only when `needsDrawMap: true`, the `MapSeries` host geo coord sys and call `MapDraw`.
                if let mapSeries = mapSeries, !mapSeriesNeedsDrawMap(mapSeries) {
                    return
                }
                // Since 'updateTransform' is used, geo model and view update firstly here, and then series
                // and components laid out on this VIEW_COORD_SYS update in `View['updateTransform']`.
                ownRoamModelCoordSysUpdateInAction(
                    RoamPayload(payload), componentOrSeries, mapSeries?.seriesGroup?.r
                )
                ownRoamViewUpdateDirectlyInAction(payload, componentOrSeries, ecModel, api)
            }
        )
        return nil
    }
}
