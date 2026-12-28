// ScriptColor.swift — the paints of EChartsKit in scripts. Hand-written, not a translation.
//
// In a file of its own: `ZRColor` also is a type of ZRenderKit, so this file does not import both modules.

import EChartsKit
import protocol ZRenderKit.LinearGradientObject
import protocol ZRenderKit.RadialGradientObject
import struct ZRenderKit.GradientColorStop

private struct ScriptLinearGradient: LinearGradientObject {
    var id: Double?
    var type = "linear"
    var colorStops: [GradientColorStop]
    var global: Bool?
    var x: Double, y: Double, x2: Double, y2: Double
}

private struct ScriptRadialGradient: RadialGradientObject {
    var id: Double?
    var type = "radial"
    var colorStops: [GradientColorStop]
    var global: Bool?
    var x: Double, y: Double, r: Double
}

/// A plain color of an event or of the params of a formatter. A gradient or pattern has no string.
func scriptColorString(_ value: Any) -> String? {
    guard let color = value as? ZRColor, case .color(let string) = color else { return nil }
    return string
}

/// `itemStyle.color` as a function.
func scriptColorCallback(_ paint: @escaping (CallbackDataParams) -> Any?) -> Any {
    let callback: (CallbackDataParams) -> ZRColor = { params in
        let value = paint(params)
        guard let gradient = value as? [String: Any] else { return .color(value as? String ?? "transparent") }
        func number(_ key: String, _ missing: Double) -> Double { gradient[key] as? Double ?? missing }
        let stops = (gradient["colorStops"] as? [Any] ?? []).compactMap { $0 as? [String: Any] }.map {
            GradientColorStop(offset: $0["offset"] as? Double ?? 0, color: $0["color"] as? String ?? "#000")
        }
        let global = gradient["global"] as? Bool
        if gradient["type"] as? String == "radial" {
            return .radialGradient(ScriptRadialGradient(
                colorStops: stops, global: global, x: number("x", 0.5), y: number("y", 0.5), r: number("r", 0.5)))
        }
        return .linearGradient(ScriptLinearGradient(
            colorStops: stops, global: global,
            x: number("x", 0), y: number("y", 0), x2: number("x2", 1), y2: number("y2", 0)))
    }
    return callback
}
