// ECharts — what the painter paints with. Hand-written, not a translation.
//
// The core has resolved the unions and the defaults of the styles of ECharts. What is left are the values of the draw list, as
// Core Graphics wants them.

#if canImport(QuartzCore)
import CoreGraphics

/// An sRGB color. The components are not multiplied by the alpha.
struct PaintColor: Hashable {
    /// 0xAARRGGBB
    let word: UInt32

    var alpha: Double { return part(24) }
    var opaque: PaintColor { return PaintColor(word: word | 0xFF00_0000) }

    private func part(_ shift: UInt32) -> Double { return Double(word >> shift & 255) / 255 }

    var cgColor: CGColor {
        if let color = cgColors[self] { return color }
        let color = CGColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: alpha)
        if cgColors.count >= 512 { cgColors.removeAll(keepingCapacity: true) }
        cgColors[self] = color
        return color
    }
}

/// The elements of a series share a few colors. Belongs to the thread that draws.
private var cgColors: [PaintColor: CGColor] = [:]

enum Paint {
    case color(PaintColor)
    case gradient(Gradient)
    case pattern(Pattern)
}

struct Gradient {
    /// In the coordinates of the painted path. The end colors extend beyond it, as in canvas.
    enum Geometry {
        case linear(CGPoint, CGPoint)
        case radial(CGPoint, radius: Double)
    }

    let geometry: Geometry
    let colors: CGGradient

    /// `nil` without a color
    init?(_ geometry: Geometry, _ stops: [(offset: Double, color: PaintColor)]) {
        guard !stops.isEmpty, let colors = CGGradient(
            colorsSpace: CGColorSpaceCreateDeviceRGB(),
            colors: stops.map { $0.color.cgColor } as CFArray,
            locations: stops.map { CGFloat($0.offset) }
        ) else { return nil }
        self.geometry = geometry
        self.colors = colors
    }
}

struct Pattern {
    let image: CGImage
    let repeatsX: Bool
    let repeatsY: Bool
    let alpha: Double
    /// From the pixels of the image to the coordinates of the painted path
    let transform: CGAffineTransform
}

struct LineStyle {
    var width: Double = 1
    var cap: CGLineCap = .butt
    var join: CGLineJoin = .miter
    var miterLimit: Double = 10
    /// Empty for a solid line
    var dash: [CGFloat] = []
    var dashOffset: Double = 0
}

struct TextStyle {
    var font = FontDescription()
    var align: TextAlign = .left
    var baseline: TextBaseline = .alphabetic
}

// The raw values of these types are part of the draw list format.

enum TextAlign: UInt32 {
    case left, center, right
}

enum TextBaseline: UInt32 {
    case alphabetic, top, middle, bottom
}

/// In units of the chart. A transform does not apply to it, as in canvas.
struct ShadowStyle {
    var blur: Double
    var color: PaintColor
    var offsetX: Double
    var offsetY: Double
}

/// The `globalCompositeOperation` of canvas
enum BlendMode: UInt32 {
    case sourceOver, lighter, multiply, screen, overlay, darken, lighten, colorDodge, colorBurn, hardLight,
         softLight, difference, exclusion, hue, saturation, color, luminosity, destinationOut, copy, xor

    var cg: CGBlendMode {
        switch self {
        case .sourceOver:     return .normal
        case .lighter:        return .plusLighter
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
