// What one element looks like: gradients, patterns, shadows, strokes, text. The elements come from the component graphic,
// so these tests cover the way from the draw list of the core to the pixels of Core Graphics.

#if os(macOS)
import CoreGraphics
@testable import ECharts
import XCTest

private typealias Style = [String: Any]

final class PainterTests: CoreTestCase {

    override func tearDown() {
        EChartsImages.removeAll()
        super.tearDown()
    }

    // MARK: Pictures of elements

    private func pixels(_ option: [String: Any], _ width: Double, _ height: Double, _ scale: Double) throws -> Pixels {
        let chart = try XCTUnwrap(EChartsChart(width: width, height: height, scale: scale))
        var image: CGImage?
        chart.onImage = { image = $0 }
        chart.setOption(["animation": false].merging(option) { $1 })
        runFrames(chart)
        return Pixels(try XCTUnwrap(image))
    }

    private func render(
        _ elements: [[String: Any]], width: Double = 120, height: Double = 120, scale: Double = 1
    ) throws -> Pixels {
        return try pixels(["graphic": ["elements": elements]], width, height, scale)
    }

    private func rect(_ x: Double, _ y: Double, _ width: Double, _ height: Double, _ style: Style) -> [String: Any] {
        return ["type": "rect", "shape": ["x": x, "y": y, "width": width, "height": height], "style": style]
    }

    /// A gradient that is the same as a solid fill.
    private func flatGradient(_ color: String) -> Style {
        return gradient(color, color)
    }

    private func gradient(_ top: String, _ bottom: String) -> Style {
        return ["type": "linear", "x": 0, "y": 0, "x2": 0, "y2": 1,
                "colorStops": [["offset": 0, "color": top], ["offset": 1, "color": bottom]]]
    }

    /// A pattern of `image`
    private func pattern(_ image: CGImage, _ mode: String = "repeat", _ more: Style = [:]) -> Style {
        EChartsImages.put(image, for: "tile")
        return ["image": "tile", "repeat": mode].merging(more) { $1 }
    }

    /// Rects of one color each
    private func picture(_ width: Int, _ height: Int, _ rects: [(CGRect, CGColor)]) throws -> CGImage {
        let context = try XCTUnwrap(CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        for (rect, color) in rects {
            context.setFillColor(color)
            context.fill(CGRect(x: rect.minX, y: CGFloat(height) - rect.maxY, width: rect.width, height: rect.height))
        }
        return try XCTUnwrap(context.makeImage())
    }

    private let red = CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1)
    private let green = CGColor(srgbRed: 0, green: 1, blue: 0, alpha: 1)
    private let blue = CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1)
    private let white = CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1)

    private func tile(_ size: Int, _ color: CGColor) throws -> CGImage {
        return try picture(size, size, [(CGRect(x: 0, y: 0, width: size, height: size), color)])
    }

    /// 8 x 8, the upper half red and the lower half blue
    private func halves() throws -> CGImage {
        return try picture(8, 8, [
            (CGRect(x: 0, y: 0, width: 8, height: 4), red), (CGRect(x: 0, y: 4, width: 8, height: 4), blue)
        ])
    }

    /// Red, green, blue and white quarters
    private func quarters(_ width: Int, _ height: Int) throws -> CGImage {
        let (w, h) = (width / 2, height / 2)
        return try picture(width, height, [
            (CGRect(x: 0, y: 0, width: w, height: h), red), (CGRect(x: w, y: 0, width: w, height: h), green),
            (CGRect(x: 0, y: h, width: w, height: h), blue), (CGRect(x: w, y: h, width: w, height: h), white)
        ])
    }

    /// The seconds that this thread works on a frame of a chart with `elements`, the fastest of some.
    private func time(_ elements: [[String: Any]], _ size: Double) throws -> Double {
        let chart = try make(["graphic": ["elements": elements]], width: size, height: size)
        return (0..<5).map { i in
            // Another background, so all is drawn again.
            chart.setOption(["backgroundColor": "rgba(0,0,0,0.0\(i + 1))"])
            let start = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
            runFrames(chart)
            return Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - start) / 1e9
        }.min()!
    }

    // MARK: Gradients

    func testGradientFillMatchesSolidFill() throws {
        for shadow in [false, true] {
            for opacity in [1.0, 0.4] {
                func shape(_ fill: Any) -> [String: Any] {
                    var style: Style = ["fill": fill, "opacity": opacity]
                    if shadow {
                        style.merge(["shadowColor": "#00f", "shadowBlur": 6, "shadowOffsetX": 12, "shadowOffsetY": 8]) { $1 }
                    }
                    return ["type": "circle", "shape": ["cx": 50.3, "cy": 50.7, "r": 30], "style": style]
                }
                let solid = try render([shape("#e02020")], scale: 2)
                let gradient = try render([shape(flatGradient("#e02020"))], scale: 2)
                XCTAssertGreaterThan(solid.paintedCount, 0)
                XCTAssertLessThanOrEqual(gradient.maxDifference(from: solid), 4, "shadow \(shadow), opacity \(opacity)")
            }
        }
    }

    func testGradientFillKeepsBlendMode() throws {
        func shape(_ fill: Any) -> [[String: Any]] {
            return [rect(0, 0, 100, 100, ["fill": "#800000"]), rect(20, 20, 40, 40, ["fill": fill, "blend": "lighter"])]
        }
        let gradient = try render(shape(flatGradient("#008000")))
        XCTAssertEqual(gradient.at(40, 40).r, 128, accuracy: 2)
        XCTAssertEqual(gradient.at(40, 40).g, 128, accuracy: 2)
        XCTAssertLessThanOrEqual(gradient.maxDifference(from: try render(shape("#008000"))), 2)
    }

    /// The cost of a gradient must follow the painted area, not the size of the surface. The bound is generous: painting
    /// each through a layer of the size of this surface takes many times longer.
    func testGradientFillCostDoesNotDependOnSurfaceSize() throws {
        func bars(_ fill: Any) -> [[String: Any]] { return (0..<50).map { rect(Double($0), 0, 4, 4, ["fill": fill]) } }
        let solid = try time(bars("#123456"), 3000), gradient = try time(bars(flatGradient("#123456")), 3000)
        XCTAssertLessThan(gradient, solid * 5 + 0.02)
    }

    func testPaintOnEmptyPathPaintsNothing() throws {
        let empty: [String: Any] = [
            "type": "polyline", "shape": ["points": [] as [Any]],
            "style": ["fill": flatGradient("#f00"), "stroke": flatGradient("#0f0")]
        ]
        XCTAssertEqual(try render([empty]).paintedCount, 0)
    }

    func testGradientStrokeIsTheOutline() throws {
        func shape(_ stroke: Any, width: Double) -> [String: Any] {
            return rect(20, 20, 60, 40, [
                "fill": "none", "stroke": stroke, "lineWidth": width, "lineDash": "dashed", "strokeOpacity": 0.5
            ])
        }
        let solid = try render([shape("#208040", width: 6)])
        let gradient = try render([shape(flatGradient("#208040"), width: 6)])
        XCTAssertGreaterThan(solid.paintedCount, 0)
        XCTAssertLessThanOrEqual(gradient.maxDifference(from: solid), 4)
        XCTAssertEqual(try render([shape(flatGradient("#208040"), width: 0)]).paintedCount, 0)
    }

    // MARK: Patterns

    func testPatternHonorsFillOpacityAndShadow() throws {
        let fill = pattern(try tile(4, red))
        let pixels = try render([rect(20, 20, 40, 40, [
            "fill": fill, "fillOpacity": 0.5, "shadowColor": "#00f", "shadowOffsetX": 50
        ])])
        XCTAssertEqual(pixels.at(40, 40).r, 128, accuracy: 2)
        XCTAssertEqual(pixels.at(40, 40).a, 128, accuracy: 2)
        XCTAssertGreaterThan(pixels.at(90, 40).b, 40)
    }

    func testPatternTilesStartAtThePatternOrigin() throws {
        let pixels = try render([rect(0, 0, 60, 60, ["fill": pattern(try halves(), "repeat", ["y": 2])])])
        for (y, isRed) in [(0, false), (1, false), (2, true), (5, true), (6, false), (9, false), (10, true)] {
            XCTAssertEqual(pixels.at(30, y).r, isRed ? 255 : 0, accuracy: 6, "\(y)")
            XCTAssertEqual(pixels.at(30, y).b, isRed ? 0 : 255, accuracy: 6, "\(y)")
        }
        let strip = try render([rect(0, 0, 60, 60, ["fill": pattern(try halves(), "repeat-x", ["y": 16])])])
        XCTAssertEqual(strip.extent { $0.a > 0 }, CGRect(x: 0, y: 16, width: 60, height: 8), "one row of tiles")
    }

    func testRotatedPatternHasNoSeams() throws {
        let fill = pattern(try tile(8, red), "repeat", ["rotation": 0.5, "scaleX": 0.7, "scaleY": 0.7])
        let pixels = try render([rect(10, 10, 80, 80, ["fill": fill])])
        for y in 12..<88 {
            for x in 12..<88 { XCTAssertGreaterThanOrEqual(pixels.at(x, y).a, 250, "\(x), \(y)") }
        }
    }

    /// The tile of a decal is an image of device pixels that is scaled down by the pixel ratio.
    func testScaledPatternLeavesNoPixelOut() throws {
        let fill = pattern(try tile(4, red), "repeat", ["scaleX": 0.5, "scaleY": 0.5])
        let pixels = try render((0..<8).map { i in
            rect(Double(i) * 23, 5 + Double(i) * 22.438, 23, 22.438, ["fill": fill])
        }, width: 184, height: 190, scale: 2)
        for i in 0..<8 {
            let top = Int((5 + Double(i) * 22.438) * 2) + 1
            for y in top..<(top + 43) {
                for x in (i * 46)..<(i * 46 + 46) { XCTAssertEqual(pixels.at(x, y).a, 255, "\(x), \(y)") }
            }
        }
    }

    /// The tiles of a picture that is scaled down are neither rounded to whole pixels nor shifted.
    func testScaledDownPictureHasTheRightPeriod() throws {
        let image = try quarters(1000, 750)
        for scale in [0.1, 0.0713] {
            let fill = pattern(image, "repeat", ["scaleX": scale, "scaleY": scale, "x": 5])
            let pixels = try render([rect(0, 0, 300, 300, ["fill": fill])], width: 300, height: 300)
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
        let image = try picture(1000, 750, [
            (CGRect(x: 0, y: 0, width: 1000, height: 750), CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 0.5))
        ])
        // The last one makes the whole tile smaller than a pixel.
        for (scale, rotation) in [(0.1, 0.0), (0.0713, 0), (0.0713, 0.4), (0.0008, 0)] {
            let fill = pattern(image, "repeat", ["scaleX": scale, "scaleY": scale, "rotation": rotation])
            for dpr in [1.0, 2] {
                let pixels = try render([rect(0, 0, 300, 300, ["fill": fill])], width: 300, height: 300, scale: dpr)
                let alphas = (0..<pixels.height).flatMap { y in (0..<pixels.width).map { x in pixels.at(x, y).a } }
                XCTAssertGreaterThanOrEqual(alphas.min() ?? 0, 120, "a gap, scale \(scale), \(rotation), \(dpr)")
                XCTAssertLessThanOrEqual(alphas.max() ?? 255, 133, "an overlap, scale \(scale), \(rotation), \(dpr)")
            }
        }
    }

    func testScaledDownPictureInOneRow() throws {
        let fill = pattern(try quarters(1000, 750), "repeat-x", ["y": 30, "scaleX": 0.08, "scaleY": 0.08])
        let pixels = try render([rect(0, 0, 300, 300, ["fill": fill])], width: 300, height: 300)
        XCTAssertEqual(pixels.extent { $0.a > 0 }, CGRect(x: 0, y: 30, width: 300, height: 60))
    }

    /// Nothing is painted, or a flat color, and the app goes on.
    func testAPatternWithWrongNumbers() throws {
        for (name, value) in [
            ("scaleX", "abc"), ("scaleX", 1e300), ("scaleX", 1e-300), ("scaleX", 1e-12), ("x", 1e300), ("x", -1e300),
            ("y", Double.infinity), ("rotation", Double.infinity), ("rotation", "abc")
        ] as [(String, Any)] {
            for (width, height) in [(8, 8), (1000, 750)] {
                for mode in ["repeat", "repeat-x", "no-repeat"] {
                    let numbers: Style = ["scaleY": name == "scaleX" ? 1e6 : 0.1, name: value]
                    let fill = pattern(try quarters(width, height), mode, numbers)
                    _ = try render([rect(0, 0, 60, 60, ["fill": fill])])
                }
            }
        }
    }

    /// The cost must be that of the tiles in the painted area. Putting them together at the size of the picture first takes
    /// many times longer.
    func testCostOfAScaledDownPicture() throws {
        let image = try quarters(1300, 1300)
        func cost(_ mode: String) throws -> Double {
            let fill = pattern(image, mode, ["scaleX": 100.0 / 1300, "scaleY": 100.0 / 1300])
            return try time([rect(0, 0, 300, 300, ["fill": fill])], 300)
        }
        // 3 x 3 tiles, and those at the edges. On iOS each of them is scaled down from the whole picture.
        let oneTile = try cost("no-repeat"), allTiles = try cost("repeat")
        XCTAssertLessThan(allTiles, oneTile * 50 + 0.005)
    }

    // MARK: Large mode

    /// 400 bars of a large series that lie on top of each other, from (20, 20) to (70, 80).
    private func largeBars(_ style: Style) throws -> Pixels {
        let hidden: [String: Any] = ["show": false]
        return try pixels([
            "grid": ["left": 24.95, "top": 20, "width": 40, "height": 60],
            "xAxis": ["type": "category", "data": (0..<400).map { "\($0)" }].merging(hidden) { $1 },
            "yAxis": ["min": 0, "max": 1].merging(hidden) { $1 },
            "series": [[
                "type": "bar", "large": true, "largeThreshold": 1, "barMinWidth": 10, "clip": false,
                "itemStyle": style, "data": Array(repeating: 1, count: 400)
            ]]
        ], 140, 120, 1)
    }

    func testLargeBarsWithATranslucentColorDoNotAddUp() throws {
        for style in [
            ["color": "rgba(255,0,0,0.3)"], ["color": "#f00", "opacity": 0.3],
            ["color": flatGradient("rgba(255,0,0,0.3)")], ["color": flatGradient("#f00"), "opacity": 0.3]
        ] as [Style] {
            let pixels = try largeBars(style)
            XCTAssertEqual(pixels.at(45, 50).a, 77, accuracy: 2, "\(style)")
            XCTAssertEqual(pixels.at(45, 50).r, 77, accuracy: 2, "\(style)")
            XCTAssertEqual(pixels.at(45, 90).a, 0, "\(style)")
        }
    }

    func testLargeBarsWithGradientAndPattern() throws {
        let shaded = try largeBars(["color": gradient("#f00", "#00f")])
        XCTAssertEqual(shaded.extent { $0.a > 200 }, CGRect(x: 20, y: 20, width: 50, height: 60))
        XCTAssertGreaterThan(shaded.at(45, 22).r, 230)
        XCTAssertGreaterThan(shaded.at(45, 77).b, 230)
        let tiled = try largeBars(["color": pattern(try halves(), "repeat-x", ["y": 40])])
        XCTAssertEqual(tiled.extent { $0.a > 200 }, CGRect(x: 20, y: 40, width: 50, height: 8))
    }

    func testLargeBarsWithShadow() throws {
        let pixels = try largeBars(["color": "#f00", "shadowColor": "rgba(0,0,255,0.5)", "shadowOffsetX": 60])
        XCTAssertEqual(pixels.at(45, 50).r, 255, accuracy: 2)
        XCTAssertEqual(pixels.at(105, 50).a, 128, accuracy: 3)
        XCTAssertEqual(pixels.at(45, 50).b, 0, accuracy: 2, "no shadow on the other bars")
    }

    // MARK: Shadow

    func testShadowHasTheSameSizeInPointsAtEveryScale() throws {
        for scale in [1.0, 2.0, 3.0] {
            let pixels = try render([rect(20, 20, 30, 30, [
                "fill": "#f00", "shadowColor": "#00f", "shadowOffsetX": 20, "shadowOffsetY": 10
            ])], scale: scale)
            let shadow = try XCTUnwrap(pixels.extent { $0.b > 200 && $0.r < 50 })
            XCTAssertEqual(Double(shadow.maxX) / scale, 70, accuracy: 0.5, "scale \(scale)")
            XCTAssertEqual(Double(shadow.maxY) / scale, 60, accuracy: 0.5, "scale \(scale)")

            // The blur too: how far from the edge the shadow has faded out.
            let blurred = try render([rect(20, 20, 60, 60, [
                "fill": "#f00", "shadowColor": "#00f", "shadowBlur": 12
            ])], scale: scale)
            let halo = try XCTUnwrap(blurred.extent { $0.b > 12 })
            XCTAssertEqual(Double(halo.minX) / scale, 11, accuracy: 1.5, "scale \(scale)")
        }
    }

    func testShadowDoesNotFollowTheElementTransform() throws {
        var el = rect(10, 10, 10, 10, ["fill": "#f00", "shadowColor": "#00f", "shadowOffsetX": 30])
        el["scaleX"] = 2
        el["scaleY"] = 2
        let shadow = try XCTUnwrap(render([el], scale: 2).extent { $0.b > 200 && $0.r < 50 })
        XCTAssertEqual(Double(shadow.maxX) / 2, 70, accuracy: 0.5)
    }

    func testShadowIsNotInheritedByTheNextElement() throws {
        let pixels = try render([
            rect(0, 0, 10, 10, ["fill": flatGradient("#f00"), "shadowColor": "#00f", "shadowOffsetX": 20]),
            rect(0, 50, 10, 10, ["fill": flatGradient("#f00")])
        ])
        XCTAssertEqual(pixels.at(25, 5).b, 255)
        XCTAssertEqual(pixels.at(25, 55).a, 0)
    }

    // MARK: Stroke

    func testStrokeNoScaleKeepsWidthAndDash() throws {
        let pixels = try render([[
            "type": "line", "shape": ["x1": 0, "y1": 5, "x2": 30, "y2": 5], "scaleX": 4, "scaleY": 4,
            "style": ["stroke": "#000", "lineWidth": 2, "lineDash": [10, 10], "strokeNoScale": true] as Style
        ]])
        let painted = try XCTUnwrap(pixels.extent { $0.a > 200 })
        XCTAssertEqual(painted.height, 2)
        let segments = (0..<120).filter { x in pixels.at(x, 20).a > 200 && (x == 0 || pixels.at(x - 1, 20).a <= 200) }
        XCTAssertEqual(segments, [0, 20, 40, 60, 80, 100])
    }

    /// The painter strokes a smooth line with many curves in strips. That is as close to an exact rendering as the stroke of
    /// a few curves is.
    func testDenseCurve() throws {
        func check(
            _ name: String, scale: Double = 1, alongY: Bool = false, limit: Double = 1.4, _ style: Style = [:]
        ) throws {
            func wave(_ count: Int) -> [String: Any] {
                let points = (0...count).map { i -> [Double] in
                    let x = Double(i) * 100 / Double(count), y = 60 + 40 * sin(x * 9 * 2 * Double.pi / 100)
                    return alongY ? [y, 10 + x] : [10 + x, y]
                }
                // With a third, the curves have the slope of the wave at the points.
                return [
                    "type": "polyline", "shape": ["points": points, "smooth": 1 / 3.0] as [String: Any],
                    "x": 0.3, "y": 0.7, "scaleX": 0.95,
                    "style": ["fill": "none", "stroke": "#25a", "lineWidth": 2, "lineJoin": "bevel"].merging(style) { $1 }
                ]
            }
            // 8 x 8 samples for each pixel
            let large = try render([wave(400)], scale: scale * 8)
            let width = large.width / 8
            var truth = [Double](repeating: 0, count: width * large.height / 8)
            for (i, alpha) in large.alphas.enumerated() {
                truth[i / large.width / 8 * width + i % large.width / 8] += alpha / 64
            }
            func differences(_ count: Int) throws -> (max: Double, sum: Double) {
                let differences = zip(try render([wave(count)], scale: scale).alphas, truth).map { abs($0 - $1) }
                return (differences.max()!, differences.reduce(0, +))
            }
            let dense = try differences(3000), few = try differences(400)
            XCTAssertGreaterThan(truth.max()!, 100, name)
            XCTAssertLessThanOrEqual(dense.max, few.max + 12, name)
            XCTAssertLessThanOrEqual(dense.sum, few.sum * limit, name)
        }
        try check("plain")
        try check("along y", scale: 2, alongY: true)
        try check("wide", ["lineWidth": 5, "lineCap": "square"])
        try check("opacity", ["opacity": 0.5])
        try check("translucent color", ["stroke": "rgba(20,50,90,0.5)", "lineWidth": 4])
        try check("shadow", ["shadowColor": "#0a0", "shadowOffsetX": 5, "shadowBlur": 3])
        // A gradient is clipped to the outline, without strips. This is what Core Graphics makes of so many curves.
        try check("gradient", limit: 1.5, ["stroke": flatGradient("#25a")])
    }

    /// Text is stroked with the miter limit 2 (`DEFAULT_TSPAN_STYLE`), so an outline reaches at most one line width beyond
    /// the glyphs. With the canvas default of 10, letters like M and W grow spikes.
    func testTextOutlineHasNoSpikes() throws {
        func text(_ more: Style) throws -> CGRect {
            let style: Style = ["text": "MAWNVvwkM41", "x": 20, "y": 20, "font": "20px sans-serif", "fill": "#000"]
            let el: [String: Any] = ["type": "text", "style": style.merging(more) { $1 }]
            return try XCTUnwrap(render([el], width: 200, height: 60, scale: 3).extent { $0.a > 40 })
        }
        let glyphs = try text([:]), outlined = try text(["stroke": "#000", "lineWidth": 4])
        XCTAssertGreaterThan(outlined.width, glyphs.width)
        XCTAssertTrue(glyphs.insetBy(dx: -4 * 3 - 1, dy: -4 * 3 - 1).contains(outlined), "\(outlined) vs \(glyphs)")
    }

    // MARK: Visibility

    func testAnElementThatIsNotVisibleIsNotPainted() throws {
        XCTAssertEqual(try render([rect(20, 20, 40, 40, ["fill": "#f00", "opacity": 0])]).paintedCount, 0)
        XCTAssertEqual(try render([rect(20, 20, 40, 40, ["fill": "#f00"])]).paintedCount, 1600)
    }

    func testCollapsedElementDoesNotDisturbTheNext() throws {
        var collapsed = rect(0, 0, 50, 50, ["fill": "#f00"])
        collapsed["scaleX"] = 0
        collapsed["scaleY"] = 0
        XCTAssertEqual(try render([collapsed, rect(20, 20, 40, 40, ["fill": "#0f0"])]).paintedCount, 1600)
    }

    func testImageCropFromSourceOrigin() throws {
        // Upstream crops by the drawn size when only sx and sy are given.
        EChartsImages.put(try picture(40, 40, [
            (CGRect(x: 0, y: 0, width: 40, height: 40), red), (CGRect(x: 10, y: 10, width: 30, height: 30), blue)
        ]), for: "source")
        let pixels = try render([[
            "type": "image",
            "style": ["image": "source", "x": 0, "y": 0, "width": 40, "height": 40, "sx": 10, "sy": 10] as Style
        ]])
        XCTAssertEqual(pixels.at(10, 10).b, 255)
        XCTAssertLessThan(pixels.at(10, 10).r, 20)
    }

    // MARK: Draw lists

    /// A damaged frame is an error or a wrong picture. It never ends the app.
    func testABrokenFrameIsAnError() throws {
        let fill = pattern(try halves())
        let chart = try make(["graphic": ["elements": [
            rect(0, 0, 20, 10, ["fill": gradient("#f00", "#00f"), "shadowBlur": 2, "shadowColor": "#000"]),
            rect(0, 12, 20, 10, ["fill": fill, "stroke": "#0f0", "lineDash": [3, 2]]),
            ["type": "circle", "shape": ["cx": 30, "cy": 10, "r": 8], "style": ["fill": "#0f0", "opacity": 0.5]],
            ["type": "text", "style": ["text": "abc", "x": 25, "y": 20, "fill": "#000"]],
            ["type": "image", "style": ["image": "tile", "x": 40, "y": 0, "width": 8, "height": 8]]
        ]]], width: 50, height: 40)
        let frame = ContiguousArray(try XCTUnwrap(chart.drawList(.init(), connected: false)))
        XCTAssertNotNil(try show(frame))
        XCTAssertThrowsError(try show([]))
        XCTAssertThrowsError(try show(ContiguousArray(frame.dropLast())))
        var errors = 0
        for i in frame.indices {
            for value in [0, 1, 0x7FFF_FFFF, UInt32.max] {
                var broken = frame
                broken[i] = value
                do { _ = try show(broken) } catch { errors += 1 }
            }
        }
        XCTAssertGreaterThan(errors, 0)
    }

    private func show(_ frame: ContiguousArray<UInt32>) throws -> CGImage? {
        let reader = makeReader()
        try reader.load(frame)
        return try reader.picture()
    }
}

/// The pixels of an image, premultiplied RGBA, row 0 at the top
private struct Pixels {
    let width: Int
    let height: Int
    private let bytes: [UInt8]

    init(_ image: CGImage) {
        let (width, height) = (image.width, image.height)
        var bytes = [UInt8](repeating: 0, count: width * height * 4)
        bytes.withUnsafeMutableBytes {
            CGContext(
                data: $0.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            )!.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        }
        (self.width, self.height, self.bytes) = (width, height, bytes)
    }

    typealias RGBA = (r: Int, g: Int, b: Int, a: Int)

    func at(_ x: Int, _ y: Int) -> RGBA {
        let i = (y * width + x) * 4
        return (Int(bytes[i]), Int(bytes[i + 1]), Int(bytes[i + 2]), Int(bytes[i + 3]))
    }

    /// The smallest rect around all pixels for which `matches` is true
    func extent(where matches: (RGBA) -> Bool) -> CGRect? {
        var (minX, minY, maxX, maxY) = (Int.max, Int.max, -1, -1)
        for y in 0..<height {
            for x in 0..<width where matches(at(x, y)) {
                (minX, maxX, minY, maxY) = (min(minX, x), max(maxX, x), min(minY, y), max(maxY, y))
            }
        }
        return maxX < 0 ? nil : CGRect(x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1)
    }

    func maxDifference(from other: Pixels) -> Int {
        XCTAssertEqual([width, height], [other.width, other.height])
        return zip(bytes, other.bytes).map { abs(Int($0) - Int($1)) }.max() ?? 0
    }

    var alphas: [Double] { return stride(from: 3, to: bytes.count, by: 4).map { Double(bytes[$0]) } }

    var paintedCount: Int {
        return stride(from: 3, to: bytes.count, by: 4).reduce(0) { $0 + (bytes[$1] > 0 ? 1 : 0) }
    }
}
#endif
