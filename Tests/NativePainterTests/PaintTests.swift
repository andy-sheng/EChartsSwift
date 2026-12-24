import XCTest
import CoreGraphics
import ZRenderKit
@testable import ApplePainterSupport
@testable import NativePainter

/// What one element looks like: gradients, shadows, strokes, text.
final class PaintTests: XCTestCase {

    // MARK: Gradients and patterns

    func testGradientFillMatchesSolidFill() throws {
        for shadow in [false, true] {
            for opacity in [1.0, 0.4] {
                func shape(_ fill: ZRColor) -> Circle {
                    return circle(50.3, 50.7, 30) {
                        $0.fill = fill
                        $0.opacity = opacity
                        if shadow {
                            $0.shadowColor = "#00f"; $0.shadowBlur = 6; $0.shadowOffsetX = 12; $0.shadowOffsetY = 8
                        }
                    }
                }
                let solid = try render([shape(.string("#e02020"))], dpr: 2)
                let gradient = try render([shape(flatGradient("#e02020"))], dpr: 2)
                XCTAssertLessThanOrEqual(
                    gradient.maxDifference(from: solid), 4, "shadow \(shadow), opacity \(opacity)"
                )
            }
        }
    }

    func testGradientFillKeepsBlendMode() throws {
        func shape(_ fill: ZRColor) -> [Element] {
            return [rect(0, 0, 100, 100, fill: "#800000"), rect(20, 20, 40, 40) {
                $0.fill = fill
                $0.blend = "lighter"
            }]
        }
        let gradient = try render(shape(flatGradient("#008000")))
        XCTAssertEqual(gradient.at(40, 40).r, 128, accuracy: 2)
        XCTAssertEqual(gradient.at(40, 40).g, 128, accuracy: 2)
        XCTAssertLessThanOrEqual(gradient.maxDifference(from: try render(shape(.string("#008000")))), 2)
    }

    /// The cost of a gradient must follow the painted area, not the size of the surface. The bound is
    /// generous: painting through a layer of the size of this surface takes hundreds of times longer.
    func testGradientFillCostDoesNotDependOnSurfaceSize() throws {
        func time(_ size: Double) throws -> Double {
            let renderer = try XCTUnwrap(CGRenderer(size: CGSize(width: size, height: size), dpr: 1))
            let bars = (0..<50).map { i in rect(Double(i), 0, 4, 4) { $0.fill = flatGradient("#123456") } }
            drawDisplayList(bars, into: renderer)
            let start = cpuTime()
            for _ in 0..<4 { drawDisplayList(bars, into: renderer) }
            return cpuTime() - start
        }
        let small = try time(100), large = try time(5000)
        XCTAssertLessThan(large, small * 20 + 0.05)
    }

    func testPaintOnEmptyPathPaintsNothing() throws {
        let empty = Polyline()   // no points
        var style = PathStyleProps()
        style.fill = flatGradient("#f00")
        style.stroke = flatGradient("#0f0")
        empty.useStyle(style)
        XCTAssertEqual(try render([empty]).paintedCount, 0)
    }

    func testGradientStrokeIsTheOutline() throws {
        func shape(_ stroke: ZRColor, width: Double) -> Rect {
            return rect(20, 20, 60, 40) {
                $0.fill = .string("none")
                $0.stroke = stroke
                $0.lineWidth = width
                $0.lineDash = .dashed
                $0.strokeOpacity = 0.5
            }
        }
        let solid = try render([shape(.string("#208040"), width: 6)])
        let gradient = try render([shape(flatGradient("#208040"), width: 6)])
        XCTAssertGreaterThan(solid.paintedCount, 0)
        XCTAssertLessThanOrEqual(gradient.maxDifference(from: solid), 4)
        XCTAssertEqual(try render([shape(flatGradient("#208040"), width: 0)]).paintedCount, 0)
    }

    func testPatternHonorsFillOpacityAndShadow() throws {
        let tile = try XCTUnwrap(CGRenderer(size: CGSize(width: 4, height: 4), dpr: 1))
        tile.ctx.setFillColor(CGColor(red: 1, green: 0, blue: 0, alpha: 1))
        tile.ctx.fill(CGRect(x: 0, y: 0, width: 4, height: 4))
        let pattern = Pattern(.image(try XCTUnwrap(tile.ctx.makeImage())), .repeat)
        let pixels = try render([rect(20, 20, 40, 40) {
            $0.fill = .pattern(pattern)
            $0.fillOpacity = 0.5
            $0.shadowColor = "#00f"; $0.shadowOffsetX = 50
        }])
        XCTAssertEqual(pixels.at(40, 40).r, 128, accuracy: 2)
        XCTAssertEqual(pixels.at(40, 40).a, 128, accuracy: 2)
        XCTAssertGreaterThan(pixels.at(90, 40).b, 40)
    }

    /// 8 x 8, the upper half red and the lower half blue.
    private func halves() throws -> CGImage {
        let tile = try XCTUnwrap(CGRenderer(size: CGSize(width: 8, height: 8), dpr: 1))
        tile.ctx.setFillColor(CGColor(red: 1, green: 0, blue: 0, alpha: 1))
        tile.ctx.fill(CGRect(x: 0, y: 0, width: 8, height: 4))
        tile.ctx.setFillColor(CGColor(red: 0, green: 0, blue: 1, alpha: 1))
        tile.ctx.fill(CGRect(x: 0, y: 4, width: 8, height: 4))
        return try XCTUnwrap(tile.ctx.makeImage())
    }

    func testPatternTilesStartAtThePatternOrigin() throws {
        let pattern = Pattern(.image(try halves()), .repeat)
        pattern.y = 2
        let pixels = try render([rect(0, 0, 60, 60) { $0.fill = .pattern(pattern) }])
        for (y, isRed) in [(0, false), (1, false), (2, true), (5, true), (6, false), (9, false), (10, true)] {
            XCTAssertEqual(pixels.at(30, y).r, isRed ? 255 : 0, accuracy: 6, "\(y)")
            XCTAssertEqual(pixels.at(30, y).b, isRed ? 0 : 255, accuracy: 6, "\(y)")
        }

        let row = Pattern(.image(try halves()), .repeatX)
        row.y = 16
        let strip = try render([rect(0, 0, 60, 60) { $0.fill = .pattern(row) }])
        XCTAssertEqual(
            strip.extent(where: { $0.a > 0 }), CGRect(x: 0, y: 16, width: 60, height: 8), "one row of tiles"
        )
    }

    func testRotatedPatternHasNoSeams() throws {
        let tile = try XCTUnwrap(CGRenderer(size: CGSize(width: 8, height: 8), dpr: 1))
        tile.ctx.setFillColor(CGColor(red: 1, green: 0, blue: 0, alpha: 1))
        tile.ctx.fill(CGRect(x: 0, y: 0, width: 8, height: 8))
        let pattern = Pattern(.image(try XCTUnwrap(tile.ctx.makeImage())), .repeat)
        pattern.rotation = 0.5
        pattern.scaleX = 0.7
        pattern.scaleY = 0.7
        let pixels = try render([rect(10, 10, 80, 80) { $0.fill = .pattern(pattern) }])
        for y in stride(from: 12, to: 88, by: 1) {
            for x in 12..<88 { XCTAssertGreaterThanOrEqual(pixels.at(x, y).a, 250, "\(x), \(y)") }
        }
    }

    /// The tile of a decal is an image of device pixels that is scaled down by the pixel ratio.
    func testScaledPatternLeavesNoPixelOut() throws {
        let tile = try XCTUnwrap(CGRenderer(size: CGSize(width: 4, height: 4), dpr: 1))
        tile.ctx.setFillColor(CGColor(red: 1, green: 0, blue: 0, alpha: 1))
        tile.ctx.fill(CGRect(x: 0, y: 0, width: 4, height: 4))
        let pattern = Pattern(.image(try XCTUnwrap(tile.ctx.makeImage())), .repeat)
        pattern.scaleX = 0.5
        pattern.scaleY = 0.5
        let pixels = try render((0..<8).map { i in
            rect(Double(i) * 23, 5 + Double(i) * 22.438, 23, 22.438) { $0.fill = .pattern(pattern) }
        }, width: 184, height: 190, dpr: 2)
        for i in 0..<8 {
            let top = Int((5 + Double(i) * 22.438) * 2) + 1
            for y in top..<(top + 43) {
                for x in (i * 46)..<(i * 46 + 46) { XCTAssertEqual(pixels.at(x, y).a, 255, "\(x), \(y)") }
            }
        }
    }

    /// Red, green, blue and white quarters, or one color.
    private func picture(_ width: Double, _ height: Double, _ color: CGColor? = nil) throws -> CGImage {
        let renderer = try XCTUnwrap(CGRenderer(size: CGSize(width: width, height: height), dpr: 1))
        let quarters: [(Double, Double, CGColor)] = [
            (0, 0, CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1)),
            (1, 0, CGColor(srgbRed: 0, green: 1, blue: 0, alpha: 1)),
            (0, 1, CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1)),
            (1, 1, CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
        ]
        for (column, row, quarter) in quarters {
            renderer.ctx.setFillColor(color ?? quarter)
            renderer.ctx.fill(CGRect(
                x: column * width / 2, y: row * height / 2, width: width / 2, height: height / 2
            ))
        }
        return try XCTUnwrap(renderer.ctx.makeImage())
    }

    /// The tiles of a picture that is scaled down are neither rounded to whole pixels nor shifted.
    func testScaledDownPictureHasTheRightPeriod() throws {
        let image = try picture(1000, 750)
        for scale in [0.1, 0.0713] {
            let pattern = Pattern(.image(image), .repeat)
            pattern.scaleX = scale
            pattern.scaleY = scale
            pattern.x = 5
            let pixels = try render([rect(0, 0, 300, 300) { $0.fill = .pattern(pattern) }], width: 300, height: 300)
            var wrong: [String] = []
            for y in 0..<300 {
                for x in 0..<300 {
                    // The quarter of the picture at the middle of this pixel, if it is not near an edge.
                    let column = (Double(x) + 0.5 - 5 + 1000 * scale) / (500 * scale)
                    let row = (Double(y) + 0.5) / (375 * scale)
                    let color = pixels.at(x, y)
                    let isRight = Int(column) % 2 == 1, isLower = Int(row) % 2 == 1
                    let isInside = [column, row].allSatisfy { abs($0 - $0.rounded()) > 0.05 }
                    if color.a < 250 || isInside && ((color.r > 128) != (isRight == isLower)
                        || (color.g > 128) != isRight || (color.b > 128) != isLower) {
                        wrong.append("(\(x), \(y)): \(color)")
                    }
                }
            }
            XCTAssertEqual(wrong.count, 0, "scale \(scale), first \(wrong.prefix(3))")
        }
    }

    func testScaledDownPictureHasNoSeams() throws {
        let image = try picture(1000, 750, CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 0.5))
        // The last one makes the whole tile smaller than a pixel.
        for (scale, rotation) in [(0.1, 0.0), (0.0713, 0), (0.0713, 0.4), (0.0008, 0)] {
            let pattern = Pattern(.image(image), .repeat)
            pattern.scaleX = scale
            pattern.scaleY = scale
            pattern.rotation = rotation
            for dpr in [1.0, 2] {
                let pixels = try render(
                    [rect(0, 0, 300, 300) { $0.fill = .pattern(pattern) }], width: 300, height: 300, dpr: dpr
                )
                let alphas = (0..<pixels.height).flatMap { y in (0..<pixels.width).map { x in pixels.at(x, y).a } }
                XCTAssertGreaterThanOrEqual(alphas.min() ?? 0, 120, "a gap, scale \(scale), \(rotation), \(dpr)")
                XCTAssertLessThanOrEqual(alphas.max() ?? 255, 133, "an overlap, scale \(scale), \(rotation), \(dpr)")
            }
        }
    }

    func testScaledDownPictureInOneRow() throws {
        let row = Pattern(.image(try picture(1000, 750)), .repeatX)
        row.y = 30
        row.scaleX = 0.08
        row.scaleY = 0.08
        let pixels = try render([rect(0, 0, 300, 300) { $0.fill = .pattern(row) }], width: 300, height: 300)
        XCTAssertEqual(pixels.extent(where: { $0.a > 0 }), CGRect(x: 0, y: 30, width: 300, height: 60))
    }

    /// The cost must be that of the tiles in the painted area. Putting them together at the size of the
    /// picture first takes many times longer.
    func testCostOfAScaledDownPicture() throws {
        let image = try picture(1300, 1300)
        func time(_ mode: ImagePatternRepeat) throws -> Double {
            let pattern = Pattern(.image(image), mode)
            pattern.scaleX = 100 / 1300
            pattern.scaleY = 100 / 1300
            let renderer = try XCTUnwrap(CGRenderer(size: CGSize(width: 300, height: 300), dpr: 1))
            let el = rect(0, 0, 300, 300) { $0.fill = .pattern(pattern) }
            drawDisplayList([el], into: renderer)
            return (0..<5).map { _ in
                let start = cpuTime()
                drawDisplayList([el], into: renderer)
                return cpuTime() - start
            }.min()!
        }
        // 3 x 3 tiles, and those at the edges. On iOS each of them is scaled down from the whole picture.
        let oneTile = try time(.noRepeat), allTiles = try time(.repeat)
        XCTAssertLessThan(allTiles, oneTile * 50 + 0.005)
    }

    // MARK: Large mode

    /// Many rects that lie on top of each other, as the bars of a large series do.
    private final class ManyRects: Path {
        var isCompound = true
        override var largeRectsAreCompound: Bool { isCompound }
        override func largeSymbolBoostRects() -> [Double]? {
            return (0..<400).flatMap { [20 + Double($0) * 0.1, 20, 10, 60] }
        }
        override func getBoundingRect() -> BoundingRect? { return BoundingRect(20, 20, 50, 60) }
    }

    private func manyRects(_ style: (inout PathStyleProps) -> Void) -> ManyRects {
        let el = ManyRects()
        var props = PathStyleProps()
        style(&props)
        el.useStyle(props)
        return el
    }

    func testLargeRectsWithATranslucentColorDoNotAddUp() throws {
        for style in [
            { $0.fill = .string("rgba(255,0,0,0.3)") }, { $0.fill = .string("#f00"); $0.opacity = 0.3 },
            { $0.fill = flatGradient("rgba(255,0,0,0.3)") }, { $0.fill = flatGradient("#f00"); $0.opacity = 0.3 }
        ] as [(inout PathStyleProps) -> Void] {
            let pixels = try render([manyRects(style)])
            XCTAssertEqual(pixels.at(45, 50).a, 77, accuracy: 2)
            XCTAssertEqual(pixels.at(45, 50).r, 77, accuracy: 2)
            XCTAssertEqual(pixels.at(45, 90).a, 0)
        }
    }

    func testLargeRectsWithGradientAndPattern() throws {
        let gradient = LinearGradient(0, 0, 0, 1, [
            GradientColorStop(offset: 0, color: "#f00"), GradientColorStop(offset: 1, color: "#00f")
        ])
        for isCompound in [true, false] {
            let el = manyRects { $0.fill = .linearGradient(gradient) }
            el.isCompound = isCompound
            let pixels = try render([el])
            XCTAssertEqual(pixels.extent(where: { $0.a > 200 }), CGRect(x: 20, y: 20, width: 50, height: 60))
            XCTAssertGreaterThan(pixels.at(45, 22).r, 230)
            XCTAssertGreaterThan(pixels.at(45, 77).b, 230)
        }
        let pattern = Pattern(.image(try halves()), .repeatX)
        pattern.y = 40
        let pixels = try render([manyRects { $0.fill = .pattern(pattern) }])
        XCTAssertEqual(pixels.extent(where: { $0.a > 200 }), CGRect(x: 20, y: 40, width: 50, height: 8))
    }

    func testLargeRectsWithShadow() throws {
        let pixels = try render([manyRects {
            $0.fill = .string("#f00"); $0.shadowColor = "rgba(0,0,255,0.5)"; $0.shadowOffsetX = 60
        }])
        XCTAssertEqual(pixels.at(45, 50).r, 255, accuracy: 2)
        XCTAssertEqual(pixels.at(105, 50).a, 128, accuracy: 3)
        XCTAssertEqual(pixels.at(45, 50).b, 0, accuracy: 2, "no shadow on the other rects")
    }

    // MARK: Shadow

    func testShadowHasTheSameSizeInPointsAtEveryScale() throws {
        for dpr in [1.0, 2.0, 3.0] {
            let pixels = try render([rect(20, 20, 30, 30) {
                $0.fill = .string("#f00")
                $0.shadowColor = "#00f"; $0.shadowOffsetX = 20; $0.shadowOffsetY = 10
            }], dpr: dpr)
            let shadow = try XCTUnwrap(pixels.extent { $0.b > 200 && $0.r < 50 })
            XCTAssertEqual(Double(shadow.maxX) / dpr, 70, accuracy: 0.5, "dpr \(dpr)")
            XCTAssertEqual(Double(shadow.maxY) / dpr, 60, accuracy: 0.5, "dpr \(dpr)")

            // The blur too: how far from the edge the shadow has faded out.
            let blurred = try render([rect(20, 20, 60, 60) {
                $0.fill = .string("#f00")
                $0.shadowColor = "#00f"; $0.shadowBlur = 12
            }], dpr: dpr)
            let halo = try XCTUnwrap(blurred.extent { $0.b > 12 })
            XCTAssertEqual(Double(halo.minX) / dpr, 11, accuracy: 1.5, "dpr \(dpr)")
        }
    }

    func testShadowDoesNotFollowTheElementTransform() throws {
        let el = rect(10, 10, 10, 10) {
            $0.fill = .string("#f00")
            $0.shadowColor = "#00f"; $0.shadowOffsetX = 30
        }
        el.scaleX = 2; el.scaleY = 2
        let shadow = try XCTUnwrap(render([el], dpr: 2).extent { $0.b > 200 && $0.r < 50 })
        XCTAssertEqual(Double(shadow.maxX) / 2, 70, accuracy: 0.5)
    }

    func testShadowIsNotInheritedByTheNextElement() throws {
        let pixels = try render([
            rect(0, 0, 10, 10) { $0.fill = flatGradient("#f00"); $0.shadowColor = "#00f"; $0.shadowOffsetX = 20 },
            rect(0, 50, 10, 10) { $0.fill = flatGradient("#f00") }
        ])
        XCTAssertEqual(pixels.at(25, 5).b, 255)
        XCTAssertEqual(pixels.at(25, 55).a, 0)
    }

    // MARK: Stroke

    func testStrokeNoScaleKeepsWidthAndDash() throws {
        let line = Line()
        var shape = LineShape()
        shape.x1 = 0; shape.y1 = 5; shape.x2 = 30; shape.y2 = 5
        line.setShape(shape)
        var style = PathStyleProps()
        style.stroke = .string("#000")
        style.lineWidth = 2
        style.lineDash = .values([10, 10])
        style.strokeNoScale = true
        line.useStyle(style)
        line.scaleX = 4; line.scaleY = 4
        let pixels = try render([line])
        let painted = try XCTUnwrap(pixels.extent { $0.a > 200 })
        XCTAssertEqual(painted.height, 2)
        let segments = (0..<120).filter { x in pixels.at(x, 20).a > 200 && (x == 0 || pixels.at(x - 1, 20).a <= 200) }
        XCTAssertEqual(segments, [0, 20, 40, 60, 80, 100])
    }

    /// Text is stroked with the miter limit 2 (`DEFAULT_TSPAN_STYLE`), so an outline reaches at most one
    /// line width beyond the glyphs. With the canvas default of 10, letters like M and W grow spikes.
    func testTextOutlineHasNoSpikes() throws {
        func text(stroked: Bool) throws -> CGRect {
            let el = TSpan()
            var style = TSpanStyleProps()
            style.text = "MAWNVvwkM41"
            style.x = 20; style.y = 20
            style.font = "normal normal 20px sans-serif"
            style.textBaseline = "top"
            style.fill = .string("#000")
            if stroked { style.stroke = .string("#000"); style.lineWidth = 4 }
            el.useStyle(style)
            return try XCTUnwrap(render([el], width: 200, height: 60, dpr: 3).extent { $0.a > 40 })
        }
        let glyphs = try text(stroked: false), outlined = try text(stroked: true)
        XCTAssertGreaterThan(outlined.width, glyphs.width)
        XCTAssertTrue(
            glyphs.insetBy(dx: -4 * 3 - 1, dy: -4 * 3 - 1).contains(outlined), "\(outlined) vs \(glyphs)"
        )
    }

    // MARK: Visibility

    func testOpacityIsReadFromTheTypedStyle() throws {
        // `setStyle` and animations write the typed style of the element.
        let el = rect(20, 20, 40, 40) { $0.fill = .string("#f00"); $0.opacity = 0 }
        XCTAssertEqual(try render([el]).paintedCount, 0)
        el.pathStyle.opacity = 1
        XCTAssertEqual(try render([el]).paintedCount, 1600)
    }

    func testCollapsedElementDoesNotDisturbTheNext() throws {
        let collapsed = rect(0, 0, 50, 50, fill: "#f00")
        collapsed.scaleX = 0; collapsed.scaleY = 0
        XCTAssertEqual(try render([collapsed, rect(20, 20, 40, 40, fill: "#0f0")]).paintedCount, 1600)
    }

    func testImageCropFromSourceOrigin() throws {
        // Upstream crops by the drawn size when only sx and sy are given.
        let source = try XCTUnwrap(CGRenderer(size: CGSize(width: 40, height: 40), dpr: 1))
        source.ctx.setFillColor(CGColor(red: 1, green: 0, blue: 0, alpha: 1))
        source.ctx.fill(CGRect(x: 0, y: 0, width: 40, height: 40))
        source.ctx.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1))
        source.ctx.fill(CGRect(x: 10, y: 10, width: 30, height: 30))
        let image = ZRImage()
        var style = ImageStyleProps()
        style.image = .image(try XCTUnwrap(source.ctx.makeImage()))
        style.x = 0; style.y = 0; style.width = 40; style.height = 40
        style.sx = 10; style.sy = 10
        image.useStyle(style)
        let pixels = try render([image])
        XCTAssertEqual(pixels.at(10, 10).b, 255)
        XCTAssertLessThan(pixels.at(10, 10).r, 20)
    }

    func testRenderToImageOfImpossibleSizeIsNil() {
        XCTAssertNil(renderToImage(group: Group(), size: CGSize(width: 1e9, height: 1e9), dpr: 3))
        XCTAssertNil(renderToImage(group: Group(), size: CGSize(width: Double.nan, height: 10), dpr: 1))
        // The live painter gets the size of its view, which it cannot refuse.
        let painter = CALayerPainter(size: CGSize(width: Double.infinity, height: 10), dpr: 1)
        painter.refresh([rect(0, 0, 10, 10, fill: "#f00")])
        XCTAssertNil(painter.rootLayer.contents)
    }
}
