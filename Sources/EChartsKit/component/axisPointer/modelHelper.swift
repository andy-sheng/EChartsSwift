// Ported from echarts/src/component/axisPointer/modelHelper.ts — keep in sync with upstream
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

// import Model from '../../model/Model';                          -> Model (model/Model.swift)
// import GlobalModel from '../../model/Global';                   -> GlobalModel (model/Global.swift)
// import ExtensionAPI from '../../core/ExtensionAPI';             -> ExtensionAPI (core/ExtensionAPI.swift)
// import { each, curry, clone, defaults, isArray, indexOf } from 'zrender/src/core/util';
//   -> `util.each` / `util.clone` / `util.defaults` / `util.isArray`. `curry(fn, a, b)` (partial
//      application) has no Swift equivalent — inlined as trailing closures at the call sites.
// import AxisPointerModel, { AxisPointerOption } from './AxisPointerModel';  -> sibling (same module)
// import Axis from '../../coord/Axis';                            -> Axis (coord/Axis.swift)
// import { TooltipOption } from '../tooltip/TooltipModel';        -> tooltip/TooltipModel.swift
// import SeriesModel from '../../model/Series';                   -> SeriesModel (model/Series.swift)
// import { AxisBaseModel } from '../../coord/AxisBaseModel';      -> AxisBaseModel (coord/AxisBaseModel.swift)
// import ComponentModel from '../../model/Component';             -> ComponentModel (model/Component.swift)
// import { CoordinateSystemMaster } from '../../coord/CoordinateSystem';
//   -> CoordinateSystemMaster (master) + CoordinateSystem (executive), coord/CoordinateSystem.swift.
// (Types `SeriesOption`/`SeriesTooltipOption`/`CommonAxisPointerOption`/`Dictionary`/`ComponentOption`
//  are consumed dynamically via the `[String: Any]` bag, CONVENTIONS §2.)

// interface LinkGroup { mapper; axesInfo: Dictionary<AxisInfo> }
//   -> reference type: `linkGroup.axesInfo[axisKey] = axisInfo` and `.mapper` are mutated in place and
//      shared with `axisInfo.linkGroup`, so it must be a class (JS object semantics).
public final class LinkGroup {
    // mapper: AxisPointerOption['link'][number]['mapper']
    //   -> the user link `mapper` callback, stored opaquely as `Any?` (invoked in axisTrigger.swift).
    public var mapper: Any?
    // { [axisKey]: AxisInfo }
    public let axesInfo: HashMap<AxisInfo> = createHashMap()
    public init() {}
}

// interface AxisInfo { ... }
//   -> reference type: mutated after insertion (`seriesModels.push`, `seriesDataCount`, `linkGroup`)
//      and shared across `result.axesInfo` / `coordSysAxesInfo` / `linkGroup.axesInfo` dicts.
public final class AxisInfo {
    public let axis: Axis
    public let key: String
    public let coordSys: CoordinateSystemMaster
    public let axisPointerModel: Model
    public let triggerTooltip: Bool
    public let triggerEmphasis: Bool
    public let involveSeries: Bool
    public let snap: Bool
    public let useHandle: Bool
    public var seriesModels: [SeriesModel]

    // note (ownership, PORTING.md §17): weak. A group refers to its members; `CollectionResult` owns both.
    public weak var linkGroup: LinkGroup?
    public var seriesDataCount: Int?

    public init(
        axis: Axis,
        key: String,
        coordSys: CoordinateSystemMaster,
        axisPointerModel: Model,
        triggerTooltip: Bool,
        triggerEmphasis: Bool,
        involveSeries: Bool,
        snap: Bool,
        useHandle: Bool,
        seriesModels: [SeriesModel],
        linkGroup: LinkGroup?
    ) {
        self.axis = axis
        self.key = key
        self.coordSys = coordSys
        self.axisPointerModel = axisPointerModel
        self.triggerTooltip = triggerTooltip
        self.triggerEmphasis = triggerEmphasis
        self.involveSeries = involveSeries
        self.snap = snap
        self.useHandle = useHandle
        self.seriesModels = seriesModels
        self.linkGroup = linkGroup
    }
}

// interface CollectionResult { ... }
//   -> reference type: populated across `collect` / `collectAxesInfo` / `collectSeriesInfo` by
//      mutating its nested dictionaries in place (JS object aliasing).
//   `HashMap` and not a Swift Dictionary, because the order of the axes decides the order of the
//      blocks in the tooltip, of the formatter params and of the events. JS objects keep insertion order.
public final class CollectionResult {
    // { [coordSysKey]: { [axisKey]: AxisInfo } }
    public let coordSysAxesInfo: HashMap<HashMap<AxisInfo>> = createHashMap()
    // { [axisKey]: AxisInfo }
    public let axesInfo: HashMap<AxisInfo> = createHashMap()
    // { [coordSysKey]: CoordinateSystemMaster }
    public let coordSysMap: HashMap<CoordinateSystemMaster> = createHashMap()
    public var seriesInvolved: Bool = false
    // note (ownership, PORTING.md §17): owner of the groups that the axis infos refer to.
    var linkGroups: [LinkGroup] = []
    public init() {}
}

// `fromTooltip: boolean | 'cross'` — the JS union. `.no` is the JS-falsy `false`; `.yes`/`.cross`
// are both truthy (`!fromTooltip` ⟺ `== .no`); the `'cross'` string check ⟺ `== .cross`.
private enum FromTooltip {
    case no, yes, cross
}

// Build axisPointerModel, mergin tooltip.axisPointer model for each axis.
// allAxesInfo should be updated when setOption performed.
public func collect(_ ecModel: GlobalModel, _ api: ExtensionAPI) -> CollectionResult {
    let result = CollectionResult()

    collectAxesInfo(result, ecModel, api)

    // Check seriesInvolved for performance, in case too many series in some chart.
    if result.seriesInvolved {
        collectSeriesInfo(result, ecModel)
    }

    return result
}

private func collectAxesInfo(_ result: CollectionResult, _ ecModel: GlobalModel, _ api: ExtensionAPI) {
    let globalTooltipModel = ecModel.getComponent("tooltip")
    // const globalAxisPointerModel = ecModel.getComponent('axisPointer') as AxisPointerModel;
    // PORT note: `axisPointer` is a dependency of `tooltip`, so upstream assumes the component exists.
    //   If it has not been installed/created, there is nothing to collect.
    guard let globalAxisPointerModel = ecModel.getComponent("axisPointer") as? AxisPointerModel else {
        return
    }
    // links can only be set on global.
    let linksOption = (globalAxisPointerModel.get("link", true) as? [Any]) ?? []
    var linkGroups: [Int: LinkGroup] = [:]

    // Collect axes info.
    util.each(api.getCoordinateSystems()) { coordSys, _ in
        // Some coordinate system do not support axes, like geo.
        if !(coordSys.axisPointerEnabled ?? false) {
            return
        }
        guard let coordSysModel = coordSys.model else {
            return
        }

        let coordSysKey = makeKey(coordSysModel)
        let axesInfoInCoordSys: HashMap<AxisInfo> = createHashMap()
        result.coordSysAxesInfo.set(coordSysKey, axesInfoInCoordSys)
        result.coordSysMap.set(coordSysKey, coordSys)

        // Set tooltip (like 'cross') is a convenient way to show axisPointer
        // for user. So we enable setting tooltip on coordSys model.
        let baseTooltipModel = coordSysModel.getModel("tooltip", globalTooltipModel)

        // fromTooltip: true | false | 'cross'
        // triggerTooltip: true | false | null
        func saveTooltipAxisInfo(_ fromTooltip: FromTooltip, _ triggerTooltipIn: Bool?, _ axis: Axis) {
            // note (ownership, PORTING.md §17): `holdParentWeakly`, because `globalAxisPointerModel.coordSysAxesInfo`
            //   keeps the model.
            var axisPointerModel: Model = axis.model.getModel("axisPointer", globalAxisPointerModel).holdParentWeakly()

            let axisPointerShow = axisPointerModel.get("show")
            if !number.jsTruthy(axisPointerShow) || (
                (axisPointerShow as? String) == "auto"
                && fromTooltip == .no
                && !isHandleTrigger(axisPointerModel)
            ) {
                return
            }

            var triggerTooltip = triggerTooltipIn
            if triggerTooltip == nil {
                triggerTooltip = number.jsTruthy(axisPointerModel.get("triggerTooltip"))
            }

            axisPointerModel = (fromTooltip != .no)
                ? makeAxisPointerModel(
                    axis, baseTooltipModel, globalAxisPointerModel, ecModel,
                    fromTooltip, triggerTooltip ?? false
                )
                : axisPointerModel

            let snap = number.jsTruthy(axisPointerModel.get("snap"))
            let triggerEmphasis = number.jsTruthy(axisPointerModel.get("triggerEmphasis"))
            let axisKey = makeKey(axis.model)
            let involveSeries = (triggerTooltip ?? false) || snap || axis.type == "category"

            // If result.axesInfo[key] exist, override it (tooltip has higher priority).
            let axisInfo = AxisInfo(
                axis: axis,
                key: axisKey,
                coordSys: coordSys,
                axisPointerModel: axisPointerModel,
                triggerTooltip: triggerTooltip ?? false,
                triggerEmphasis: triggerEmphasis,
                involveSeries: involveSeries,
                snap: snap,
                useHandle: isHandleTrigger(axisPointerModel),
                seriesModels: [],
                linkGroup: nil
            )
            result.axesInfo.set(axisKey, axisInfo)
            axesInfoInCoordSys.set(axisKey, axisInfo)
            result.seriesInvolved = result.seriesInvolved || involveSeries

            if let groupIndex = getLinkGroupIndex(linksOption, axis) {
                let linkGroup: LinkGroup
                if let existing = linkGroups[groupIndex] {
                    linkGroup = existing
                } else {
                    linkGroup = LinkGroup()
                    linkGroups[groupIndex] = linkGroup
                    result.linkGroups.append(linkGroup)
                }
                linkGroup.axesInfo.set(axisKey, axisInfo)
                linkGroup.mapper = (linksOption[groupIndex] as? [String: Any])?["mapper"]
                axisInfo.linkGroup = linkGroup
            }
        }

        // each(coordSys.getAxes(), curry(saveTooltipAxisInfo, false, null));
        util.each(coordSys.getAxes()) { axis, _ in
            saveTooltipAxisInfo(.no, nil, axis)
        }

        // If axis tooltip used, choose tooltip axis for each coordSys.
        // Notice this case: coordSys is `grid` but not `cartesian2D` here.
        // (`coordSys.getTooltipAxes` returning nil ⟺ the upstream `coordSys.getTooltipAxes` being
        //  undefined — i.e. this coord sys does not support tooltip axes; the block is skipped.)
        if globalTooltipModel != nil
            // If tooltip.showContent is set as false, tooltip will not
            // show but axisPointer will show as normal.
            && number.jsTruthy(baseTooltipModel.get("show")) {
            // Compatible with previous logic. But series.tooltip.trigger: 'axis'
            // or series.data[n].tooltip.trigger: 'axis' are not support any more.
            let triggerAxis = (baseTooltipModel.get("trigger") as? String) == "axis"
            let cross = (baseTooltipModel.get(["axisPointer", "type"]) as? String) == "cross"
            let dimOpt = (baseTooltipModel.get(["axisPointer", "axis"]) as? DimensionName) ?? "auto"
            if let tooltipAxes = coordSys.getTooltipAxes(dimOpt) {
                if triggerAxis || cross {
                    util.each(tooltipAxes.baseAxes) { axis, _ in
                        saveTooltipAxisInfo(cross ? .cross : .yes, triggerAxis, axis)
                    }
                }
                if cross {
                    util.each(tooltipAxes.otherAxes) { axis, _ in
                        saveTooltipAxisInfo(.cross, false, axis)
                    }
                }
            }
        }
    }
}

private func makeAxisPointerModel(
    _ axis: Axis,
    _ baseTooltipModel: Model,
    _ globalAxisPointerModel: AxisPointerModel,
    _ ecModel: GlobalModel,
    _ fromTooltip: FromTooltip,
    _ triggerTooltip: Bool
) -> Model {
    let tooltipAxisPointerModel = baseTooltipModel.getModel("axisPointer")
    let fields = [
        "type", "snap", "lineStyle", "shadowStyle", "label",
        "animation", "animationDurationUpdate", "animationEasingUpdate", "z"
    ]
    var volatileOption: [String: Any] = [:]

    util.each(fields) { field, _ in
        // volatileOption[field] = clone(tooltipAxisPointerModel.get(field));
        if let v = tooltipAxisPointerModel.get(field), !(v is NSNull) {
            let cloned: Any = util.clone(v)
            volatileOption[field] = cloned
        }
    }

    // category axis do not auto snap, otherwise some tick that do not
    // has value can not be hovered. value/time/log axis default snap if
    // triggered from tooltip and trigger tooltip.
    volatileOption["snap"] = (axis.type != "category") && triggerTooltip

    // Compatible with previous behavior, tooltip axis does not show label by default.
    // Only these properties can be overridden from tooltip to axisPointer.
    if (tooltipAxisPointerModel.get("type") as? String) == "cross" {
        volatileOption["type"] = "line"
    }
    // const labelOption = volatileOption.label || (volatileOption.label = {});
    var labelOption = (volatileOption["label"] as? [String: Any]) ?? [:]
    // Follow the convention, do not show label when triggered by tooltip by default.
    // labelOption.show == null && (labelOption.show = false);
    if labelOption["show"] == nil || labelOption["show"] is NSNull {
        labelOption["show"] = false
    }

    if fromTooltip == .cross {
        // When 'cross', both axes show labels.
        let tooltipAxisPointerLabelShow = tooltipAxisPointerModel.get(["label", "show"])
        labelOption["show"] = (tooltipAxisPointerLabelShow != nil && !(tooltipAxisPointerLabelShow is NSNull))
            ? tooltipAxisPointerLabelShow! : true
        // If triggerTooltip, this is a base axis, which should better not use cross style
        // (cross style is dashed by default)
        if !triggerTooltip {
            // const crossStyle = volatileOption.lineStyle = tooltipAxisPointerModel.get('crossStyle');
            let crossStyle = tooltipAxisPointerModel.get("crossStyle")
            volatileOption["lineStyle"] = crossStyle   // nil ⟺ undefined (removes the key)
            // crossStyle && defaults(labelOption, crossStyle.textStyle);
            if let cs = crossStyle as? [String: Any], let textStyle = cs["textStyle"] as? [String: Any] {
                _ = util.defaults(&labelOption, textStyle)
            }
        }
    }
    volatileOption["label"] = labelOption

    return axis.model.getModel(
        "axisPointer",
        // note (ownership, PORTING.md §17): `holdParentWeakly`, see `collectAxesInfo`.
        Model(volatileOption, globalAxisPointerModel, ecModel).holdParentWeakly()
    )
}

private func collectSeriesInfo(_ result: CollectionResult, _ ecModel: GlobalModel) {
    // Prepare data for axis trigger
    ecModel.eachSeries { seriesModel, _ in
        let seriesTooltipTrigger = seriesModel.get(["tooltip", "trigger"], true)
        let seriesTooltipShow = seriesModel.get(["tooltip", "show"], true)

        // Resolve the series' coord-sys model + a per-axis membership test. Upstream is generic
        //  (`coordSys.getAxis(axis.dim) === axis`); here it is written out for the coord systems that have
        //  `getTooltipAxes`.
        let coordSysModel: ComponentModel?
        let belongsToAxis: (Axis) -> Bool
        if let coordSys = seriesModel.coordinateSystem as? Cartesian2D {
            coordSysModel = coordSys.model
            belongsToAxis = { axis in coordSys.getAxis(axis.dim) === axis }
        }
        else if let coordSys = seriesModel.coordinateSystem as? Single {
            coordSysModel = coordSys.model
            belongsToAxis = { axis in coordSys.getAxis() === axis }
        }
        else if let coordSys = seriesModel.coordinateSystem as? Polar {
            coordSysModel = coordSys.model
            belongsToAxis = { axis in coordSys.getAxis(axis.dim) === axis }
        }
        else {
            return   // !coordSys (or a coord system without tooltip axes)
        }
        guard let coordSysModel = coordSysModel else {
            return   // !coordSys.model
        }
        if (seriesTooltipTrigger as? String) == "none"
            || (seriesTooltipTrigger as? Bool) == false
            || (seriesTooltipTrigger as? String) == "item"
            || (seriesTooltipShow as? Bool) == false
            || (seriesModel.get(["axisPointer", "show"], true) as? Bool) == false {
            return
        }

        // each(result.coordSysAxesInfo[makeKey(coordSys.model)], function (axisInfo) { ... });
        result.coordSysAxesInfo.get(makeKey(coordSysModel))?.each { axisInfo, _ in
            if belongsToAxis(axisInfo.axis) {
                axisInfo.seriesModels.append(seriesModel)
                if axisInfo.seriesDataCount == nil {
                    axisInfo.seriesDataCount = 0
                }
                axisInfo.seriesDataCount! += seriesModel.getData().count()
            }
        }
    }
}

/**
 * For example:
 * {
 *     axisPointer: {
 *         links: [{
 *             xAxisIndex: [2, 4],
 *             yAxisIndex: 'all'
 *         }, {
 *             xAxisId: ['a5', 'a7'],
 *             xAxisName: 'xxx'
 *         }]
 *     }
 * }
 */
private func getLinkGroupIndex(_ linksOption: [Any], _ axis: Axis) -> Int? {
    let axisModel: AxisBaseModel = axis.model
    let dim = axis.dim
    for i in 0..<linksOption.count {
        let linkOption = (linksOption[i] as? [String: Any]) ?? [:]
        if checkPropInLink(linkOption[dim + "AxisId"], axisModel.id)
            || checkPropInLink(linkOption[dim + "AxisIndex"], axisModel.componentIndex)
            || checkPropInLink(linkOption[dim + "AxisName"], axisModel.name) {
            return i
        }
    }
    return nil
}

// checkPropInLink(linkPropValue, axisPropValue):
//   linkPropValue === 'all' || (isArray && indexOf(linkPropValue, axisPropValue) >= 0)
//     || linkPropValue === axisPropValue
private func checkPropInLink(_ linkPropValue: Any?, _ axisPropValue: Any?) -> Bool {
    if (linkPropValue as? String) == "all" {
        return true
    }
    if util.isArray(linkPropValue) {
        // indexOf(linkPropValue, axisPropValue) >= 0  (arrays are never `=== axisPropValue`)
        if let arr = linkPropValue as? [Any] {
            for v in arr {
                if looseEq(v, axisPropValue) {
                    return true
                }
            }
        }
        return false
    }
    return looseEq(linkPropValue, axisPropValue)
}

/// Writes `status`, `value` and `seriesDataIndices` of an axis pointer.
///
/// upstream mutates `axisPointerModel.option`, which is the same object as `axisModel.option.axisPointer`.
///   So they survive a merging `setOption`, and the pointer stays where it is. Here the option is a value, hence it is
///   written to both.
func setAxisPointerOption(_ axisInfo: AxisInfo, _ option: [String: Any]) {
    axisInfo.axisPointerModel.option = option
    let axisModel: AxisBaseModel? = axisInfo.axis.model
    if let axisModel = axisModel, var axisOption = axisModel.option as? [String: Any] {
        axisOption["axisPointer"] = option
        axisModel.option = axisOption
    }
}

public func fixValue(_ axisModel: AxisBaseModel) {
    guard let axisInfo = getAxisInfo(axisModel) else {
        return
    }

    let axisPointerModel = axisInfo.axisPointerModel
    let scale = axisInfo.axis.scale
    var option = axisPointerModel.option as? [String: Any] ?? [:]
    let status = axisPointerModel.get("status")
    let rawValue = axisPointerModel.get("value")

    // Parse init value for category and time axis.
    var value: Double? = nil
    if let rv = rawValue, !(rv is NSNull) {
        value = scale.parse(rv)   // ScaleDataValue
    }

    let useHandle = isHandleTrigger(axisPointerModel)
    // If `handle` used, `axisPointer` will always be displayed, so value
    // and status should be initialized.
    if status == nil || status is NSNull {
        option["status"] = useHandle ? "show" : "hide"
    }

    let extent = scale.getExtent()

    if // Pick a value on axis when initializing.
        value == nil
        // If both `handle` and `dataZoom` are used, value may be out of axis extent,
        // where we should re-pick a value to keep `handle` displaying normally.
        || value! > extent[1] {
        // Make handle displayed on the end of the axis when init, which looks better.
        value = extent[1]
    }
    if value! < extent[0] {
        value = extent[0]
    }

    option["value"] = value!

    if useHandle {
        option["status"] = axisInfo.axis.scale.isBlank() ? "hide" : "show"
    }

    setAxisPointerOption(axisInfo, option)
}

public func getAxisInfo(_ axisModel: AxisBaseModel) -> AxisInfo? {
    // (axisModel.ecModel.getComponent('axisPointer') as AxisPointerModel || {}).coordSysAxesInfo
    let apModel = axisModel.ecModel?.getComponent("axisPointer") as? AxisPointerModel
    guard let coordSysAxesInfo = apModel?.coordSysAxesInfo as? CollectionResult else {
        return nil
    }
    return coordSysAxesInfo.axesInfo.get(makeKey(axisModel))
}

public func getAxisPointerModel(_ axisModel: AxisBaseModel) -> Model? {
    let axisInfo = getAxisInfo(axisModel)
    return axisInfo?.axisPointerModel
}

private func isHandleTrigger(_ axisPointerModel: Model) -> Bool {
    return number.jsTruthy(axisPointerModel.get(["handle", "show"]))
}

/**
 * @param model
 * @return unique key
 */
public func makeKey(_ model: ComponentModel) -> String {
    return model.type + "||" + model.id
}

// Loose scalar equality for link matching: numbers compare numerically (guards the Int-vs-Double
// option-read trap — axis `componentIndex` is Double while option indices box as Int), strings by value.
private func looseEq(_ a: Any?, _ b: Any?) -> Bool {
    if let x = a as? String, let y = b as? String {
        return x == y
    }
    if let x = number.optionNumber(a), let y = number.optionNumber(b) {
        return x == y
    }
    return false
}
