// RenderCore — replays a draw list on a `SceneCanvas`. Hand-written, not a translation.
//
// The reference for hosts in other languages: what it does with each instruction is what they have to do. The tests
// draw with it what `DrawListRecorder` wrote and compare that with direct drawing.

import Foundation
import ZRenderKit

/// A canvas that also has the bitmaps a draw list needs.
public protocol ReplayCanvas: SceneCanvas {
    /// Multiply all pixels by `alpha`. 0 clears them.
    func fade(_ alpha: Double)
    /// Put `bitmap` over all of this canvas, whatever the transform is.
    func drawBitmap(_ bitmap: Self)
    /// The present pixels as an image.
    func makeImageLike() -> ImageLike?
}

public final class DrawListReader<Canvas: ReplayCanvas> {

    public enum ReadError: Error, Equatable {
        case notADrawList
        case unknownVersion(UInt32)
        case malformed(at: Int)
    }

    public private(set) var width: Double = 0
    public private(set) var height: Double = 0
    public private(set) var dpr: Double = 1
    public private(set) var background: RGBAColor?

    private var paths: [UInt32: PathProxy] = [:]
    private var pathChunks: [UInt32: [PathProxy]] = [:]
    private var texts: [UInt32: String] = [:]
    private var fonts: [UInt32: FontDescription] = [:]
    private var rects: [UInt32: [Double]] = [:]
    private var images: [UInt32: ImageSource] = [:]
    private var surfaces: [UInt32: Canvas] = [:]

    private var drawing: ArraySlice<UInt32> = []

    /// The image of a source that a frame names. The host can take one here that it has loaded: the reader keeps it as long
    /// as the draw list uses it.
    public var imageOfURL: (String) -> ImageSource? = { .url($0) }

    private let makeCanvas: (_ width: Double, _ height: Double, _ dpr: Double) -> Canvas?

    /// `makeCanvas` returns a transparent bitmap for a surface or an image.
    public init(makeCanvas: @escaping (_ width: Double, _ height: Double, _ dpr: Double) -> Canvas?) {
        self.makeCanvas = makeCanvas
    }

    /// The number of resources of each kind, for tests.
    public var resourceCounts: [String: Int] {
        return ["paths": paths.count, "texts": texts.count, "fonts": fonts.count, "rects": rects.count,
                "images": images.count, "surfaces": surfaces.count]
    }

    // MARK: Frames

    /// Take over the next frame: execute its resource section and keep its drawing section for `draw`.
    public func load(_ frame: ContiguousArray<UInt32>) throws {
        guard frame.count >= DrawListFormat.headerWords, frame[0] == DrawListFormat.magic else {
            throw ReadError.notADrawList
        }
        guard frame[1] == DrawListFormat.version else { throw ReadError.unknownVersion(frame[1]) }
        width = float(frame[2])
        height = float(frame[3])
        dpr = float(frame[4])
        background = frame[5] == 0 ? nil : color(frame[5])
        let resourcesEnd = DrawListFormat.headerWords + Int(frame[6])
        guard resourcesEnd + Int(frame[7]) == frame.count else { throw ReadError.malformed(at: 6) }

        let all = Array(frame)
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
    public func draw(into canvas: Canvas) throws {
        try replay(drawing, into: canvas)
    }

    // MARK: Resources

    private func execute(_ op: DrawListResource, id: UInt32, _ a: ArraySlice<UInt32>) throws {
        let s = a.startIndex
        func need(_ count: Int) throws { if a.count < count { throw ReadError.malformed(at: s) } }
        switch op {
        case .definePath:
            paths[id] = try readPath(a)
            pathChunks[id] = nil
        case .deletePath:
            paths[id] = nil
            pathChunks[id] = nil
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
        case .defineRects: rects[id] = a.map(float)
        case .defineSquares:
            try need(1)
            let size = float(a[s])
            rects[id] = stride(from: s + 1, to: a.endIndex - 1, by: 2).flatMap {
                [float(a[$0]) - size / 2, float(a[$0 + 1]) - size / 2, size, size]
            }
        case .deleteRects: rects[id] = nil
        case .defineImageURL: images[id] = imageOfURL(try readString(a))
        case .defineImagePixels:
            try need(2)
            let pixels = a[(s + 2)...].flatMap { word in
                [UInt8(word >> 16 & 255), UInt8(word >> 8 & 255), UInt8(word & 255), UInt8(word >> 24)]
            }
            images[id] = RasterImage(pixelWidth: Int(a[s]), pixelHeight: Int(a[s + 1]), pixels: pixels).map { .image($0) }
        case .defineImageScene:
            try need(3)
            guard let canvas = makeCanvas(float(a[s]), float(a[s + 1]), float(a[s + 2])) else { return }
            try replay(a[(s + 3)...], into: canvas)
            images[id] = canvas.makeImageLike().map { .image($0) }
        case .deleteImage: images[id] = nil
        case .updateSurface:
            try need(2)
            if surfaces[id] == nil { surfaces[id] = makeCanvas(width, height, dpr) }
            guard let surface = surfaces[id] else { return }
            let fade = a[s] & 1 != 0 ? 0 : float(a[s + 1])
            if fade != 1 { surface.fade(fade) }
            try replay(a[(s + 2)...], into: surface)
        case .deleteSurface: surfaces[id] = nil
        }
    }

    private func readPath(_ a: ArraySlice<UInt32>) throws -> PathProxy {
        let path = PathProxy()
        var i = a.startIndex
        while i < a.endIndex {
            guard let verb = DrawListVerb(rawValue: a[i]), i > a.startIndex || verb == .move else {
                throw ReadError.malformed(at: i)
            }
            i += 1
            let count: Int
            switch verb {
            case .move, .line: count = 2
            case .quad: count = 4
            case .cubic: count = 6
            case .close: count = 0
            }
            guard i + count <= a.endIndex else { throw ReadError.malformed(at: i) }
            func p(_ k: Int) -> Double { return float(a[i + k]) }
            switch verb {
            case .move: _ = path.moveTo(p(0), p(1))
            case .line: _ = path.lineTo(p(0), p(1))
            case .quad: _ = path.quadraticCurveTo(p(0), p(1), p(2), p(3))
            case .cubic: _ = path.bezierCurveTo(p(0), p(1), p(2), p(3), p(4), p(5))
            case .close: _ = path.closePath()
            }
            i += count
        }
        return path
    }

    /// The parts of a path of many shapes with so many subpaths each, or `nil` if it is small enough.
    ///
    /// The time of one fill grows with the square of the number of shapes that overlap, and with the area around all
    /// of them. So a part has few shapes, and they are close to each other. The order of the shapes makes no difference
    /// for one paint.
    private func chunks(of path: PathProxy, id: UInt32, subpaths: Int) -> [PathProxy]? {
        if let chunks = pathChunks[id] { return chunks }
        let size = 8
        let data = path.data
        let end = Int(path.len())
        // The shapes: where each one begins in the data, and its first point.
        var shapes: [(start: Int, end: Int, x: Double, y: Double)] = []
        var minX = Double.infinity, minY = Double.infinity, maxX = -Double.infinity, maxY = -Double.infinity
        var count = subpaths
        var i = 0
        while i < end {
            // (`readPath` makes no other commands.)
            switch data[i] {
            case PathProxy.CMD.M:
                if count == subpaths {
                    // (`sorted` needs an order: NaN has none.)
                    let x = data[i + 1].isFinite ? data[i + 1] : 0, y = data[i + 2].isFinite ? data[i + 2] : 0
                    if !shapes.isEmpty { shapes[shapes.count - 1].end = i }
                    shapes.append((i, end, x, y))
                    minX = min(minX, x); minY = min(minY, y); maxX = max(maxX, x); maxY = max(maxY, y)
                    count = 0
                }
                count += 1
                i += 3
            case PathProxy.CMD.L: i += 3
            case PathProxy.CMD.Q: i += 5
            case PathProxy.CMD.C: i += 7
            default: i += 1
            }
        }
        guard shapes.count > size else { return nil }

        // Rows as high as a part is wide, one from left to right and the next one back.
        let area = max(maxX - minX, 1) * max(maxY - minY, 1)
        let height = (area * Double(size) / Double(shapes.count)).squareRoot()
        let order = shapes.indices.map { i -> (row: Double, x: Double, shape: Int) in
            let row = ((shapes[i].y - minY) / height).rounded(.down)
            return (row, row.truncatingRemainder(dividingBy: 2) == 0 ? shapes[i].x : -shapes[i].x, i)
        }.sorted { $0.row != $1.row ? $0.row < $1.row : $0.x < $1.x }

        var chunks: [PathProxy] = []
        for start in stride(from: 0, to: order.count, by: size) {
            let chunk = PathProxy()
            for item in order[start..<min(start + size, order.count)] {
                var i = shapes[item.shape].start
                let end = shapes[item.shape].end
                while i < end {
                    func p(_ k: Int) -> Double { return data[i + k] }
                    switch data[i] {
                    case PathProxy.CMD.M: _ = chunk.moveTo(p(1), p(2)); i += 3
                    case PathProxy.CMD.L: _ = chunk.lineTo(p(1), p(2)); i += 3
                    case PathProxy.CMD.Q: _ = chunk.quadraticCurveTo(p(1), p(2), p(3), p(4)); i += 5
                    case PathProxy.CMD.C: _ = chunk.bezierCurveTo(p(1), p(2), p(3), p(4), p(5), p(6)); i += 7
                    default: _ = chunk.closePath(); i += 1
                    }
                }
            }
            chunks.append(chunk)
        }
        pathChunks[id] = chunks
        return chunks
    }

    private func readString(_ a: ArraySlice<UInt32>) throws -> String {
        guard let length = a.first.map(Int.init), a.count >= 1 + (length + 1) / 2 else {
            throw ReadError.malformed(at: a.startIndex)
        }
        let units = (0..<length).map { UInt16(truncatingIfNeeded: a[a.startIndex + 1 + $0 / 2] >> ($0 % 2 * 16)) }
        return String(decoding: units, as: UTF16.self)
    }

    // MARK: Drawing

    private struct Paint {
        var color: RGBAColor?
        var gradient: Gradient?
        var pattern: Pattern?
        var alpha: Double = 1
    }

    private func replay(_ a: ArraySlice<UInt32>, into canvas: Canvas) throws {
        var i = a.startIndex
        try replay(a, &i, into: canvas)
        if i != a.endIndex { throw ReadError.malformed(at: i) }
    }

    /// Returns at the end or behind the `endLayer` that belongs to the present layer.
    private func replay(_ a: ArraySlice<UInt32>, _ i: inout Int, into canvas: Canvas) throws {
        var paint = Paint()
        var stroke = PaintStyle()
        var opacity = 1.0, hasShadow = false, blend = BlendMode.sourceOver
        var saved: [(Double, Bool, BlendMode)] = []

        func style(stroking: Bool) -> PaintStyle {
            var style = stroke
            style.opacity = opacity
            if stroking {
                (style.stroke, style.strokeGradient, style.strokePattern) = (paint.color, paint.gradient, paint.pattern)
                style.strokeAlpha = paint.alpha
            }
            else {
                (style.fill, style.fillGradient, style.fillPattern) = (paint.color, paint.gradient, paint.pattern)
                style.fillAlpha = paint.alpha
            }
            return style
        }

        while i < a.endIndex {
            let at = i
            guard let op = DrawListOp(rawValue: a[i] & 0xFF) else { throw ReadError.malformed(at: i) }
            let count = Int(a[i] >> 8)
            let s = i + 1
            i = s + count
            guard i <= a.endIndex else { throw ReadError.malformed(at: at) }
            func need(_ n: Int) throws { if count < n { throw ReadError.malformed(at: at) } }
            func f(_ k: Int) -> Double { return float(a[s + k]) }
            func matrix(_ k: Int) -> MatrixArray { return [f(k), f(k + 1), f(k + 2), f(k + 3), f(k + 4), f(k + 5)] }
            func stops(from k: Int) -> [GradientColorStop] {
                return stride(from: k, to: count - 1, by: 2).map {
                    GradientColorStop(offset: f($0), color: css(a[s + $0 + 1]))
                }
            }

            switch op {
            case .save:
                saved.append((opacity, hasShadow, blend))
                canvas.save()
            case .restore:
                if let last = saved.popLast() { (opacity, hasShadow, blend) = last }
                canvas.restore()
            case .transform:
                try need(6)
                canvas.transform(matrix(0))
            case .opacity:
                try need(1)
                opacity = f(0)
                canvas.opacity(opacity)
            case .shadow:
                try need(4)
                hasShadow = a[s + 3] != 0
                canvas.shadow(!hasShadow ? nil : ShadowStyle(
                    blur: f(0), color: color(a[s + 3]), offsetX: f(1), offsetY: f(2)
                ))
            case .blend:
                try need(1)
                blend = BlendMode(rawValue: Int32(bitPattern: a[s])) ?? .sourceOver
                canvas.blend(blend)
            case .clipPath:
                try need(1)
                canvas.clip(paths[a[s]] ?? PathProxy(), count >= 7 ? matrix(1) : nil)
            case .clipAll:
                canvas.clip(PathProxy(), nil)

            case .paintColor:
                try need(1)
                paint = Paint(color: color(a[s]))
            case .paintLinearGradient:
                try need(4)
                paint = Paint(gradient: LinearGradient(f(0), f(1), f(2), f(3), stops(from: 4), true))
            case .paintRadialGradient:
                try need(3)
                paint = Paint(gradient: RadialGradient(f(0), f(1), f(2), stops(from: 3), true))
            case .paintPattern:
                try need(8)
                paint = Paint()
                if let image = images[a[s]] {
                    let mode: ImagePatternRepeat
                    switch a[s + 1] {
                    case 0: mode = .noRepeat
                    case 1: mode = .repeatX
                    case 2: mode = .repeatY
                    default: mode = .repeat
                    }
                    let pattern = Pattern(image, mode)
                    (pattern.x, pattern.y, pattern.rotation) = (f(3), f(4), f(5))
                    (pattern.scaleX, pattern.scaleY) = (f(6), f(7))
                    paint = Paint(pattern: pattern, alpha: f(2))
                }
            case .strokeStyle:
                try need(4)
                stroke.lineWidth = f(0)
                stroke.lineCap = LineCap(rawValue: Int32(a[s + 1] & 0xFF)) ?? .butt
                stroke.lineJoin = LineJoin(rawValue: Int32(a[s + 1] >> 8 & 0xFF)) ?? .miter
                stroke.miterLimit = f(2)
                stroke.lineDashOffset = f(3)
                stroke.lineDash = count > 4 ? (4..<count).map(f) : nil

            case .fillPath, .strokePath:
                try need(1)
                guard let path = paths[a[s]] else { throw ReadError.malformed(at: at) }
                let stroking = op == .strokePath
                let paint = style(stroking: stroking)
                if count > 1, canvas.prefersPathChunks, paint.fill != nil || paint.stroke != nil,
                   let chunks = chunks(of: path, id: a[s], subpaths: Int(a[s + 1])) {
                    canvas.paintChunks(chunks, paint, composited: opacity != 1 || hasShadow || blend != .sourceOver)
                    break
                }
                canvas.setPath(path, percent: 1)
                if stroking { canvas.stroke(paint) } else { canvas.fill(paint) }
            case .fillRects:
                try need(2)
                guard let rects = rects[a[s]] else { throw ReadError.malformed(at: at) }
                canvas.fillRects(rects, style(stroking: false), compound: a[s + 1] == 1,
                                 composited: opacity != 1 || hasShadow || blend != .sourceOver)
            case .drawText:
                try need(6)
                guard let text = texts[a[s]], let font = fonts[a[s + 1]] else { throw ReadError.malformed(at: at) }
                var style = TextStyle()
                style.font = font
                style.textAlign = TextAlign(rawValue: Int32(a[s + 4] & 0xFF)) ?? .left
                style.textBaseline = TextBaseline(rawValue: Int32(a[s + 4] >> 8 & 0xFF)) ?? .alphabetic
                if a[s + 5] == 1 {
                    style.stroke = paint.color
                    style.lineWidth = stroke.lineWidth
                    style.lineDash = stroke.lineDash
                    style.lineDashOffset = stroke.lineDashOffset
                    style.lineCap = stroke.lineCap
                    style.lineJoin = stroke.lineJoin
                    style.miterLimit = stroke.miterLimit
                }
                else {
                    style.fill = paint.color
                }
                canvas.drawText(text, x: f(2), y: f(3), style)
            case .drawImage:
                try need(9)
                // Not there: the host has not loaded it.
                guard let image = images[a[s]] else { continue }
                canvas.drawImage(
                    image,
                    source: f(3) == 0 ? nil : SceneRect(x: f(1), y: f(2), width: f(3), height: f(4)),
                    in: SceneRect(x: f(5), y: f(6), width: f(7), height: f(8))
                )

            case .beginLayer:
                var end = i
                var failure: Error?
                canvas.drawLayer { layer in
                    do { try replay(a, &end, into: layer) } catch { failure = error }
                }
                if let failure = failure { throw failure }
                i = end
                paint = Paint()
                stroke = PaintStyle()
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

private func color(_ word: UInt32) -> RGBAColor {
    func part(_ shift: UInt32) -> Double { return Double(word >> shift & 255) / 255 }
    return RGBAColor(red: part(16), green: part(8), blue: part(0), alpha: part(24))
}

private func css(_ word: UInt32) -> String {
    return "rgba(\(word >> 16 & 255),\(word >> 8 & 255),\(word & 255),\(Double(word >> 24) / 255))"
}
