// Ported from echarts/src/coord/axisNiceTicks.ts — keep in sync with upstream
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
//   import { assert, noop } from 'zrender/src/core/util';        -> ZRenderKit `util` (`util.assert`, `util.noop`).
//   import { ensureValidSplitNumber, getIntervalPrecision, intervalScaleEnsureValidExtent,
//            isIntervalScale, isLogScale, isTimeScale } from '../scale/helper';
//       -> scale/helper.swift caseless enum `helper` (`helper.ensureValidSplitNumber`, etc.).
//   import IntervalScale, { IntervalScaleConfig } from '../scale/Interval';
//       -> scale/Interval.swift (`IntervalScale`, `IntervalScaleConfig`).
//   import { mathCeil, mathFloor, mathMax, nice, quantity, round } from '../util/number';
//       -> util/number.swift caseless enum `number` (`number.mathCeil`, `number.nice`, etc.).
//   import type { AxisBaseModel } from './AxisBaseModel';         -> `AxisBaseModel`.
//   import type { AxisScaleType, NumericAxisBaseOptionCommon } from './axisCommonTypes';
//       -> axisCommonTypes.swift (`AxisScaleType` = String alias). The generic option bag
//          `NumericAxisBaseOptionCommon` is dropped per CONVENTIONS §2: options are read via `model.get(...)`.
//   import { updateIntervalOrLogScaleForNiceOrAligned } from './axisHelper';
//       -> axisHelper.swift (`axisHelper`).
//   import { calcNiceForTimeScale } from '../scale/Time';         -> scale/TimeScale.swift, a bare free function.
//   import type LogScale from '../scale/Log';                     -> scale/LogScale.swift.
//   import Scale from '../scale/Scale';                           -> scale/Scale.swift.
//   import { adoptScaleExtentKindMapping, adoptScaleRawExtentInfoAndPrepare, ScaleExtentFixMinMax,
//            ScaleRawExtentResultFinal } from './scaleRawExtentInfo';
//       -> scaleRawExtentInfo.swift; the `adopt*` functions are bare free functions.
//   import { getScaleLinearSpanEffective } from '../scale/scaleMapper';
//       -> scale/scaleMapper.swift, a bare free function.
//   import { NullUndefined } from '../util/types';                -> collapses to Optional (CONVENTIONS §6).
//   import type GlobalModel from '../model/Global';               -> `GlobalModel`.
//   import type Axis from './Axis';                               -> `Axis` (`scaleCalcNice`'s `axisLike` uses
//          the narrow ScaleCalcNiceAxisLike struct below).


// ------ START: LinearIntervalScaleStub Nice ------

// upstream: scale param is `(IntervalScale | LogScale) & Scale`. Swift has no intersection/union types,
//   so it is typed `Scale` (matching `ScaleCalcNiceMethod`) and downcast to the concrete kind below.
func calcNiceForIntervalOrLogScale(
    _ scale: Scale,
    _ opt: ScaleCalcNiceMethodOpt
) {
    // [CAVEAT]: If updating this impl, need to sync it to `axisAlignTicks.ts`.

    let isTargetLogScale = helper.isLogScale(scale)
    let intervalStub: IntervalScale = isTargetLogScale ? (scale as! LogScale).intervalStub : (scale as! IntervalScale)

    let fixMinMax = opt.fixMinMax ?? []
    let oldOutermostExtent: [Double]? = isTargetLogScale ? scale.getExtent() : nil
    let oldIntervalExtent = intervalStub.getExtent()

    var newIntervalExtent = helper.intervalScaleEnsureValidExtent(oldIntervalExtent, fixMinMax, opt.rawExtentResult)

    intervalStub.setExtent(newIntervalExtent[0], newIntervalExtent[1])
    newIntervalExtent = intervalStub.getExtent()

    var config = isTargetLogScale
        ? logScaleCalcNiceTicks(intervalStub, opt)
        : intervalScaleCalcNiceTicks(intervalStub, opt)
    let autoIntervalPrecision = config.intervalPrecision
    let autoInterval = config.interval

    // When auto calculated interval is not preferable, users are allowed to explicity specify
    // `interval`, `min`, `max` to customize the axis. A typical case is, in angle axis with angle
    // 0 - 360, where the internally calculated interval is not 60-based.
    // NOTICE:
    //  - In `xxxAxis.type: 'log'`, ec option `xxxAxis.interval` requires a logarithm-applied
    //    value rather than a value in the raw scale.
    //  - Follow the historical behavior:
    //    - even `interval` is specified, the scale extent is still expanded based on the auto-calculated
    //      interval.
    //    - No validation to the specified `interval`.
    let userInterval = opt.userInterval
    if userInterval != nil {
        config.interval = userInterval!
        config.intervalPrecision = helper.getIntervalPrecision(userInterval!)
    }

    if !fixMinMax[0] {
        newIntervalExtent[0] = number.round(
            number.mathFloor(newIntervalExtent[0] / autoInterval) * autoInterval, autoIntervalPrecision!
        )
    }
    if !fixMinMax[1] {
        newIntervalExtent[1] = number.round(
            number.mathCeil(newIntervalExtent[1] / autoInterval) * autoInterval, autoIntervalPrecision!
        )
    }
    if userInterval != nil { // Historical behavior.
        config.niceExtent = newIntervalExtent   // newIntervalExtent.slice() (Swift arrays are value types)
    }

    // `axisHelper.updateIntervalOrLogScaleForNiceOrAligned` — enum-namespace assumption; see import note.
    axisHelper.updateIntervalOrLogScaleForNiceOrAligned(
        scale,
        fixMinMax,
        oldIntervalExtent,
        newIntervalExtent,
        oldOutermostExtent,
        config
    )
}

// ------ END: LinearIntervalScaleStub Nice ------


// ------ START: IntervalScale Nice ------

// upstream opt: Pick<ScaleCalcNiceMethodOpt, 'splitNumber' | 'minInterval' | 'maxInterval' | 'userInterval'>.
//   Swift has no `Pick`; the full `ScaleCalcNiceMethodOpt` is passed (only those fields are read).
func intervalScaleCalcNiceTicks(
    _ scale: IntervalScale,
    _ opt: ScaleCalcNiceMethodOpt
) -> IntervalScaleConfig {
    let splitNumber = helper.ensureValidSplitNumber(opt.splitNumber, 5)
    // Use the span in the innermost linear space to calculate nice ticks.
    let span = getScaleLinearSpanEffective(scale)

    // Upstream asserts `isFinite(span) && span > 0` here in its development build. The option can cause it, with
    //   breaks that cover the whole extent, so it is no assertion here.
    if !(span.isFinite && span > 0) {
        log.warn("The extent of an axis is empty, see its min, max and breaks.")
    }

    let minInterval = opt.minInterval
    let maxInterval = opt.maxInterval

    var interval = number.nice(span / splitNumber, .round)
    if let minInterval = minInterval, interval < minInterval {
        interval = minInterval
    }
    if let maxInterval = maxInterval, interval > maxInterval {
        interval = maxInterval
    }

    let intervalPrecision = helper.getIntervalPrecision(interval)
    let extent = scale.getExtent()
    // By design, the `niceExtent` is inside the original extent
    let niceExtent = [
        number.round(number.mathCeil(extent[0] / interval) * interval, intervalPrecision),
        number.round(number.mathFloor(extent[1] / interval) * interval, intervalPrecision)
    ]

    return IntervalScaleConfig(interval: interval, intervalPrecision: intervalPrecision, niceExtent: niceExtent)
}

// ------ END: IntervalScale Nice ------


// ------ START: LogScale Nice ------

// upstream opt: Pick<ScaleCalcNiceMethodOpt, 'splitNumber' | 'minInterval' | 'maxInterval' | 'userInterval'>.
func logScaleCalcNiceTicks(
    _ intervalStub: IntervalScale,
    _ opt: ScaleCalcNiceMethodOpt
) -> IntervalScaleConfig {
    // [CAVEAT]: If updating this impl, need to sync it to `axisAlignTicks.ts`.

    let splitNumber = helper.ensureValidSplitNumber(opt.splitNumber, 10)
    // Find nice ticks in the "logarithmic space". Notice that "logarithmic space" is a middle space
    // rather than the innermost linear space when axis breaks exist.
    let intervalExtent = intervalStub.getExtent()
    // But use the span in the innermost linear space to calculate nice ticks.
    let span = getScaleLinearSpanEffective(intervalStub)

    if __DEV__ {
        util.assert(span.isFinite && span > 0) // It should be ensured by `intervalScaleEnsureValidExtent`.
    }

    // Interval should be integer
    var interval = number.mathMax(number.quantity(span), 1)
    let err = splitNumber / span * interval
    // Filter ticks to get closer to the desired count.
    if err <= 0.5 {
        // TODO: support other bases other than 10?
        interval *= 10
    }

    let intervalPrecision = helper.getIntervalPrecision(interval)
    // For LogScale, we use a `niceExtent` in the "logarithmic space" rather than
    // the original "pow space", because it is used in `intervalStub.getTicks()` thereafter.
    let niceExtent: [Double] = [
        number.round(number.mathCeil(intervalExtent[0] / interval) * interval, intervalPrecision),
        number.round(number.mathFloor(intervalExtent[1] / interval) * interval, intervalPrecision)
    ]

    return IntervalScaleConfig(interval: interval, intervalPrecision: intervalPrecision, niceExtent: niceExtent)
}

// ------ END: LogScale Nice ------


// ------ START: scaleCalcNice Entry ------

// upstream: export type ScaleCalcNiceMethod = (scale: Scale, opt: ScaleCalcNiceMethodOpt) => void;
public typealias ScaleCalcNiceMethod = (Scale, ScaleCalcNiceMethodOpt) -> Void

// upstream: type ScaleCalcNiceMethodOpt = { splitNumber?; minInterval?; maxInterval?; userInterval?;
//                                           userIntervalUseLegacy?; fixMinMax?; rawExtentResult?; };
public struct ScaleCalcNiceMethodOpt {
    public var splitNumber: Double?
    public var minInterval: Double?
    public var maxInterval: Double?
    public var userInterval: Double?
    public var userIntervalUseLegacy: Bool?
    public var fixMinMax: ScaleExtentFixMinMax?
    public var rawExtentResult: ScaleRawExtentResultFinal?
    public init(
        splitNumber: Double? = nil,
        minInterval: Double? = nil,
        maxInterval: Double? = nil,
        userInterval: Double? = nil,
        userIntervalUseLegacy: Bool? = nil,
        fixMinMax: ScaleExtentFixMinMax? = nil,
        rawExtentResult: ScaleRawExtentResultFinal? = nil
    ) {
        self.splitNumber = splitNumber
        self.minInterval = minInterval
        self.maxInterval = maxInterval
        self.userInterval = userInterval
        self.userIntervalUseLegacy = userIntervalUseLegacy
        self.fixMinMax = fixMinMax
        self.rawExtentResult = rawExtentResult
    }
}

// upstream: the inline object type `{ scale: Scale, model: AxisBaseModel }` of `scaleCalcNice`'s
//   `axisLike` param. Modeled as a small struct so call sites keep `axisLike.scale` / `axisLike.model`.
//   upstream passes an `Axis` here (Axis has `scale`/`model`); modeled as this narrow struct
//   to keep call sites `axisLike.scale` / `axisLike.model`.
public struct ScaleCalcNiceAxisLike {
    public var scale: Scale
    public var model: AxisBaseModel
    public init(scale: Scale, model: AxisBaseModel) {
        self.scale = scale
        self.model = model
    }
}

/**
 * NOTE: See the summary of the process of extent determination in the comment of `scaleMapper.setExtent`.
 *
 * Calculate a "nice" extent and "nice" ticks configs based on the current scale extent and ec options.
 * scale extent will be modified, and config may be set to the scale.
 *
 * @see SCALE_EXTENT_CONSTRUCTION for the full processing flow.
 */
public func scaleCalcNice(
    _ axisLike: ScaleCalcNiceAxisLike
) {
    let scale = axisLike.scale
    // upstream: const model = axisLike.model as AxisBaseModel<NumericAxisBaseOptionCommon>;
    let model = axisLike.model

    let axis = model.axis
    let ecModel = model.ecModel
    if __DEV__ {
        // upstream: assert(axis && ecModel). note: `model.axis` is a non-optional `Any` in this
        //   port (see AxisBaseModel.swift), so only `ecModel` truthiness is asserted here.
        util.assert(ecModel != nil)
    }

    // `model.axis` is `Any` on AxisBaseModel; narrow to the real `Axis` for `scaleCalcNice2`.
    scaleCalcNice2(scale, model, axis as? Axis, ecModel, nil)
}

/**
 * @see SCALE_EXTENT_CONSTRUCTION for the full processing flow.
 */
public func scaleCalcNice2(
    _ scale: Scale,
    _ model: AxisBaseModel,
    // Some call from external source, such as echarts-gl, may have no `axis` and `ecModel`,
    // but has `externalDataExtent`.
    // upstream: axis: Axis | NullUndefined.
    _ axis: Axis?,
    _ ecModel: GlobalModel?,
    _ externalDataExtent: [Double]?
) {

    let rawExtentResult = adoptScaleRawExtentInfoAndPrepare(scale, model, ecModel, axis, externalDataExtent)

    let isIntervalOrTime = helper.isIntervalScale(scale) || helper.isTimeScale(scale)
    scaleCalcNiceDirectly(scale, ScaleCalcNiceMethodOpt(
        splitNumber: number.optionNumber(model.get("splitNumber")), // Backward compat - not get('xxx', true).
        minInterval: isIntervalOrTime ? number.optionNumber(model.get("minInterval")) : nil,
        maxInterval: isIntervalOrTime ? number.optionNumber(model.get("maxInterval")) : nil,
        userInterval: number.optionNumber(model.get("interval")), // Backward compat - not get('xxx', true).
        fixMinMax: rawExtentResult.fixMM,
        rawExtentResult: rawExtentResult
    ))

    if let axis = axis, let ecModel = ecModel {
        adoptScaleExtentKindMapping(axis, scale, rawExtentResult, ecModel)
    }

    if __DEV__ {
        scale.freeze()
    }
}

public func scaleCalcNiceDirectly(
    _ scale: Scale,
    _ opt: ScaleCalcNiceMethodOpt
) {
    guard let calcNice = scaleCalcNiceMethods[scale.type] else {
        log.error("Unknown scale type: \(scale.type)")
        return
    }
    calcNice(scale, opt)
}

let scaleCalcNiceMethods: [AxisScaleType: ScaleCalcNiceMethod] = [
    "interval": calcNiceForIntervalOrLogScale,
    "log": calcNiceForIntervalOrLogScale,
    // `calcNiceForTimeScale` takes a concrete `TimeScale` (TS bivariance) — wrapped with a downcast.
    "time": { scale, opt in calcNiceForTimeScale(scale as! TimeScale, opt) },
    // upstream: ordinal: noop. `noop` takes no args here; wrapped to fit `ScaleCalcNiceMethod`.
    "ordinal": { _, _ in util.noop() },
]

// ------ END: scaleCalcNice Entry ------
