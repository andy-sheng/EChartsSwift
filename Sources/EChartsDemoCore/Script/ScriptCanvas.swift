// ScriptCanvas.swift — the picture of a `<canvas>` that an example draws for a pattern. Hand-written.

import CoreGraphics
import CoreText
import Foundation
import ImageIO
import JavaScriptCore
import ZRenderKit

extension ScriptBridge {

    /// Replays the calls that the prelude has recorded, and returns the picture as a `data:` URL.
    func canvasDataURL(_ canvas: JSObjectRef) -> String? {
        let width = number(property(canvas, "width")), height = number(property(canvas, "height"))
        guard width >= 1, height >= 1, width <= 4096, height <= 4096,
              let ops = swift(property(canvas, "ops")) as? [Any],
              let context = CGContext(
                  data: nil, width: Int(width), height: Int(height), bitsPerComponent: 8, bytesPerRow: 0,
                  space: CGColorSpace(name: CGColorSpace.sRGB)!,
                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        context.translateBy(x: 0, y: height)
        context.scaleBy(x: 1, y: -1)
        var painter = ScriptCanvasPainter(context: context, height: height)
        for case let op as [Any] in ops {
            guard let name = op.first as? String else { continue }
            painter.perform(name, Array(op.dropFirst()))
        }
        let data = NSMutableData()
        guard let image = context.makeImage(),
              let destination = CGImageDestinationCreateWithData(data, "public.png" as CFString, 1, nil)
        else { return nil }
        CGImageDestinationAddImage(destination, image, nil)
        guard CGImageDestinationFinalize(destination) else { return nil }
        return "data:image/png;base64," + (data as Data).base64EncodedString()
    }
}

private struct ScriptCanvasPainter {
    struct State {
        var fill = "#000", stroke = "#000", font = "10px sans-serif", align = "start", baseline = "alphabetic"
    }

    let context: CGContext
    let height: Double
    private var state = State()
    private var stack: [State] = []

    init(context: CGContext, height: Double) {
        self.context = context
        self.height = height
    }

    private func color(_ css: String) -> CGColor {
        let rgba = ZRenderKit.color.parse(css) ?? [0, 0, 0, 1]
        return CGColor(srgbRed: rgba[0] / 255, green: rgba[1] / 255, blue: rgba[2] / 255, alpha: rgba[3])
    }

    mutating func perform(_ name: String, _ arguments: [Any]) {
        func n(_ index: Int) -> Double { index < arguments.count ? arguments[index] as? Double ?? 0 : 0 }
        let rect = CGRect(x: n(0), y: n(1), width: n(2), height: n(3))
        switch name {
        case "set": set(arguments.first as? String ?? "", arguments.count > 1 ? arguments[1] : NSNull())
        case "save": stack.append(state); context.saveGState()
        case "restore": if let last = stack.popLast() { state = last; context.restoreGState() }
        case "translate": context.translateBy(x: n(0), y: n(1))
        case "rotate": context.rotate(by: n(0))
        case "scale": context.scaleBy(x: n(0), y: n(1))
        case "beginPath": context.beginPath()
        case "closePath": context.closePath()
        case "moveTo": context.move(to: CGPoint(x: n(0), y: n(1)))
        case "lineTo": context.addLine(to: CGPoint(x: n(0), y: n(1)))
        case "rect": context.addRect(rect)
        case "arc":
            // `clockwise` has the opposite sense in a flipped context.
            let counterclockwise = arguments.count > 5 && arguments[5] as? Bool == true
            context.addArc(
                center: CGPoint(x: n(0), y: n(1)), radius: n(2), startAngle: n(3), endAngle: n(4),
                clockwise: counterclockwise)
        case "quadraticCurveTo":
            context.addQuadCurve(to: CGPoint(x: n(2), y: n(3)), control: CGPoint(x: n(0), y: n(1)))
        case "bezierCurveTo":
            context.addCurve(
                to: CGPoint(x: n(4), y: n(5)), control1: CGPoint(x: n(0), y: n(1)),
                control2: CGPoint(x: n(2), y: n(3)))
        case "fill", "stroke":
            // The path of a canvas stays after it was drawn, that of a CGContext does not.
            let path = context.path
            context.drawPath(using: name == "fill" ? .fill : .stroke)
            if let path { context.addPath(path) }
        case "clip": context.clip()
        case "fillRect": context.fill(rect)
        case "strokeRect": context.stroke(rect)
        case "clearRect": context.clear(rect)
        case "fillText", "strokeText": text(arguments.first as? String ?? "", n(1), n(2), name == "fillText")
        default: break
        }
    }

    private mutating func set(_ name: String, _ value: Any) {
        let text = value as? String ?? ""
        let number = value as? Double ?? 0
        switch name {
        case "fillStyle": state.fill = text; context.setFillColor(color(text))
        case "strokeStyle": state.stroke = text; context.setStrokeColor(color(text))
        case "lineWidth": context.setLineWidth(number)
        case "lineCap": context.setLineCap(text == "round" ? .round : text == "square" ? .square : .butt)
        case "lineJoin": context.setLineJoin(text == "round" ? .round : text == "bevel" ? .bevel : .miter)
        case "globalAlpha": context.setAlpha(number)
        case "font": state.font = text
        case "textAlign": state.align = text
        case "textBaseline": state.baseline = text
        default: break
        }
    }

    private func text(_ text: String, _ x: Double, _ y: Double, _ fills: Bool) {
        let size = state.font.range(of: #"[\d.]+(?=px)"#, options: .regularExpression)
            .flatMap { Double(state.font[$0]) } ?? 10
        let isBold = state.font.contains("bold")
        let font = CTFontCreateUIFontForLanguage(isBold ? .emphasizedSystem : .system, size, nil)!
        let attributes: [NSAttributedString.Key: Any] = [
            NSAttributedString.Key(kCTFontAttributeName as String): font,
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): color(fills ? state.fill : state.stroke),
        ]
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attributes))
        let width = CTLineGetTypographicBounds(line, nil, nil, nil)
        let ascent = CTFontGetAscent(font), descent = CTFontGetDescent(font)

        let dx = state.align == "center" ? -width / 2 : state.align == "right" || state.align == "end" ? -width : 0
        var dy = 0.0
        switch state.baseline {
        case "middle": dy = (ascent - descent) / 2
        case "top", "hanging": dy = ascent
        case "bottom", "ideographic": dy = -descent
        default: break
        }
        context.saveGState()
        context.translateBy(x: x + dx, y: y + dy)
        context.scaleBy(x: 1, y: -1)
        context.textMatrix = .identity
        context.textPosition = .zero
        CTLineDraw(line, context)
        context.restoreGState()
    }
}

/// The size in pixels, nil if the platform can not load the image.
func scriptImageSize(_ source: String) -> CGSize? {
    guard let image = platformApi.loadImage(source, {}, {}), CFGetTypeID(image as CFTypeRef) == CGImage.typeID
    else { return nil }
    let bitmap = image as! CGImage
    return CGSize(width: bitmap.width, height: bitmap.height)
}
