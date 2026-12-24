// Ported from echarts/src/layout/barCommon.ts — keep in sync with upstream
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
//   import { assert } from 'zrender/src/core/util';                          -> `util.assert` (ZRenderKit Core/util.swift)
//   import { createMetricsNonOrdinalLinearPositiveMinGap } from '../chart/helper/axisSnippets';
//       -> chart/helper/axisSnippets.swift.
//   import type Axis from '../coord/Axis';                                   -> Axis (coord/Axis.swift)
//   import { AxisStatKey, requireAxisStatistics } from '../coord/axisStatistics';
//       -> AxisStatKey / requireAxisStatistics (coord/axisStatistics.swift, top-level free symbols)
//   import { EChartsExtensionInstallRegisters } from '../extension';
//       -> EChartsExtensionInstallRegisters (coord/axisStatistics.swift)
//   import { isNullableNumberFinite } from '../util/number';                 -> `number.isNullableNumberFinite` (util/number.swift)


// upstream `BaseBarSeriesSubType = typeof SERIES_TYPE_BAR | typeof SERIES_TYPE_PICTORIAL_BAR`
//   (a union of string literals). The literal-union brand is dropped in Swift (aliased to String),
//   matching `ComponentSubType = String` used by `AxisStatKeyedClient.seriesType`.
public typealias BaseBarSeriesSubType = String

public let SERIES_TYPE_BAR = "bar"
public let SERIES_TYPE_PICTORIAL_BAR = "pictorialBar"


// upstream `coordSysType: 'cartesian2d' | 'polar'` (string-literal union) modeled as String.
public func requireAxisStatisticsForBaseBar(
    _ registers: EChartsExtensionInstallRegisters,
    _ axisStatKey: AxisStatKey,
    _ seriesType: BaseBarSeriesSubType,
    _ coordSysType: String
) {
    requireAxisStatistics(
        registers,
        AxisStatKeyedClient(
            key: axisStatKey,
            seriesType: seriesType,
            coordSysType: coordSysType,
            getMetrics: createMetricsNonOrdinalLinearPositiveMinGap
        )
    )
}

// See cases in `test/bar-start.html` and `#7412`, `#8747`.
public func getStartValue(_ baseAxis: Axis) -> Double {
    // POTENTIAL-BUG: `Scale.rawExtentInfo` is `ScaleRawExtentInfo?`; upstream treats it as present here
    //   (it is created by the coord-sys pipeline before layout). Force-unwrap mirrors upstream's
    //   optimistic access — a latent SIGTRAP if getStartValue is ever called before rawExtentInfo is set.
    let val = baseAxis.scale.rawExtentInfo!.makeRenderInfo().startValue
    if __DEV__ {
        util.assert(number.isNullableNumberFinite(val))
    }
    // POTENTIAL-BUG: upstream returns `number` directly; `startValue` is `number | undefined` (Pick of
    //   `ScaleRawExtentInternal`). The __DEV__ assert above guarantees it is finite when reached in dev,
    //   but the release-mode force-unwrap traps if startValue is nil (mirrors upstream optimistic typing).
    return val!
}
