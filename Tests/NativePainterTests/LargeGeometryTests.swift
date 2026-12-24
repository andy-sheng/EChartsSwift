import XCTest
import CoreGraphics
import ZRenderKit
import EChartsKit
@testable import ApplePainterSupport
@testable import NativePainter

/// The shortcuts for geometry of large data sets must draw the same picture as the plain geometry.
final class LargeGeometryTests: XCTestCase {

    // MARK: The outline of large bars

    /// The path that upstream fills: one rect per bar.
    private final class PlainBars: Path {
        var rects: [Double] = []
        override func buildPath(_ ctx: PathProxy, _ shape: PathShape, _ inBatch: Bool) {
            for i in stride(from: 0, to: rects.count, by: 4) where rects[i..<(i + 4)].allSatisfy({ $0.isFinite }) {
                _ = ctx.rect(rects[i], rects[i + 1], rects[i + 2], rects[i + 3])
            }
        }
    }

    private func bars(
        _ points: [Double], width: Double, horizontal: Bool = false,
        _ style: (inout PathStyleProps) -> Void = { $0.fill = .string("#c23") }
    ) -> LargeBarPath {
        let el = LargeBarPath()
        var shape = LargeBarPathShape()
        shape.points = points
        el.setShape(shape)
        el.baseDimIdx = horizontal ? 1 : 0
        el.barWidth = width
        var props = PathStyleProps()
        style(&props)
        el.useStyle(props)
        return el
    }

    private func points(_ sizes: [Double], from: Double = 8, step: Double, horizontal: Bool = false) -> [Double] {
        return sizes.enumerated().flatMap { i, size -> [Double] in
            let start = from + Double(i) * step
            return horizontal ? [60.3, start, size] : [start, 60.3, size]
        }
    }

    private func check(
        _ points: [Double], width: Double, horizontal: Bool = false, hasOutline: Bool = true,
        _ message: String = "", style: (inout PathStyleProps) -> Void = { $0.fill = .string("#c23") },
        line: UInt = #line
    ) throws {
        let el = bars(points, width: width, horizontal: horizontal, style)
        XCTAssertEqual(el.largeCompoundOutline() != nil, hasOutline, "\(message) outline", line: line)
        let plain = PlainBars()
        plain.rects = el.largeSymbolBoostRects() ?? []
        var props = PathStyleProps()
        style(&props)
        plain.useStyle(props)
        let actual = try render([el], dpr: 2), expected = try render([plain], dpr: 2)
        XCTAssertGreaterThan(expected.paintedCount, 0, message, line: line)
        // Batches of rects, the fallback, blend at the edges between them.
        XCTAssertLessThanOrEqual(actual.maxDifference(from: expected), hasOutline ? 4 : 90, message, line: line)
    }

    /// Sizes between -45 and 45 that repeat, as measured values do.
    private func wave(_ count: Int, _ scale: (Double) -> Double = { $0 }) -> [Double] {
        return (0..<count).map { scale(45 * sin(Double($0) * 0.7) * cos(Double($0) * 0.013)) }
    }

    func testLargeBarOutlineIsTheUnionOfTheBars() throws {
        for (name, scale) in [
            ("up", { -abs($0) }), ("down", { abs($0) }), ("both", { $0 }),
            ("steps", { ($0 / 15).rounded() * 15 }), ("none", { $0 > 0 ? 0 : $0 })
        ] as [(String, (Double) -> Double)] {
            for horizontal in [false, true] {
                let sizes = wave(400, scale)
                let ascending = points(sizes, step: 0.25, horizontal: horizontal)
                try check(ascending, width: 0.7, horizontal: horizontal, "\(name) \(horizontal)")
                // One bar next to the other.
                try check(ascending, width: 0.25, horizontal: horizontal, "\(name) \(horizontal), touching")
                // An axis with `inverse: true`.
                let descending = points(sizes, from: 110, step: -0.25, horizontal: horizontal)
                try check(descending, width: 0.7, horizontal: horizontal, "\(name) \(horizontal), inverse")
            }
        }
    }

    func testLargeBarOutlineWithGapsAndMissingData() throws {
        var sizes = wave(400)
        for i in 100..<140 { sizes[i] = .nan }
        var data = points(sizes, step: 0.25)
        data[200 * 3] = .nan
        data[201 * 3 + 1] = .infinity
        try check(data, width: 0.7)
        try check(points([-30], step: 1), width: 5)
        // The same category twice.
        try check([10, 60, -20, 10, 60, -40, 10, 60, 15, 12, 60, -10], width: 4)
        // The background: all bars have the same size.
        try check(points([Double](repeating: -45, count: 300), step: 0.3), width: 0.5)
    }

    func testLargeBarsWithoutAnOutline() throws {
        // The bars do not touch each other.
        try check(points(wave(30), step: 3), width: 1, hasOutline: false)
        // Stacked: they do not start at the same value.
        var stacked = points(wave(200) { -abs($0) }, step: 0.5)
        for i in stride(from: 0, to: stacked.count, by: 6) { stacked[i + 1] -= 7 }
        try check(stacked, width: 0.8, hasOutline: false)
        // Not in the order of the axis.
        try check([10, 60, -20, 30, 60, -40, 20, 60, -10, 32, 60, -10], width: 4, hasOutline: false)

        XCTAssertNil(bars([], width: 3).largeCompoundOutline())
        XCTAssertNil(bars([.nan, .nan, .nan], width: 3).largeCompoundOutline())
        XCTAssertNil(bars(points(wave(30), step: 0.1), width: 0).largeCompoundOutline())
        XCTAssertNil(bars(points(wave(30), step: 0.1), width: .nan).largeCompoundOutline())
    }

    func testLargeBarOutlineWithOtherPaints() throws {
        let gradient = LinearGradient(0, 0, 0, 1, [
            GradientColorStop(offset: 0, color: "#f00"), GradientColorStop(offset: 1, color: "#00f")
        ])
        let data = points(wave(400), step: 0.25)
        for (name, style) in [
            ("alpha", { $0.fill = .string("rgba(200,30,60,0.4)") }),
            ("opacity", { $0.fill = .string("#c23"); $0.opacity = 0.4 }),
            ("shadow", { $0.fill = .string("#c23"); $0.shadowColor = "#00f"; $0.shadowBlur = 4; $0.shadowOffsetX = 6 }),
            ("gradient", { $0.fill = .linearGradient(gradient) })
        ] as [(String, (inout PathStyleProps) -> Void)] {
            try check(data, width: 0.7, name, style: style)
        }
    }

    func testLargeBarOutlineFollowsTheShape() throws {
        let el = bars(points(wave(300), step: 0.25), width: 0.7)
        let first = try XCTUnwrap(el.largeCompoundOutline())
        XCTAssertTrue(first === el.largeCompoundOutline())
        el.barWidth = 0.9
        let second = try XCTUnwrap(el.largeCompoundOutline())
        XCTAssertFalse(first === second)
        var shape = LargeBarPathShape()
        shape.points = points(wave(300), step: 0.1)
        el.setShape(shape)
        XCTAssertFalse(second === el.largeCompoundOutline())
        el.baseDimIdx = 1
        XCTAssertNil(el.largeCompoundOutline(), "the bars start at different values")
    }

    // MARK: Lines

    private final class Line: Path {
        var emit: (PathProxy) -> Void = { _ in }
        override func buildPath(_ ctx: PathProxy, _ shape: PathShape, _ inBatch: Bool) { emit(ctx) }
    }

    private func line(_ emit: @escaping (PathProxy) -> Void) -> Line {
        let el = Line()
        el.emit = emit
        var props = PathStyleProps()
        props.fill = nil
        props.stroke = .string("#25a")
        props.lineWidth = 2
        props.lineJoin = "bevel"
        el.useStyle(props)
        return el
    }

    private func elementCount(_ path: CGPath) -> Int {
        var count = 0
        path.applyWithBlock { _ in count += 1 }
        return count
    }

    func testShortSegmentsAreLeftOut() throws {
        let el = line { ctx in
            _ = ctx.moveTo(10, 60)
            for i in 1...1000 { _ = ctx.lineTo(10 + Double(i) * 0.1, 60 + 20 * sin(Double(i) * 0.02)) }
        }
        let renderer = try XCTUnwrap(CGRenderer(size: CGSize(width: 120, height: 120), dpr: 2))
        func compiled() -> CGPath { return renderer.geometryCache.path(for: el.getCachedPathProxy(false)) }
        drawDisplayList([el], into: renderer)
        XCTAssertEqual(elementCount(compiled()), 1001)

        el.segmentIgnoreThreshold = 2
        drawDisplayList([el], into: renderer)
        let proxy = PathProxy()
        el.emit(proxy)
        proxy.setDPR(2)
        proxy.setScale(1, 1, 2)
        let rebuilt = CGPathRebuilder()
        proxy.rebuildPath(rebuilt, 1)
        XCTAssertEqual(compiled(), rebuilt.path)
        XCTAssertLessThan(elementCount(compiled()), 300)
        XCTAssertEqual(compiled().currentPoint.x, 110, accuracy: 1)

        // The first draw of an element gives the same line as the following ones.
        let first = try render([el], dpr: 2)
        XCTAssertEqual(try render([el], dpr: 2).maxDifference(from: first), 0)

        // A part of the line, after the element was scaled.
        el.scaleX = 0.5
        el.dirty()
        el.updateTransform()
        el.pathStyle?.strokePercent = 0.5
        drawDisplayList([el], into: renderer)
        let half = renderer.geometryCache.path(for: el.getCachedPathProxy(false), percent: 0.5)
        XCTAssertEqual(half.boundingBoxOfPath.maxX, 60, accuracy: 3)
    }

    /// A wave made of `count` curves, as a line series with `smooth` is. It goes up and down `turns` times.
    private func wave(curves count: Int, turns: Double, alongY: Bool = false, _ ctx: PathProxy) {
        let step = 100 / Double(count), f = turns * 2 * Double.pi / 100
        func y(_ x: Double) -> Double { return 60 + 40 * sin(x * f) }
        func slope(_ x: Double) -> Double { return 40 * f * cos(x * f) }
        func at(_ x: Double, _ y: Double) -> (Double, Double) { return alongY ? (y, 10 + x) : (10 + x, y) }
        let start = at(0, y(0))
        _ = ctx.moveTo(start.0, start.1)
        for i in 0..<count {
            let x0 = Double(i) * step, x1 = x0 + step
            let p1 = at(x0 + step / 3, y(x0) + slope(x0) * step / 3)
            let p2 = at(x1 - step / 3, y(x1) - slope(x1) * step / 3)
            let p3 = at(x1, y(x1))
            _ = ctx.bezierCurveTo(p1.0, p1.1, p2.0, p2.1, p3.0, p3.1)
        }
    }

    /// The stroke in strips is as close to an exact rendering as the stroke of a few curves is.
    func testDenseCurve() throws {
        func check(
            _ name: String, dpr: Double = 1, alongY: Bool = false, _ style: (inout PathStyleProps) -> Void = { _ in }
        ) throws {
            func el(_ curves: Int) -> Line {
                let el = line { self.wave(curves: curves, turns: 9, alongY: alongY, $0) }
                style(&el.pathStyle!)
                el.x = 0.3
                el.y = 0.7
                el.scaleX = 0.95
                return el
            }
            let truth = try exact(el(400), dpr: dpr)
            let (dense, few) = (try differences(el(3000), dpr), try differences(el(400), dpr))
            func differences(_ el: Line, _ dpr: Double) throws -> (max: Double, sum: Double) {
                let differences = zip(try render([el], dpr: dpr).alpha, truth).map { abs($0 - $1) }
                return (differences.max()!, differences.reduce(0, +))
            }
            XCTAssertLessThanOrEqual(dense.max, few.max + 12, name)
            XCTAssertLessThanOrEqual(dense.sum, few.sum * 1.4, name)
        }
        try check("plain")
        try check("along y", dpr: 2, alongY: true)
        try check("wide") { $0.lineWidth = 5; $0.lineCap = "square" }
        try check("opacity") { $0.opacity = 0.5 }
        try check("translucent color") { $0.stroke = .string("rgba(20,50,90,0.5)"); $0.lineWidth = 4 }
        try check("shadow") { $0.shadowColor = "#0a0"; $0.shadowOffsetX = 5; $0.shadowBlur = 3 }
        try check("gradient") { $0.stroke = flatGradient("#25a") }
    }

    /// The alpha of the pixels, from a rendering with 8 x 8 samples per pixel.
    private func exact(_ el: Element, dpr: Double) throws -> [Double] {
        let large = try render([el], dpr: dpr * 8)
        let width = large.width / 8
        var sums = [Double](repeating: 0, count: width * large.height / 8)
        for (i, alpha) in large.alpha.enumerated() {
            sums[i / large.width / 8 * width + i % large.width / 8] += alpha / 64
        }
        return sums
    }

    func testCurvesThatAreNotDense() {
        let cache = CGGeometryCache()
        func isDense(_ emit: (PathProxy) -> Void) -> Bool {
            let proxy = PathProxy()
            emit(proxy)
            return cache.geometry(for: proxy, percent: 1).isDenseCurve
        }
        XCTAssertTrue(isDense { wave(curves: 512, turns: 9, $0) })
        XCTAssertFalse(isDense { wave(curves: 511, turns: 9, $0) })
        XCTAssertFalse(isDense { wave(curves: 5000, turns: 3, $0) })
        // Straight segments may meet at an angle, so their join has to stay as it is.
        XCTAssertFalse(isDense { wave(curves: 512, turns: 9, $0); _ = $0.lineTo(0, 0) })
        XCTAssertFalse(isDense { ctx in
            _ = ctx.moveTo(0, 0)
            for _ in 0..<600 { _ = ctx.bezierCurveTo(0, 0, 0, 0, 0, 0) }
        })
    }

    func testStripsOfADenseCurve() throws {
        let proxy = PathProxy()
        wave(curves: 1000, turns: 9, proxy)
        let geometry = CGGeometryCache().geometry(for: proxy, percent: 1)
        let ctm = CGAffineTransform(a: 3, b: 0, c: 0, d: -3, tx: 7, ty: 360)
        let strips = try XCTUnwrap(geometry.strokeStrips(ctm, 2))
        // The line is 300 pixels long, a strip has 16.
        XCTAssertEqual(strips.count, 20, accuracy: 1)
        for (strip, next) in zip(strips, strips.dropFirst()) {
            XCTAssertEqual(strip.clip.maxX, next.clip.minX, accuracy: 1e-9)
            let edge = Double(strip.clip.maxX) * 3 + 7
            XCTAssertEqual(edge, edge.rounded(), accuracy: 1e-9)
            XCTAssertLessThan(elementCount(strip.line), 120)
        }
        XCTAssertLessThanOrEqual(strips[0].clip.minX, 9)
        XCTAssertGreaterThanOrEqual(strips.last!.clip.maxX, 111)
        XCTAssertNil(geometry.strokeStrips(ctm.rotated(by: 0.1), 2))
        XCTAssertNil(geometry.strokeStrips(CGAffineTransform(scaleX: 0, y: 1), 2))

        // Two lines are not connected.
        let two = PathProxy()
        wave(curves: 600, turns: 9, two)
        wave(curves: 600, turns: 9, two)
        let lines = try XCTUnwrap(CGGeometryCache().geometry(for: two, percent: 1).strokeStrips(ctm, 2))
        for strip in lines {
            strip.line.applyWithBlock { element in
                XCTAssertEqual(Double(element.pointee.points[0].x), Double(strip.clip.midX), accuracy: 7)
            }
        }
    }

    // MARK: The geometry cache

    func testCacheHoldsAllPathsOfAFrame() {
        let cache = CGGeometryCache(maxEntries: 2, maxCommands: 1000)
        let proxies = (0..<6).map { i -> PathProxy in
            let proxy = PathProxy()
            _ = proxy.rect(Double(i), 0, 2, 3)
            return proxy
        }
        cache.reserve(6)
        let paths = proxies.map { cache.path(for: $0) }
        for (proxy, path) in zip(proxies, paths) { XCTAssertTrue(path === cache.path(for: proxy)) }
        cache.reserve(1)
        _ = cache.path(for: PathProxy())
        XCTAssertEqual(cache.count, 2)
    }
}

private extension Pixels {
    var alpha: [Double] { return stride(from: 3, to: bytes.count, by: 4).map { Double(bytes[$0]) } }
}
