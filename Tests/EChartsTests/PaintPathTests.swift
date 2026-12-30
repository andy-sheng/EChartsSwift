// The shortcuts for the geometry of large data sets paint the same picture as the plain geometry.

import CoreGraphics
@testable import ECharts
import XCTest

final class PaintPathTests: XCTestCase {

    /// The segments of a path in the draw list
    private struct Segments {
        var words: [UInt32] = []

        private mutating func add(_ verb: DrawListVerb, _ points: Double...) {
            words.append(verb.rawValue)
            words += points.map { Float($0).bitPattern }
        }
        mutating func move(_ x: Double, _ y: Double) { add(.move, x, y) }
        mutating func line(_ x: Double, _ y: Double) { add(.line, x, y) }
        mutating func cubic(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double, _ x: Double, _ y: Double) {
            add(.cubic, x1, y1, x2, y2, x, y)
        }
        mutating func rect(_ r: CGRect) {
            move(Double(r.minX), Double(r.minY))
            line(Double(r.maxX), Double(r.minY))
            line(Double(r.maxX), Double(r.maxY))
            line(Double(r.minX), Double(r.maxY))
            add(.close)
        }

        /// A wave made of `count` curves, as a line series with `smooth` is. It goes up and down `turns` times.
        mutating func wave(curves count: Int, turns: Double) {
            let step = 100 / Double(count), f = turns * 2 * Double.pi / 100
            func y(_ x: Double) -> Double { return 60 + 40 * sin(x * f) }
            func slope(_ x: Double) -> Double { return 40 * f * cos(x * f) }
            move(10, y(0))
            for i in 0..<count {
                let x0 = Double(i) * step, x1 = x0 + step
                cubic(10 + x0 + step / 3, y(x0) + slope(x0) * step / 3, 10 + x1 - step / 3, y(x1) - slope(x1) * step / 3,
                      10 + x1, y(x1))
            }
        }
    }

    private func path(_ emit: (inout Segments) -> Void) throws -> PaintPath {
        var segments = Segments()
        emit(&segments)
        return try PaintPath(segments.words[...])
    }

    // MARK: Segments

    func testSegmentsThatMakeNoPathAreAnError() {
        func check(_ words: [UInt32], at: Int, line: UInt = #line) {
            XCTAssertThrowsError(try PaintPath(words[...]), line: line) {
                XCTAssertEqual($0 as? DrawListReader.ReadError, .malformed(at: at), line: line)
            }
        }
        check([DrawListVerb.line.rawValue, 0, 0], at: 0)
        check([DrawListVerb.move.rawValue, 0], at: 0)
        check([DrawListVerb.move.rawValue, 0, 0, 99], at: 3)
        XCTAssertTrue(try PaintPath([]).compiled.path.isEmpty)
    }

    /// A line of no length would get the caps of the stroke, and one to a missing value has no place.
    func testLinesWithoutALengthAreLeftOut() throws {
        func count(_ path: CGPath) -> Int {
            var count = 0
            path.applyWithBlock { _ in count += 1 }
            return count
        }
        let path = try path {
            $0.move(10, 10); $0.line(10, 10); $0.line(.nan, 20); $0.line(20, 10); $0.line(20, 10); $0.line(20, 20)
        }
        XCTAssertEqual(count(path.compiled.path), 3)
        XCTAssertEqual(path.compiled.path.currentPoint, CGPoint(x: 20, y: 20))
    }

    // MARK: Dense curves

    func testCurvesThatAreNotDense() throws {
        func isDense(_ emit: (inout Segments) -> Void) throws -> Bool { return try path(emit).compiled.isDenseCurve }
        XCTAssertTrue(try isDense { $0.wave(curves: 512, turns: 9) })
        XCTAssertFalse(try isDense { $0.wave(curves: 511, turns: 9) })
        XCTAssertFalse(try isDense { $0.wave(curves: 5000, turns: 3) })
        // Straight segments may meet at an angle, so their join has to stay as it is.
        XCTAssertFalse(try isDense { $0.wave(curves: 512, turns: 9); $0.line(0, 0) })
        XCTAssertFalse(try isDense {
            $0.move(0, 0)
            for _ in 0..<600 { $0.cubic(0, 0, 0, 0, 0, 0) }
        })
    }

    func testStripsOfADenseCurve() throws {
        let wave = try path { $0.wave(curves: 1000, turns: 9) }.compiled
        let ctm = CGAffineTransform(a: 3, b: 0, c: 0, d: -3, tx: 7, ty: 360)
        let strips = try XCTUnwrap(wave.strokeStrips(ctm, 2))
        // The line is 300 pixels long, a strip has 16.
        XCTAssertEqual(strips.count, 20, accuracy: 1)
        for (strip, next) in zip(strips, strips.dropFirst()) {
            XCTAssertEqual(strip.clip.maxX, next.clip.minX, accuracy: 1e-9)
            let edge = Double(strip.clip.maxX) * 3 + 7
            XCTAssertEqual(edge, edge.rounded(), accuracy: 1e-9)
            var count = 0
            strip.line.applyWithBlock { _ in count += 1 }
            XCTAssertLessThan(count, 120)
        }
        XCTAssertLessThanOrEqual(strips[0].clip.minX, 9)
        XCTAssertGreaterThanOrEqual(strips.last!.clip.maxX, 111)
        XCTAssertNil(wave.strokeStrips(ctm.rotated(by: 0.1), 2))
        XCTAssertNil(wave.strokeStrips(CGAffineTransform(scaleX: 0, y: 1), 2))

        // Two lines are not connected.
        let two = try path { $0.wave(curves: 600, turns: 9); $0.wave(curves: 600, turns: 9) }.compiled
        for strip in try XCTUnwrap(two.strokeStrips(ctm, 2)) {
            strip.line.applyWithBlock { element in
                XCTAssertEqual(Double(element.pointee.points[0].x), Double(strip.clip.midX), accuracy: 7)
            }
        }
    }

    // MARK: Many shapes

    private func context() -> CGContext {
        return CGContext(
            data: nil, width: 96, height: 96, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        )!
    }

    private func maxDifference(_ a: CGContext, _ b: CGContext) -> Int {
        func pixels(_ context: CGContext) -> Data { return context.makeImage()!.dataProvider!.data! as Data }
        return zip(pixels(a), pixels(b)).map { abs(Int($0) - Int($1)) }.max()!
    }

    private func color(_ rgb: UInt32, alpha: UInt32 = 255) -> PaintColor { return PaintColor(word: alpha << 24 | rgb) }

    func testOpaqueRectsOfOnePathIncludingTheirEdges() {
        let rects = (0..<32).map { CGRect(x: 5.25 + Double($0) * 0.02, y: 8.2 + Double($0 % 7), width: 1.38, height: 40.5) }
        let actual = context(), expected = context()
        CGRenderer(actual, flipped: false).fillRects(rects, .color(color(0x3366CC)), compound: true)
        expected.setFillColor(color(0x3366CC).cgColor)
        expected.addRects(rects)
        expected.fillPath()
        XCTAssertEqual(maxDifference(actual, expected), 0)
    }

    func testSingleRectsAddUp() {
        let rects = Array(repeating: CGRect(x: 5.25, y: 8.2, width: 3.38, height: 40.5), count: 64)
        let actual = context(), expected = context()
        CGRenderer(actual, flipped: false).fillRects(rects, .color(color(0x3366CC, alpha: 102)), compound: false)
        expected.setFillColor(color(0x3366CC, alpha: 102).cgColor)
        for rect in rects { expected.fill(rect) }
        XCTAssertEqual(maxDifference(actual, expected), 0)
    }

    /// ECharts fills the path of a large bar series once.
    func testTranslucentRectsOfOnePathDoNotAddUp() {
        let rect = CGRect(x: 5, y: 8, width: 30, height: 40)
        for (alpha, opacity) in [(102, 1.0), (255, 0.4), (128, 0.5)] as [(UInt32, Double)] {
            let actual = context(), expected = context()
            let renderer = CGRenderer(actual, flipped: false)
            renderer.opacity(opacity)
            renderer.fillRects(Array(repeating: rect, count: 64), .color(color(0x3366CC, alpha: alpha)), compound: true)
            expected.setAlpha(opacity)
            expected.setFillColor(color(0x3366CC, alpha: alpha).cgColor)
            expected.fill(rect)
            XCTAssertLessThanOrEqual(maxDifference(actual, expected), 2, "\(alpha), \(opacity)")
        }
    }

    /// The symbols of a large series are painted in parts, but as one fill and one stroke: where they overlap, a translucent
    /// color, the opacity or a shadow does not add up.
    func testPartsPaintLikeOnePath() throws {
        let rects = (0..<24).map { CGRect(x: 8 + ($0 % 6) * 9, y: 10 + ($0 / 6) * 11, width: 30, height: 24) }
        let path = try path { segments in rects.forEach { segments.rect($0) } }
        let parts = try XCTUnwrap(path.parts(subpaths: 1))
        XCTAssertEqual(parts.count, 3)
        XCTAssertNil(try self.path { segments in rects.prefix(8).forEach { segments.rect($0) } }.parts(subpaths: 1))

        for (alpha, opacity, hasShadow) in [(255, 1, false), (102, 1, false), (255, 0.5, false), (153, 0.7, true)]
            as [(UInt32, Double, Bool)] {
            let actual = context(), expected = context()
            let renderer = CGRenderer(actual, flipped: false), line = LineStyle(width: 2)
            let blue = color(0x3366CC, alpha: alpha), red = color(0xE5331A, alpha: alpha)
            renderer.opacity(opacity)
            expected.setAlpha(opacity)
            if hasShadow {
                renderer.shadow(ShadowStyle(blur: 0, color: color(0, alpha: 128), offsetX: 2, offsetY: 3))
                expected.setShadow(offset: CGSize(width: 2, height: 3), blur: 0, color: color(0, alpha: 128).cgColor)
            }
            renderer.paintParts(parts, blue)
            renderer.paintParts(parts, red, stroke: line)
            expected.addPath(path.compiled.path)
            expected.setFillColor(blue.cgColor)
            expected.fillPath()
            expected.addPath(path.compiled.path)
            expected.setStrokeColor(red.cgColor)
            expected.setLineWidth(2)
            expected.strokePath()
            // A shadow cast by the layer rounds the 8-bit channels once more: ±1.
            XCTAssertLessThanOrEqual(maxDifference(actual, expected), hasShadow ? 1 : 0, "\(alpha), \(opacity), \(hasShadow)")
        }
    }
}
