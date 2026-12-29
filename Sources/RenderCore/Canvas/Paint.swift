// RenderCore — what an element is painted with, in values that every platform can use. Hand-written, not a
// translation.
//
// The unions and defaults of zrender's style bags are resolved here, once for all platforms: solid colors to
// numbers, dash names to lengths, `strokeNoScale`, the paint box of a gradient. A backend only converts the result
// to the types of its drawing API.

import Foundation
import ZRenderKit

// MARK: - Color

/// An sRGB color. The components go from 0 to 1 and are not multiplied by the alpha.
public struct RGBAColor: Hashable {
    public var red: Double
    public var green: Double
    public var blue: Double
    public var alpha: Double

    public init(red: Double, green: Double, blue: Double, alpha: Double = 1) {
        self.red = red
        self.green = green
        self.blue = blue
        self.alpha = alpha
    }

    /// A CSS color with its alpha multiplied by `alpha`. `nil` for `none` and for what is not a color.
    public init?(css: String, alpha: Double = 1) {
        if css == "none" { return nil }
        let key = CSSColorKey(css: css, alpha: alpha)
        if let color = parsedColors[key] {
            self = color
            return
        }
        // color.parse → [r, g, b, a] with r/g/b in 0..255 and a in 0..1.
        guard let rgba = color.parse(css) else { return nil }
        self.init(red: rgba[0] / 255, green: rgba[1] / 255, blue: rgba[2] / 255, alpha: rgba[3] * alpha)
        if parsedColors.count >= 512 { parsedColors.removeAll(keepingCapacity: true) }
        parsedColors[key] = self
    }

    /// The color of a paint. Gradients and patterns have none.
    public init?(_ paint: ZRColor?, alpha: Double = 1) {
        guard case .string(let css)? = paint else { return nil }
        self.init(css: css, alpha: alpha)
    }

    public func with(alpha: Double) -> RGBAColor {
        return RGBAColor(red: red, green: green, blue: blue, alpha: alpha)
    }
}

/// The elements of a series share a few colors, and each one is resolved again on every frame. Like the cache of
/// `color.parse`, it belongs to the thread that draws.
private struct CSSColorKey: Hashable {
    let css: String
    let alpha: Double
}
private var parsedColors: [CSSColorKey: RGBAColor] = [:]

// MARK: - Paths

public enum LineCap: Int32 {
    case butt, round, square

    init(_ name: String?) {
        switch name {
        case "round": self = .round
        case "square": self = .square
        default: self = .butt   // canvas default
        }
    }
}

public enum LineJoin: Int32 {
    case miter, round, bevel

    init(_ name: String?) {
        switch name {
        case "round": self = .round
        case "bevel": self = .bevel
        default: self = .miter  // canvas default
        }
    }
}

/// The paint of one fill and one stroke.
public struct PaintStyle {
    /// The solid colors, already multiplied by `fillOpacity` and `strokeOpacity`. `nil` for no paint, a gradient
    /// or a pattern.
    public var fill: RGBAColor?
    public var stroke: RGBAColor?

    public var fillGradient: Gradient?
    public var strokeGradient: Gradient?
    public var fillPattern: Pattern?
    public var strokePattern: Pattern?

    /// What the alpha of a gradient or pattern still has to be multiplied by.
    public var fillAlpha: Double = 1
    public var strokeAlpha: Double = 1

    public var lineWidth: Double = 1
    /// `nil` means a solid line.
    public var lineDash: [Double]?
    public var lineDashOffset: Double = 0
    public var lineCap: LineCap = .butt
    public var lineJoin: LineJoin = .miter
    public var miterLimit: Double = 10

    /// The opacity of the element. It is a state of the canvas, not part of the colors.
    public var opacity: Double = 1
    /// SVG paint-order: the stroke is below the fill.
    public var strokeFirst: Bool = false

    /// What the coordinates of a gradient without `global` refer to: the bounding rect of the element
    /// (canvas/graphic.ts `rect = el.getBoundingRect()`), in the space of its geometry.
    public var boundingRect: BoundingRect?

    public init() {}

    public init(_ style: PathStyleProps) {
        fillAlpha = style.fillOpacity ?? 1
        strokeAlpha = style.strokeOpacity ?? 1
        fill = RGBAColor(style.fill, alpha: fillAlpha)
        stroke = RGBAColor(style.stroke, alpha: strokeAlpha)
        (fillGradient, fillPattern) = Self.paintObject(style.fill)
        (strokeGradient, strokePattern) = Self.paintObject(style.stroke)

        lineWidth = style.lineWidth ?? 1
        lineDash = lineDashLengths(style.lineDash, lineWidth)
        lineDashOffset = style.lineDashOffset ?? 0
        lineCap = LineCap(style.lineCap)
        lineJoin = LineJoin(style.lineJoin)
        miterLimit = style.miterLimit ?? 10
        opacity = style.opacity ?? 1
        strokeFirst = style.strokeFirst ?? false
    }

    /// The paint of `path` in its own coordinate space: its style plus what only the element knows.
    /// `nil` when the path has no style.
    public init?(_ path: Path) {
        guard let style = path.pathStyle else { return nil }
        self.init(style)

        // strokeNoScale: the stroke keeps its authored width and dash whatever the element's scale
        // (upstream `bindPathAndTextCommonStyle` and dashStyle.ts `getLineDash`). The element's
        // transform is on the canvas when the path is stroked, so divide by its scale to cancel it —
        // otherwise a symbol built as a 2×2 shape scaled by size/2 would stroke size/2× too thick.
        if style.strokeNoScale == true {
            let lineScale = path.getLineScale()
            if lineScale > 1e-10 && lineScale != 1 {
                lineWidth /= lineScale
                lineDash = lineDash?.map { $0 / lineScale }
                lineDashOffset /= lineScale
            }
        }

        if fillGradient != nil || strokeGradient != nil { boundingRect = path.getBoundingRect() }
    }

    private static func paintObject(_ paint: ZRColor?) -> (Gradient?, Pattern?) {
        switch paint {
        case .linearGradient(let gradient)?: return (gradient, nil)
        case .radialGradient(let gradient)?: return (gradient, nil)
        case .pattern(let pattern)?: return (nil, pattern)
        case .string?, nil: return (nil, nil)
        }
    }
}

/// zrender's `normalizeLineDash` (canvas/dashStyle.ts): the names mean multiples of the line width.
private func lineDashLengths(_ dash: LineDash?, _ lineWidth: Double) -> [Double]? {
    switch dash {
    case .values(let values)? where !values.isEmpty: return values
    case .dashed? where lineWidth > 0: return [4 * lineWidth, 2 * lineWidth]
    case .dotted? where lineWidth > 0: return [lineWidth]
    default: return nil
    }
}

// MARK: - Gradients

/// Where a gradient runs, in the space of the painted path. The end colors extend beyond it, as in canvas.
public enum GradientGeometry {
    case linear(x: Double, y: Double, x2: Double, y2: Double)
    case radial(x: Double, y: Double, r: Double)

    /// `createLinearGradient` / `createRadialGradient` (canvas/helper.ts). `rect` is the rect that relative
    /// (`!global`) coordinates refer to.
    public init?(_ gradient: Gradient, rect: BoundingRect?) {
        if let g = gradient as? LinearGradient {
            var x = g.x, y = g.y, x2 = g.x2, y2 = g.y2
            if !g.global, let rect = rect {
                x = x * rect.width + rect.x
                x2 = x2 * rect.width + rect.x
                y = y * rect.height + rect.y
                y2 = y2 * rect.height + rect.y
            }
            self = .linear(
                x: x.isFinite ? x : 0, y: y.isFinite ? y : 0,
                x2: x2.isFinite ? x2 : 1, y2: y2.isFinite ? y2 : 0
            )
        }
        else if let g = gradient as? RadialGradient {
            var x = g.x, y = g.y, r = g.r
            if !g.global, let rect = rect {
                x = x * rect.width + rect.x
                y = y * rect.height + rect.y
                r = r * Swift.min(rect.width, rect.height)
            }
            self = .radial(
                x: x.isFinite ? x : 0.5, y: y.isFinite ? y : 0.5, r: r >= 0 && r.isFinite ? r : 0.5
            )
        }
        else {
            return nil
        }
    }
}

extension Gradient {
    /// The stops whose color can be parsed, with their alpha multiplied by `alpha`.
    public func resolvedStops(alpha: Double) -> [(offset: Double, color: RGBAColor)] {
        return colorStops.compactMap { stop in
            RGBAColor(css: stop.color, alpha: alpha).map { (stop.offset, $0) }
        }
    }
}

// MARK: - Text

public enum TextAlign: Int32 {
    case left, center, right

    init(_ name: String?) {
        switch name {
        case "right", "end": self = .right
        case "center": self = .center
        default: self = .left
        }
    }
}

public enum TextBaseline: Int32 {
    case alphabetic, top, middle, bottom

    init(_ name: String?) {
        switch name {
        case "top", "hanging": self = .top
        case "middle": self = .middle
        case "bottom", "ideographic": self = .bottom
        default: self = .alphabetic
        }
    }
}

/// The paint of one line of text.
public struct TextStyle {
    public var font = FontDescription()
    public var fill: RGBAColor?
    public var stroke: RGBAColor?
    public var lineWidth: Double = 1
    public var lineDash: [Double]?
    public var lineDashOffset: Double = 0
    public var lineCap: LineCap = .butt
    public var lineJoin: LineJoin = .miter
    /// zrender uses 2 for text (`DEFAULT_TSPAN_STYLE`): glyph corners are so sharp that the canvas
    /// default of 10 draws long spikes on letters like M, W and A.
    public var miterLimit: Double = 10
    public var textAlign: TextAlign = .left
    public var textBaseline: TextBaseline = .alphabetic
    public var strokeFirst: Bool = false

    public init() {}

    public init(_ style: TSpanStyleProps) {
        font = FontDescription(style)
        // Gradient / pattern text is not painted. Upstream's canvas painter does not support it either:
        // `brushText` never assigns the gradient, so the text takes whatever fillStyle was set before.
        fill = RGBAColor(style.fill, alpha: style.fillOpacity ?? 1)
        stroke = RGBAColor(style.stroke, alpha: style.strokeOpacity ?? 1)
        lineWidth = style.lineWidth ?? 1
        lineDash = lineDashLengths(style.lineDash, lineWidth)
        lineDashOffset = style.lineDashOffset ?? 0
        lineCap = LineCap(style.lineCap)
        lineJoin = LineJoin(style.lineJoin)
        miterLimit = style.miterLimit ?? 10
        textAlign = TextAlign(style.textAlign)
        textBaseline = TextBaseline(style.textBaseline)
        strokeFirst = style.strokeFirst ?? false
    }
}

// MARK: - Shadow

/// In units of the surface. A transform does not apply to it, as in canvas.
public struct ShadowStyle: Equatable {
    public var blur: Double
    public var color: RGBAColor
    public var offsetX: Double
    public var offsetY: Double

    public init(blur: Double, color: RGBAColor, offsetX: Double, offsetY: Double) {
        self.blur = blur
        self.color = color
        self.offsetX = offsetX
        self.offsetY = offsetY
    }

    /// `nil` when the style draws no shadow.
    init?(blur: Double?, offsetX: Double?, offsetY: Double?, color css: String?) {
        let blur = blur ?? 0, offsetX = offsetX ?? 0, offsetY = offsetY ?? 0
        if blur == 0 && offsetX == 0 && offsetY == 0 { return nil }
        guard let css = css, let color = RGBAColor(css: css), color.alpha > 0 else { return nil }
        self.init(blur: blur, color: color, offsetX: offsetX, offsetY: offsetY)
    }
}

// MARK: - Blend mode

/// The `globalCompositeOperation`s of canvas that a platform can be asked for. The raw values are part of the
/// draw list format.
public enum BlendMode: Int32 {
    case sourceOver, lighter, multiply, screen, overlay, darken, lighten, colorDodge, colorBurn, hardLight,
         softLight, difference, exclusion, hue, saturation, color, luminosity, destinationOut, copy, xor

    /// zrender's `style.blend`. An unknown name is ignored, as in canvas.
    public init(_ name: String?) {
        switch name {
        case "lighter": self = .lighter
        case "multiply": self = .multiply
        case "screen": self = .screen
        case "overlay": self = .overlay
        case "darken": self = .darken
        case "lighten": self = .lighten
        case "color-dodge": self = .colorDodge
        case "color-burn": self = .colorBurn
        case "hard-light": self = .hardLight
        case "soft-light": self = .softLight
        case "difference": self = .difference
        case "exclusion": self = .exclusion
        case "hue": self = .hue
        case "saturation": self = .saturation
        case "color": self = .color
        case "luminosity": self = .luminosity
        case "destination-out": self = .destinationOut
        case "copy": self = .copy
        case "xor": self = .xor
        default: self = .sourceOver
        }
    }
}
