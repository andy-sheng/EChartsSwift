// Ported from echarts/src/coord/axisCommonTypes.ts — keep in sync with upstream
//
// Only `AxisScaleType` is ported here (it is needed by scale/Scale.swift). The axis option interfaces
//   are dynamic option bags (e.g. `AxisBaseOption` = `[String: Any]` in axisModelCreator.swift).

import Foundation

// upstream: export type AxisScaleType = 'ordinal' | 'interval' | 'log' | 'time';
//   No string unions in Swift → a `String` alias.
public typealias AxisScaleType = String
