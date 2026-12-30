// ECharts — replays a draw list with Core Graphics. Hand-written, not a translation.
//
// `DrawListReader.kt` of Android does the same with `android.graphics`: keep them in sync.

#if canImport(QuartzCore)
import CoreGraphics
import Foundation

final class DrawListReader {

    enum ReadError: Error, Equatable {
        case notADrawList
        case unknownVersion(UInt32)
        case malformed(at: Int)
    }

    private(set) var width: Double = 0
    private(set) var height: Double = 0
    private(set) var dpr: Double = 1
    private(set) var background: PaintColor?

    private var paths: [UInt32: PaintPath] = [:]
    private var texts: [UInt32: String] = [:]
    private var fonts: [UInt32: FontDescription] = [:]
    private var rects: [UInt32: [CGRect]] = [:]
    private var images: [UInt32: CGImage] = [:]
    private var surfaces: [UInt32: CGRenderer] = [:]

    private var drawing: ArraySlice<UInt32> = []

    // MARK: Frames

    /// Take over the next frame: execute its resource section and keep its drawing section for `draw`.
    func load(_ all: [UInt32]) throws {
        guard all.count >= DrawListFormat.headerWords, all[0] == DrawListFormat.magic else {
            throw ReadError.notADrawList
        }
        guard all[1] == DrawListFormat.version else { throw ReadError.unknownVersion(all[1]) }
        width = float(all[2])
        height = float(all[3])
        dpr = float(all[4])
        background = all[5] == 0 ? nil : PaintColor(word: all[5])
        let resourcesEnd = DrawListFormat.headerWords + Int(all[6])
        guard resourcesEnd + Int(all[7]) == all.count else { throw ReadError.malformed(at: 6) }

        var i = DrawListFormat.headerWords
        while i < resourcesEnd {
            guard i + 1 < resourcesEnd, let op = DrawListResource(rawValue: all[i]), all[i + 1] >= 1,
                  i + 2 + Int(all[i + 1]) <= resourcesEnd else { throw ReadError.malformed(at: i) }
            let end = i + 2 + Int(all[i + 1])
            try execute(op, id: all[i + 2], all[(i + 3)..<end])
            i = end
        }
        drawing = all[resourcesEnd...]
    }

    /// Draw the last frame, without its background.
    func draw(into canvas: CGRenderer) throws {
        try replay(drawing, into: canvas)
    }

    /// The last frame with its background
    func picture() throws -> CGImage? {
        let color = background?.cgColor
        guard let canvas = CGRenderer(width: width, height: height, dpr: dpr, prepare: { context, bounds in
            context.setFillColor(color ?? CGColor(gray: 0, alpha: 0))
            context.fill(bounds)
        }) else { return nil }
        try draw(into: canvas)
        return canvas.ctx.makeImage()
    }

    // MARK: Resources

    private func execute(_ op: DrawListResource, id: UInt32, _ a: ArraySlice<UInt32>) throws {
        let s = a.startIndex
        func need(_ count: Int) throws { if a.count < count { throw ReadError.malformed(at: s) } }
        switch op {
        case .definePath: paths[id] = try PaintPath(a)
        case .deletePath: paths[id] = nil
        case .defineText: texts[id] = try readString(a)
        case .deleteText: texts[id] = nil
        case .defineFont:
            try need(4)
            var font = FontDescription()
            font.size = float(a[s])
            font.bold = a[s + 1] & 1 != 0
            font.italic = a[s + 1] & 2 != 0
            switch a[s + 2] {
            case 0: font.family = .sansSerif
            case 1: font.family = .serif
            case 2: font.family = .monospace
            default: font.family = .named(try readString(a[(s + 3)...]))
            }
            fonts[id] = font
        case .deleteFont: fonts[id] = nil
        case .defineRects:
            rects[id] = stride(from: s, to: a.endIndex - 3, by: 4).compactMap {
                rect(float(a[$0]), float(a[$0 + 1]), float(a[$0 + 2]), float(a[$0 + 3]))
            }
        case .defineSquares:
            try need(1)
            let size = float(a[s])
            rects[id] = stride(from: s + 1, to: a.endIndex - 1, by: 2).compactMap {
                rect(float(a[$0]) - size / 2, float(a[$0 + 1]) - size / 2, size, size)
            }
        case .deleteRects: rects[id] = nil
        case .defineImageURL: images[id] = EChartsImages.image(try readString(a))
        case .defineImagePixels:
            try need(2)
            let pixels = a[(s + 2)...].flatMap { word in
                [UInt8(word >> 16 & 255), UInt8(word >> 8 & 255), UInt8(word & 255), UInt8(word >> 24)]
            }
            images[id] = image(width: Int(a[s]), height: Int(a[s + 1]), pixels)
        case .defineImageScene:
            try need(3)
            guard let canvas = CGRenderer(width: float(a[s]), height: float(a[s + 1]), dpr: float(a[s + 2])) else { return }
            try replay(a[(s + 3)...], into: canvas)
            images[id] = canvas.ctx.makeImage()
        case .deleteImage: images[id] = nil
        case .updateSurface:
            try need(2)
            if surfaces[id] == nil { surfaces[id] = CGRenderer(width: width, height: height, dpr: dpr) }
            guard let surface = surfaces[id] else { return }
            let fade = a[s] & 1 != 0 ? 0 : float(a[s + 1])
            if fade != 1 { surface.fade(fade) }
            try replay(a[(s + 2)...], into: surface)
        case .deleteSurface: surfaces[id] = nil
        }
    }

    private func readString(_ a: ArraySlice<UInt32>) throws -> String {
        guard let length = a.first.map(Int.init), a.count >= 1 + (length + 1) / 2 else {
            throw ReadError.malformed(at: a.startIndex)
        }
        let units = (0..<length).map { UInt16(truncatingIfNeeded: a[a.startIndex + 1 + $0 / 2] >> ($0 % 2 * 16)) }
        return String(decoding: units, as: UTF16.self)
    }

    // MARK: Drawing

    private func replay(_ a: ArraySlice<UInt32>, into canvas: CGRenderer) throws {
        var i = a.startIndex
        try replay(a, &i, into: canvas)
        if i != a.endIndex { throw ReadError.malformed(at: i) }
    }

    /// Returns at the end or behind the `endLayer` that belongs to the present layer.
    private func replay(_ a: ArraySlice<UInt32>, _ i: inout Int, into canvas: CGRenderer) throws {
        // `nil` paints nothing: a gradient without a color, or an image that is not there.
        var paint: Paint?
        var line = LineStyle()

        while i < a.endIndex {
            let at = i
            guard let op = DrawListOp(rawValue: a[i] & 0xFF) else { throw ReadError.malformed(at: i) }
            let count = Int(a[i] >> 8)
            let s = i + 1
            i = s + count
            guard i <= a.endIndex else { throw ReadError.malformed(at: at) }
            func need(_ n: Int) throws { if count < n { throw ReadError.malformed(at: at) } }
            func f(_ k: Int) -> Double { return float(a[s + k]) }
            /// The same, but not NaN or infinite
            func f(_ k: Int, or other: Double) -> Double { return f(k).isFinite ? f(k) : other }
            func matrix(_ k: Int) -> CGAffineTransform {
                return CGAffineTransform(a: f(k), b: f(k + 1), c: f(k + 2), d: f(k + 3), tx: f(k + 4), ty: f(k + 5))
            }
            func stops(from k: Int) -> [(offset: Double, color: PaintColor)] {
                return stride(from: k, to: count - 1, by: 2).map { (f($0), PaintColor(word: a[s + $0 + 1])) }
            }

            switch op {
            case .save: canvas.save()
            case .restore: canvas.restore()
            case .transform:
                try need(6)
                canvas.transform(matrix(0))
            case .opacity:
                try need(1)
                canvas.opacity(f(0))
            case .shadow:
                try need(4)
                canvas.shadow(a[s + 3] == 0 ? nil : ShadowStyle(
                    blur: f(0), color: PaintColor(word: a[s + 3]), offsetX: f(1), offsetY: f(2)
                ))
            case .blend:
                try need(1)
                canvas.blend(BlendMode(rawValue: a[s]) ?? .sourceOver)
            case .clipPath:
                try need(1)
                canvas.clip(paths[a[s]]?.compiled.path, count >= 7 ? matrix(1) : .identity)
            case .clipAll:
                canvas.clip(nil)

            case .paintColor:
                try need(1)
                paint = .color(PaintColor(word: a[s]))
            case .paintLinearGradient:
                try need(4)
                paint = Gradient(
                    .linear(CGPoint(x: f(0, or: 0), y: f(1, or: 0)), CGPoint(x: f(2, or: 1), y: f(3, or: 0))), stops(from: 4)
                ).map(Paint.gradient)
            case .paintRadialGradient:
                try need(3)
                paint = Gradient(
                    .radial(CGPoint(x: f(0, or: 0.5), y: f(1, or: 0.5)), radius: f(2) >= 0 ? f(2, or: 0.5) : 0.5), stops(from: 3)
                ).map(Paint.gradient)
            case .paintPattern:
                try need(8)
                // The numbers of the transform come from the option.
                paint = images[a[s]].map { image in
                    .pattern(Pattern(
                        image: image, repeatsX: a[s + 1] & 1 != 0, repeatsY: a[s + 1] & 2 != 0, alpha: f(2),
                        transform: CGAffineTransform(translationX: f(3), y: f(4)).rotated(by: f(5)).scaledBy(x: f(6), y: f(7))
                    ))
                }
            case .strokeStyle:
                try need(4)
                line.width = f(0)
                line.cap = CGLineCap(rawValue: Int32(a[s + 1] & 0xFF)) ?? .butt
                line.join = CGLineJoin(rawValue: Int32(a[s + 1] >> 8 & 0xFF)) ?? .miter
                line.miterLimit = f(2)
                line.dashOffset = f(3)
                line.dash = count > 4 ? (4..<count).map { CGFloat(f($0)) } : []

            case .fillPath, .strokePath:
                try need(1)
                guard let path = paths[a[s]] else { throw ReadError.malformed(at: at) }
                guard let paint else { break }
                let outline = op == .strokePath ? line : nil
                if count > 1, case .color(let color) = paint, let parts = path.parts(subpaths: Int(a[s + 1])) {
                    canvas.paintParts(parts, color, stroke: outline)
                }
                else if let outline {
                    canvas.stroke(path.compiled, paint, outline)
                }
                else {
                    canvas.fill(path.compiled, paint)
                }
            case .fillRects:
                try need(2)
                guard let rects = rects[a[s]] else { throw ReadError.malformed(at: at) }
                if let paint { canvas.fillRects(rects, paint, compound: a[s + 1] == 1) }
            case .drawText:
                try need(6)
                guard let text = texts[a[s]], let font = fonts[a[s + 1]] else { throw ReadError.malformed(at: at) }
                // A gradient or a pattern is not for texts, as in ECharts.
                guard case .color(let color)? = paint else { break }
                let style = TextStyle(
                    font: font, align: TextAlign(rawValue: a[s + 4] & 0xFF) ?? .left,
                    baseline: TextBaseline(rawValue: a[s + 4] >> 8 & 0xFF) ?? .alphabetic
                )
                canvas.drawText(text, x: f(2), y: f(3), style, color, stroke: a[s + 5] == 1 ? line : nil)
            case .drawImage:
                try need(9)
                // Not there: the host has not loaded it.
                guard let image = images[a[s]] else { continue }
                canvas.drawImage(
                    image,
                    source: f(3) == 0 ? nil : CGRect(x: f(1), y: f(2), width: f(3), height: f(4)),
                    in: CGRect(x: f(5), y: f(6), width: f(7), height: f(8))
                )

            case .beginLayer:
                var end = i
                var failure: Error?
                canvas.drawLayer { layer in
                    do { try replay(a, &end, into: layer) } catch { failure = error }
                }
                if let failure = failure { throw failure }
                i = end
                paint = nil
                line = LineStyle()
            case .endLayer:
                return
            case .drawSurface:
                try need(1)
                if let surface = surfaces[a[s]] { canvas.drawBitmap(surface) }
            }
        }
    }
}

// MARK: - Words

private func float(_ word: UInt32) -> Double {
    return Double(Float(bitPattern: word))
}

private func rect(_ x: Double, _ y: Double, _ width: Double, _ height: Double) -> CGRect? {
    // A missing value of the data
    guard x.isFinite, y.isFinite, width.isFinite, height.isFinite else { return nil }
    return CGRect(x: x, y: y, width: width, height: height)
}

/// `pixels`: red, green, blue and alpha of each one, not premultiplied
private func image(width: Int, height: Int, _ pixels: [UInt8]) -> CGImage? {
    guard width > 0, height > 0, pixels.count / 4 / width >= height,
          let provider = CGDataProvider(data: Data(pixels) as CFData) else { return nil }
    return CGImage(
        width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
        provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
    )
}

#endif
