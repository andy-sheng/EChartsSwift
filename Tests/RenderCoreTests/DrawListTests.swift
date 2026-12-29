import XCTest
import ZRenderKit
@testable import RenderCore

/// Writes the calls down as text, to compare what a reader does with what was recorded.
private final class LoggingCanvas: ReplayCanvas {
    let surfaceWidth: Double
    let surfaceHeight: Double
    let deviceScale: Double
    var log: [String] = []
    var prefersPathChunks = false
    var chunks: [PathProxy] = []

    init(_ width: Double, _ height: Double, _ dpr: Double) {
        (surfaceWidth, surfaceHeight, deviceScale) = (width, height, dpr)
    }

    private func bounds(_ path: PathProxy) -> String {
        let r = path.getBoundingRect()
        return "\(rounded(r.x)),\(rounded(r.y)) \(rounded(r.width))x\(rounded(r.height))"
    }
    private func rounded(_ value: Double) -> Double { return (value * 1000).rounded() / 1000 }
    private func hex(_ color: RGBAColor?) -> String {
        guard let c = color else { return "none" }
        return [c.alpha, c.red, c.green, c.blue].map { String(format: "%02x", Int(($0 * 255).rounded())) }.joined()
    }
    private func paint(_ color: RGBAColor?, _ gradient: Gradient?, _ pattern: ZRenderKit.Pattern?) -> String {
        if let gradient = gradient { return "gradient(\(gradient.colorStops.count), global \(gradient.global))" }
        if let pattern = pattern { return "pattern(\(pattern.repeat), \(pattern.x), \(pattern.scaleX))" }
        return hex(color)
    }
    private var path = ""

    func save() { log.append("save") }
    func restore() { log.append("restore") }
    func transform(_ matrix: MatrixArray) { log.append("transform \((0..<6).map { rounded(matrix[$0]) })") }
    func opacity(_ alpha: Double) { log.append("opacity \(rounded(alpha))") }
    func shadow(_ shadow: ShadowStyle?) { log.append("shadow \(shadow.map { "\($0.blur) \($0.offsetX) \($0.offsetY) " + hex($0.color) } ?? "none")") }
    func blend(_ mode: BlendMode) { log.append("blend \(mode)") }
    func clip(_ path: PathProxy, _ matrix: MatrixArray?) {
        log.append("clip \(path.len() == 0 ? "all" : bounds(path)) \(matrix == nil ? "" : "transformed")")
    }
    func setPath(_ path: PathProxy, percent: Double) { self.path = bounds(path) }
    func fill(_ style: PaintStyle) {
        let paint = paint(style.fill, style.fillGradient, style.fillPattern)
        if paint != "none" { log.append("fill \(path) \(paint)") }
    }
    func stroke(_ style: PaintStyle) {
        if paint(style.stroke, style.strokeGradient, style.strokePattern) == "none" { return }
        log.append("stroke \(path) \(paint(style.stroke, style.strokeGradient, style.strokePattern)) \(style.lineWidth) \(style.lineDash ?? []) \(style.lineDashOffset) \(style.lineCap) \(style.lineJoin) \(style.miterLimit)")
    }
    func paintChunks(_ chunks: [PathProxy], _ style: PaintStyle, composited: Bool) {
        self.chunks = chunks
        log.append("chunks \(chunks.count) \(hex(style.fill)) \(hex(style.stroke))" + (composited ? " composited" : ""))
    }
    func fillRects(_ rects: [Double], _ style: PaintStyle, compound: Bool, composited: Bool) {
        log.append("rects \(rects.map(rounded)) \(paint(style.fill, style.fillGradient, style.fillPattern)) \(compound) \(composited)")
    }
    func drawText(_ text: String, x: Double, y: Double, _ style: TextStyle) {
        log.append("text \(text) \(x),\(y) \(style.font) \(style.textAlign) \(style.textBaseline) fill \(hex(style.fill)) stroke \(hex(style.stroke)) \(style.lineWidth)")
    }
    func drawImage(_ image: ImageSource, source: SceneRect?, in rect: SceneRect) {
        var name = ""
        switch image {
        case .url(let src): name = src
        case .image(let raster as RasterImage): name = "\(raster.pixelWidth)x\(raster.pixelHeight) \(raster.pixels)"
        case .image(let other): name = "\(other)"
        }
        log.append("image \(name) \(source.map { "\($0.x),\($0.y) \($0.width)x\($0.height)" } ?? "all") \(rect.x),\(rect.y) \(rect.width)x\(rect.height)")
    }
    func drawLayer(_ draw: (LoggingCanvas) -> Void) {
        log.append("layer")
        draw(self)
        log.append("end layer")
    }
    func fade(_ alpha: Double) { log.append("fade \(rounded(alpha))") }
    func drawBitmap(_ bitmap: LoggingCanvas) { log.append("surface [\(bitmap.log.joined(separator: "; "))]") }
    func makeImageLike() -> ImageLike? { return "scene [\(log.joined(separator: "; "))]" }
}

private func makeReader() -> DrawListReader<LoggingCanvas> {
    return DrawListReader { LoggingCanvas($0, $1, $2) }
}

private func replay(_ reader: DrawListReader<LoggingCanvas>) throws -> [String] {
    let canvas = LoggingCanvas(reader.width, reader.height, reader.dpr)
    try reader.draw(into: canvas)
    return canvas.log
}

/// The words of the resource section, one entry for each instruction.
private func resources(_ frame: ContiguousArray<UInt32>) -> [DrawListResource] {
    var result: [DrawListResource] = []
    var i = DrawListFormat.headerWords
    while i < DrawListFormat.headerWords + Int(frame[6]) {
        result.append(DrawListResource(rawValue: frame[i])!)
        i += 2 + Int(frame[i + 1])
    }
    return result
}

private func circle(_ cx: Double, _ cy: Double, _ r: Double, fill: String) -> Circle {
    var shape = CircleShape()
    (shape.cx, shape.cy, shape.r) = (cx, cy, r)
    let el = Circle()
    el.setShape(shape)
    var style = PathStyleProps()
    style.fill = .string(fill)
    el.useStyle(style)
    return el
}

private func move(_ el: Element, to x: Double) {
    el.x = x
    el.markRedraw()
    el.updateTransform()
}

final class DrawListTests: XCTestCase {

    private var frames: [ContiguousArray<UInt32>] = []

    private func makePainter() -> DrawListPainter {
        frames = []
        return DrawListPainter(width: 200, height: 100, dpr: 2) { [unowned self] in self.frames.append($0) }
    }

    /// Every kind of element with every kind of state arrives as `drawDisplayList` calls it.
    func testReplayIsWhatWasRecorded() throws {
        let root = Group()

        let plain = rect(10, 20, 30, 40, fill: "#ff0000")
        plain.x = 5
        plain.pathStyle.stroke = .string("rgba(0,0,255,0.5)")
        plain.pathStyle.lineWidth = 3
        plain.pathStyle.lineDash = .values([4, 2, 1])
        plain.pathStyle.lineDashOffset = 7
        plain.pathStyle.lineCap = "round"
        plain.pathStyle.lineJoin = "bevel"
        plain.pathStyle.miterLimit = 4
        plain.pathStyle.opacity = 0.5
        plain.pathStyle.shadowBlur = 6
        plain.pathStyle.shadowOffsetX = 1
        plain.pathStyle.shadowOffsetY = 2
        plain.pathStyle.shadowColor = "rgba(0,0,0,0.25)"
        plain.pathStyle.blend = "lighter"
        root.add(plain)

        let gradient = rect(0, 0, 10, 10, fill: "none")
        gradient.pathStyle.fill = .linearGradient(LinearGradient(0, 0, 1, 0, [
            GradientColorStop(offset: 0, color: "#fff"), GradientColorStop(offset: 1, color: "#000")
        ]))
        root.add(gradient)

        let clipped = Group()
        clipped.setClipPath(rect(0, 0, 50, 50, fill: "#000"))
        clipped.add(circle(20, 20, 10, fill: "#00ff00"))
        root.add(clipped)

        let text = TSpan()
        var textStyle = TSpanStyleProps()
        textStyle.text = "数据 📈 a"
        textStyle.x = 12
        textStyle.y = 34
        textStyle.font = "italic bold 13px sans-serif"
        textStyle.fill = .string("#123456")
        textStyle.stroke = .string("#fff")
        textStyle.lineWidth = 2
        textStyle.textAlign = "center"
        textStyle.textBaseline = "middle"
        text.useStyle(textStyle)
        root.add(text)

        let image = ZRImage()
        var imageStyle = ImageStyleProps()
        imageStyle.image = .image(try XCTUnwrap(RasterImage(pixelWidth: 1, pixelHeight: 2, pixels: [1, 2, 3, 4, 5, 6, 7, 8])))
        imageStyle.x = 1; imageStyle.y = 2; imageStyle.width = 30; imageStyle.height = 40
        imageStyle.sx = 0; imageStyle.sy = 1; imageStyle.sWidth = 1; imageStyle.sHeight = 1
        image.useStyle(imageStyle)
        root.add(image)

        let direct = LoggingCanvas(200, 100, 2)
        renderScene(root, into: direct)

        let recorder = DrawListRecorder(width: 200, height: 100, dpr: 2)
        renderScene(root, into: recorder)
        let reader = makeReader()
        try reader.load(recorder.takeFrame(background: RGBAColor(css: "#fafafa")))
        XCTAssertEqual([reader.width, reader.height, reader.dpr], [200, 100, 2])
        XCTAssertEqual(reader.background, RGBAColor(css: "#fafafa"))

        // The gradient is sent with absolute coordinates, and an odd dash pattern as canvas uses it. A text is filled
        // and stroked in two steps.
        let expected = direct.log.flatMap { line -> [String] in
            if line.hasPrefix("text") {
                return [line.replacingOccurrences(of: "fill ff123456", with: "fill none"),
                        line.replacingOccurrences(of: "stroke ffffffff 2.0", with: "stroke none 1.0")]
            }
            return [line.replacingOccurrences(of: "global false", with: "global true")
                .replacingOccurrences(of: "[4.0, 2.0, 1.0]", with: "[4.0, 2.0, 1.0, 4.0, 2.0, 1.0]")]
        }
        // An element that paints nothing leaves no trace.
        XCTAssertEqual(try replay(reader), expected)
        XCTAssertTrue(direct.log.contains { $0.hasPrefix("text 数据 📈 a") })
    }

    func testResourcesAreSentOnce() throws {
        let painter = makePainter()
        let elements = (0..<20).map { i -> Circle in
            let el = circle(0, 0, 1, fill: "#f00")
            (el.x, el.y) = (Double(i) * 5, 50)
            return el
        }
        let list = elements.map { $0 as Displayable }
        list.forEach { $0.updateTransform() }
        painter.refresh(list)
        XCTAssertEqual(resources(frames[0]), [.definePath], "20 circles have the same geometry")

        painter.refresh(list)
        XCTAssertEqual(frames.count, 1, "nothing changed")

        move(elements[3], to: 99)
        painter.refresh(list)
        XCTAssertEqual(resources(frames[1]), [])

        let reader = makeReader()
        try frames.forEach { try reader.load($0) }
        let log = try replay(reader)
        XCTAssertEqual(log.filter { $0.hasPrefix("fill") }.count, 20)
        XCTAssertEqual(log.filter { $0.contains("99.0") }.count, 1)
    }

    /// The host replays a frame until the next one is there, so nothing of it may be deleted before.
    func testResourcesAreDeletedWithTheNextFrame() throws {
        let painter = makePainter()
        let reader = makeReader()
        autoreleasepool {
            painter.refresh([rect(0, 0, 10, 10, fill: "#f00"), rect(0, 0, 20, 10, fill: "#f00")])
        }
        try reader.load(frames[0])
        XCTAssertEqual(reader.resourceCounts["paths"], 2)
        XCTAssertEqual(try replay(reader).filter { $0.hasPrefix("fill") }.count, 2)

        let el = circle(0, 0, 1, fill: "#f00")
        for x in 1...2 {
            move(el, to: Double(x))
            painter.refresh([el])
            try reader.load(frames[x])
            XCTAssertEqual(try replay(reader).filter { $0.hasPrefix("fill") }.count, 1)
        }
        XCTAssertEqual(reader.resourceCounts["paths"], 1)
    }

    func testAReplacedShapeReplacesItsPath() throws {
        let painter = makePainter()
        let reader = makeReader()
        let el = circle(0, 0, 1, fill: "#f00")
        for r in 1...50 {
            var shape = CircleShape()
            shape.r = Double(r)
            el.setShape(shape)
            painter.refresh([el])
        }
        for frame in frames { try reader.load(frame) }
        XCTAssertEqual(frames.count, 50)
        XCTAssertLessThanOrEqual(reader.resourceCounts["paths"] ?? 0, 2)
        XCTAssertEqual(try replay(reader), ["save", "fill -50.0,-50.0 100.0x100.0 ffff0000", "restore"])
    }

    /// Texts stay for a while, because labels blink and scroll. Images are large and go at once.
    func testUnusedTextsAndImagesAreDeleted() throws {
        let painter = makePainter()
        let reader = makeReader()
        let el = TSpan(), image = ZRImage()
        for i in 0..<200 {
            var style = TSpanStyleProps()
            style.text = "\(i)"
            style.fill = .string("#000")
            el.useStyle(style)
            var imageStyle = ImageStyleProps()
            imageStyle.image = .image(try XCTUnwrap(RasterImage(pixelWidth: 1, pixelHeight: 1, pixels: [1, 1, 1, 255])))
            (imageStyle.width, imageStyle.height) = (5, 5)
            image.useStyle(imageStyle)
            painter.refresh([el, image])
        }
        for frame in frames {
            try reader.load(frame)
            XCTAssertLessThanOrEqual(reader.resourceCounts["texts"] ?? 0, 70)
            XCTAssertLessThanOrEqual(reader.resourceCounts["images"] ?? 0, 2)
        }
        XCTAssertEqual(reader.resourceCounts["fonts"], 1)
    }

    func testAHostThatLostItsResourcesGetsThemAgain() throws {
        let painter = makePainter()
        let el = circle(10, 10, 5, fill: "#f00")
        painter.refresh([el])
        painter.resetResources()
        painter.refresh([el])
        let reader = makeReader()
        try reader.load(frames[1])
        XCTAssertEqual(try replay(reader).filter { $0.hasPrefix("fill") }.count, 1)
    }

    // MARK: Surfaces

    func testMotionBlurKeepsASurfaceForItsLayerOnly() throws {
        let painter = makePainter()
        let below = rect(0, 0, 10, 10, fill: "#f00"), moving = circle(0, 0, 3, fill: "#0f0")
        moving.zlevel = 1
        painter.configLayer(1, LayerConfig(motionBlur: true, lastFrameAlpha: 0.9))
        let reader = makeReader()
        for x in [10.0, 20.0] {
            move(moving, to: x)
            painter.refresh([below, moving])
            try reader.load(try XCTUnwrap(frames.last))
        }
        let log = try replay(reader)
        XCTAssertEqual(log.count, 4)
        XCTAssertEqual(log[1], "fill 0.0,0.0 10.0x10.0 ffff0000")
        XCTAssertTrue(log[3].hasPrefix("surface [fade 0.9; save; transform [1.0, 0.0, 0.0, 1.0, 10.0, 0.0]"), log[3])
        XCTAssertTrue(log[3].contains("restore; fade 0.9; save; transform [1.0, 0.0, 0.0, 1.0, 20.0, 0.0]"), log[3])

        painter.configLayer(1, LayerConfig(motionBlur: false))
        painter.refresh([below, moving])
        try reader.load(try XCTUnwrap(frames.last))
        XCTAssertEqual(reader.resourceCounts["surfaces"], 0)
        XCTAssertEqual(try replay(reader).filter { $0.hasPrefix("fill") }.count, 2)
    }

    func testAnIncrementalElementSendsOnlyWhatIsNew() throws {
        let painter = makePainter()
        let reader = makeReader()
        let inc = IncrementalDisplayable()
        for step in 0..<3 {
            for i in 0..<5 { inc.addDisplayable(rect(Double(step * 5 + i), 0, 1, 1, fill: "#f00")) }
            inc.update()
            painter.refresh([inc])
            try reader.load(try XCTUnwrap(frames.last))
        }
        XCTAssertEqual(resources(frames[2]).filter { $0 == .definePath }.count, 5)
        let log = try replay(reader)
        XCTAssertEqual(log.count, 1)
        XCTAssertEqual(log[0].components(separatedBy: "fill").count - 1, 15)

        // Another size: the pixels are gone, and the surface as well.
        painter.resize(300, 100, 2)
        painter.refresh([rect(0, 0, 1, 1, fill: "#f00")])
        try reader.load(try XCTUnwrap(frames.last))
        XCTAssertEqual(reader.resourceCounts["surfaces"], 0)
        XCTAssertEqual(reader.width, 300)
    }

    // MARK: Paths

    /// A canvas, a `CGPath` and an `android.graphics.Path` have other ideas of arcs, so there are none in the format.
    func testArcs() throws {
        func bounds(_ draw: (DrawPathEncoder) -> Void) throws -> [Double] {
            let encoder = DrawPathEncoder()
            draw(encoder)
            var (x, y): ([Double], [Double]) = ([], [])
            var i = 0
            while i < encoder.words.count {
                let verb = try XCTUnwrap(DrawListVerb(rawValue: encoder.words[i]))
                let count = [DrawListVerb.move: 2, .line: 2, .quad: 4, .cubic: 6, .close: 0][verb]!
                if count > 0 {
                    x.append(Double(Float(bitPattern: encoder.words[i + count - 1])))
                    y.append(Double(Float(bitPattern: encoder.words[i + count])))
                }
                i += count + 1
            }
            return [x.min()!, y.min()!, x.max()!, y.max()!].map { ($0 * 1000).rounded() / 1000 }
        }
        let pi = Double.pi
        XCTAssertEqual(try bounds { $0.arc(0, 0, 10, 0, 2 * pi, false) }, [-10, -10, 10, 10])
        XCTAssertEqual(try bounds { $0.arc(0, 0, 10, 0, pi / 2, false) }, [0, 0, 10, 10])
        XCTAssertEqual(try bounds { $0.arc(0, 0, 10, 0, pi / 2, true) }, [-10, -10, 10, 10], "the long way")
        XCTAssertEqual(try bounds { $0.arc(0, 0, 10, 0, -pi / 2, true) }, [0, -10, 10, 0])
        XCTAssertEqual(try bounds { $0.arc(0, 0, 10, 0, 5 * pi, false) }, [-10, -10, 10, 10], "at most one turn")
        XCTAssertEqual(try bounds { $0.ellipse(0, 0, 20, 10, pi / 2, 0, 2 * pi, false) }, [-10, -20, 10, 20])
        XCTAssertEqual(try bounds { $0.moveTo(-30, 0); $0.arc(0, 0, 10, 0, pi, false) }, [-30, 0, 10, 10])
        XCTAssertEqual(try bounds { $0.lineTo(3, 4); $0.lineTo(.nan, 5) }, [3, 4, 3, 4])
    }

    /// A path of many symbols comes in parts to a canvas that wants that: each symbol once, and near ones together.
    func testAPathOfManyShapesInParts() throws {
        // Every shape is a square in a square, and they come from all over the place.
        let encoder = DrawPathEncoder()
        let shapes = 100
        for i in 0..<shapes {
            let x = Double(i * 37 % shapes / 10 * 10), y = Double(i * 37 % 10 * 10)
            encoder.rect(x, y, 4, 4)
            encoder.rect(x + 1, y + 1, 2, 2)
        }
        func frame(_ drawing: [UInt32]) -> ContiguousArray<UInt32> {
            let resources = [DrawListResource.definePath.rawValue, UInt32(encoder.words.count + 1), 1] + encoder.words
            return ContiguousArray([
                DrawListFormat.magic, DrawListFormat.version, Float(100).bitPattern, Float(100).bitPattern,
                Float(1).bitPattern, 0, UInt32(resources.count), UInt32(drawing.count)
            ] + resources + drawing)
        }
        func op(_ op: DrawListOp, _ arguments: UInt32...) -> [UInt32] {
            return [op.rawValue | UInt32(arguments.count) << 8] + arguments
        }
        let color = op(.paintColor, 0x8033_6699)
        func draw(_ drawing: [UInt32], inParts: Bool = true) throws -> LoggingCanvas {
            let reader = makeReader()
            try reader.load(frame(drawing))
            let canvas = LoggingCanvas(100, 100, 1)
            canvas.prefersPathChunks = inParts
            try reader.draw(into: canvas)
            return canvas
        }

        let canvas = try draw(color + op(.fillPath, 1, 2))
        XCTAssertEqual(canvas.log.count, 1)
        XCTAssertTrue(canvas.log[0].hasPrefix("chunks 13 "), canvas.log[0])
        var corners: [[Double]] = []
        for chunk in canvas.chunks {
            var moves: [[Double]] = []
            var i = 0
            while i < Int(chunk.len()) {
                let command = chunk.data[i]
                if command == PathProxy.CMD.M { moves.append([chunk.data[i + 1], chunk.data[i + 2]]) }
                i += command == PathProxy.CMD.Z ? 1 : 3
            }
            XCTAssertLessThanOrEqual(moves.count, 16)
            for i in stride(from: 0, to: moves.count, by: 2) {
                XCTAssertEqual(moves[i + 1], [moves[i][0] + 1, moves[i][1] + 1], "a shape stays whole")
                corners.append(moves[i])
            }
            let box = chunk.getBoundingRect()
            XCTAssertLessThan(box.width * box.height, 100 * 100 / 3)
        }
        corners.sort { $0[0] != $1[0] ? $0[0] < $1[0] : $0[1] < $1[1] }
        XCTAssertEqual(corners, (0..<shapes).map { [Double($0 / 10 * 10), Double($0 % 10 * 10)] })

        // As a whole: for a canvas that takes any path, and for a path that is one shape.
        XCTAssertFalse(try draw(color + op(.fillPath, 1, 2), inParts: false).log[0].hasPrefix("chunks"))
        XCTAssertFalse(try draw(color + op(.fillPath, 1)).log[0].hasPrefix("chunks"))
        XCTAssertFalse(try draw(color + op(.fillPath, 1, 200)).log[0].hasPrefix("chunks"))
        XCTAssertTrue(try draw(op(.opacity, Float(0.5).bitPattern) + color + op(.strokePath, 1, 2)).log.last!.hasSuffix("composited"))
    }

    func testBrokenFramesAreErrors() {
        let recorder = DrawListRecorder(width: 10, height: 10, dpr: 1)
        renderScene(rect(0, 0, 5, 5, fill: "#f00"), into: recorder)
        let frame = recorder.takeFrame(background: nil)
        XCTAssertThrowsError(try makeReader().load([]))
        XCTAssertThrowsError(try makeReader().load(ContiguousArray(frame.dropLast())))
        for i in 0..<frame.count {
            for value in [0, 1, 0x7FFF_FFFF, UInt32.max] {
                var broken = frame
                broken[i] = value
                let reader = makeReader()
                do {
                    try reader.load(broken)
                    _ = try replay(reader)
                }
                catch {}
            }
        }
    }
}
