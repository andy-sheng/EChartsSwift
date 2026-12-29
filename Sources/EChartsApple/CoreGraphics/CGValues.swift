// EChartsApple — the values of RenderCore as Core Graphics types. Hand-written, not a translation.

import Foundation
#if canImport(QuartzCore)
import CoreGraphics
import RenderCore
import ZRenderKit

extension RGBAColor {
    public var cgColor: CGColor {
        if let color = cgColors[self] { return color }
        let color = CGColor(srgbRed: CGFloat(red), green: CGFloat(green), blue: CGFloat(blue), alpha: CGFloat(alpha))
        if cgColors.count >= 512 { cgColors.removeAll(keepingCapacity: true) }
        cgColors[self] = color
        return color
    }
}
/// The elements of a series share a few colors. Belongs to the thread that draws.
private var cgColors: [RGBAColor: CGColor] = [:]

extension CGAffineTransform {
    /// zrender applies a point as `x' = a*x + c*y + e`, `y' = b*x + d*y + f`, as Core Graphics does.
    public init(_ m: MatrixArray) {
        self.init(a: CGFloat(m[0]), b: CGFloat(m[1]), c: CGFloat(m[2]), d: CGFloat(m[3]),
                  tx: CGFloat(m[4]), ty: CGFloat(m[5]))
    }
}

extension LineCap {
    public var cg: CGLineCap {
        switch self {
        case .butt: return .butt
        case .round: return .round
        case .square: return .square
        }
    }
}

extension LineJoin {
    public var cg: CGLineJoin {
        switch self {
        case .miter: return .miter
        case .round: return .round
        case .bevel: return .bevel
        }
    }
}

extension BlendMode {
    public var cg: CGBlendMode {
        switch self {
        case .sourceOver:     return .normal
        case .lighter:        return .plusLighter   // additive — the incremental glow
        case .multiply:       return .multiply
        case .screen:         return .screen
        case .overlay:        return .overlay
        case .darken:         return .darken
        case .lighten:        return .lighten
        case .colorDodge:     return .colorDodge
        case .colorBurn:      return .colorBurn
        case .hardLight:      return .hardLight
        case .softLight:      return .softLight
        case .difference:     return .difference
        case .exclusion:      return .exclusion
        case .hue:            return .hue
        case .saturation:     return .saturation
        case .color:          return .color
        case .luminosity:     return .luminosity
        case .destinationOut: return .destinationOut
        case .copy:           return .copy
        case .xor:            return .xor
        }
    }
}

#endif
