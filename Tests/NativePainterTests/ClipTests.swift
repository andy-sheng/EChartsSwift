import XCTest
import CoreGraphics
@testable import ZRenderKit
@testable import ApplePainterSupport
@testable import NativePainter

/// A round clip that counts how often it is applied. The painter asks for its area each time; it does not
/// build the geometry each time, which it caches.
private final class CountingClip: Path {
    private(set) var applied = 0

    override func buildPath(_ ctx: PathProxy, _ shape: PathShape, _ inBatch: Bool) {
        _ = ctx.arc(50, 50, 40, 0, Double.pi * 2, false)
    }

    override func isZeroArea() -> Bool {
        applied += 1
        return super.isZeroArea()
    }
}

final class ClipTests: XCTestCase {

    func testGroupClipIsAppliedOnceForAllChildren() throws {
        let clip = CountingClip()
        let group = Group()
        for i in 0..<40 { group.add(rect(Double(i) * 3, 0, 2, 120, fill: "#f00")) }
        group.setClipPath(clip)
        let list = flattenDisplayList(group)
        let before = clip.applied
        let renderer = try XCTUnwrap(CGRenderer(size: CGSize(width: 120, height: 120), dpr: 1))
        drawDisplayList(list, into: renderer)
        XCTAssertEqual(clip.applied - before, 1)

        let pixels = Pixels(try XCTUnwrap(renderer.ctx.makeImage()))
        XCTAssertEqual(pixels.at(48, 50).r, 255)
        XCTAssertEqual(pixels.at(48, 4).a, 0)     // above the circle
        XCTAssertEqual(pixels.at(100, 50).a, 0)   // right of it
    }

    func testClipFollowsTheElements() throws {
        func clipped(_ group: Group, _ x: Double, _ width: Double) -> Group {
            group.setClipPath(rect(x, 0, width, 120, fill: "#000"))
            return group
        }
        // Per row: a different chain than the row before, so each switch is exercised.
        let outer = Group()
        outer.add(rect(0, 0, 120, 10, fill: "#f00"))
        let inner = clipped(Group(), 0, 30)
        inner.add(rect(0, 10, 120, 10, fill: "#f00"))
        outer.add(inner)
        outer.add(rect(0, 20, 120, 10, fill: "#f00"))
        _ = clipped(outer, 10, 50)
        let other = clipped(Group(), 80, 20)
        other.add(rect(0, 40, 120, 10, fill: "#f00"))
        let pixels = try render([
            outer, rect(0, 30, 120, 10, fill: "#f00"), other, rect(0, 50, 120, 10, fill: "#f00")
        ])
        func span(_ y: Int) -> [Int] {
            let xs = (0..<120).filter { pixels.at($0, y).a > 0 }
            return [xs.first ?? -1, xs.count]
        }
        XCTAssertEqual(span(5), [10, 50])
        XCTAssertEqual(span(15), [10, 20])
        XCTAssertEqual(span(25), [10, 50])
        XCTAssertEqual(span(35), [0, 120])
        XCTAssertEqual(span(45), [80, 20])
        XCTAssertEqual(span(55), [0, 120])
    }

    func testClipWithoutAreaHidesEverything() throws {
        for clip in [rect(20, 20, 0, 50, fill: "#000"), Polyline() as Path] {
            let group = Group()
            group.add(rect(0, 0, 100, 100, fill: "#f00"))
            group.setClipPath(clip)
            XCTAssertEqual(
                try render([group, rect(110, 110, 5, 5, fill: "#0f0")]).paintedCount, 25, "\(type(of: clip))"
            )
        }
    }

    func testClipKeepsItsOwnTransform() throws {
        let group = Group()
        group.x = 10
        group.add(rect(0, 0, 100, 20, fill: "#f00"))
        let clip = rect(0, 0, 10, 20, fill: "#000")
        clip.x = 5; clip.scaleX = 2
        group.setClipPath(clip)
        XCTAssertEqual(try render([group]).extent { $0.a > 0 }, CGRect(x: 15, y: 0, width: 20, height: 20))
    }

    func testIncrementalLayerDoesNotInheritTheClipBeforeIt() throws {
        let clipped = Group()
        clipped.add(rect(0, 0, 20, 20, fill: "#f00"))
        clipped.setClipPath(rect(0, 0, 10, 10, fill: "#000"))
        let incremental = rect(50, 50, 20, 20, fill: "#00f")
        incremental.incremental = 1
        let pixels = try render([clipped, incremental])
        XCTAssertEqual(pixels.at(60, 60).b, 255)
        XCTAssertEqual(pixels.at(15, 15).a, 0)
    }

    func testTransformOfAnIncrementalElementReachesItsChildren() throws {
        let incremental = IncrementalDisplayable()
        incremental.x = 30
        incremental.addDisplayable(rect(0, 0, 10, 10, fill: "#f00"))
        XCTAssertEqual(try render([incremental]).extent { $0.a > 0 }, CGRect(x: 30, y: 0, width: 10, height: 10))

        let renderer = try XCTUnwrap(CGRenderer(size: CGSize(width: 120, height: 120), dpr: 1))
        drawDisplayable(incremental, into: renderer)
        XCTAssertEqual(
            Pixels(try XCTUnwrap(renderer.ctx.makeImage())).extent { $0.a > 0 },
            CGRect(x: 30, y: 0, width: 10, height: 10)
        )
    }
}
