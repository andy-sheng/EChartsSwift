import XCTest
import CoreGraphics
import QuartzCore
import ZRenderKit
@testable import NativePainter

/// The surfaces a live painter keeps between frames.
final class PainterSurfaceTests: XCTestCase {

    private func layeredPainter() -> (CALayerPainter, [Displayable]) {
        let painter = CALayerPainter(size: CGSize(width: 100, height: 100), dpr: 1)
        painter.configLayer(1, LayerConfig(motionBlur: true, lastFrameAlpha: 0.9))
        let below = rect(0, 0, 50, 50, fill: "#f00"), above = rect(50, 50, 50, 50, fill: "#0f0")
        above.zlevel = 1
        painter.refresh([below, above])
        return (painter, [below, above])
    }

    func testClearRemovesTheZlevelLayers() throws {
        let (painter, list) = layeredPainter()
        XCTAssertEqual(painter.rootLayer.sublayers?.count, 2)
        painter.clear()
        XCTAssertEqual(painter.rootLayer.sublayers?.count ?? 0, 0)
        XCTAssertFalse(painter._testHasRetainedFrame(1))
        // The next frame has to show up in the layer tree again.
        painter.refresh(list)
        XCTAssertEqual(painter.rootLayer.sublayers?.count, 2)
        XCTAssertEqual(painter._testZSublayerCount, 2)
        XCTAssertTrue(try XCTUnwrap(painter.rootLayer.sublayers).allSatisfy { $0.contents != nil })
    }

    func testResizeReachesTheZlevelLayers() throws {
        let (painter, list) = layeredPainter()
        painter.resize(200, 300, nil)
        // The trail was laid out for the old size.
        XCTAssertFalse(painter._testHasRetainedFrame(1))
        painter.refresh(list)
        let sublayers = try XCTUnwrap(painter.rootLayer.sublayers)
        XCTAssertEqual(sublayers.map { $0.frame }, [CGRect](repeating: CGRect(x: 0, y: 0, width: 200, height: 300), count: 2))
        XCTAssertEqual(painter._testSublayerContents(1)?.width, 200)
        XCTAssertEqual(painter._testSublayerContents(1)?.height, 300)
    }

    func testResizeToTheSameSizeKeepsRetainedPixels() throws {
        let painter = CALayerPainter(size: CGSize(width: 60, height: 60), dpr: 1)
        let incremental = IncrementalDisplayable()
        incremental.addDisplayable(rect(0, 0, 20, 20, fill: "#f00"), true)
        painter.refresh([incremental])
        painter.resize(60, 60, nil)   // what a layout pass does
        painter.refresh([incremental])
        XCTAssertEqual(try contents(painter).at(10, 10).r, 255)
    }

    func testResizeWithOneDimensionKeepsTheOther() {
        let painter = CALayerPainter(size: CGSize(width: 60, height: 60), dpr: 1)
        painter.resize(100, nil, nil)
        XCTAssertEqual(painter.surfaceSize, CGSize(width: 100, height: 60))
    }

    func testMotionBlurIsLimitedToItsZlevel() throws {
        let (painter, list) = layeredPainter()
        (list[0] as! Rect).x = 20
        (list[1] as! Rect).x = -20
        for el in list { el.update() }
        painter.refresh(list)
        let below = Pixels(try XCTUnwrap(painter._testSublayerContents(0)))
        let above = Pixels(try XCTUnwrap(painter._testSublayerContents(1)))
        XCTAssertEqual(below.at(5, 5).a, 0, "no trail")
        XCTAssertGreaterThan(above.at(95, 95).a, 200, "trail of the previous frame")
    }

    /// The retained bitmap of an incremental element is as large as the surface, so it must not outlive
    /// the element.
    func testRetainedBitmapsAreDroppedWithTheirElement() {
        let painter = CALayerPainter(size: CGSize(width: 60, height: 60), dpr: 1)
        let zr = ZRenderKit.`init`(nil, nil, painter: painter, proxy: nil)
        defer { zr.dispose() }
        var last: IncrementalDisplayable?
        for _ in 0..<5 {
            if let last = last { zr.remove(last) }
            let incremental = IncrementalDisplayable()
            incremental.addDisplayable(rect(0, 0, 20, 20, fill: "#f00"), true)
            zr.add(incremental)
            zr.flush()
            last = incremental
        }
        XCTAssertEqual(painter._testIncrementalLayerCount, 1)

        // Hidden is not gone: its pixels cannot be drawn again.
        last!.ignore = true
        zr.refresh(); zr.flush()
        XCTAssertEqual(painter._testIncrementalLayerCount, 1)

        zr.remove(last!)
        zr.refresh(); zr.flush()
        XCTAssertEqual(painter._testIncrementalLayerCount, 0)
    }

    func testBackgroundColorCanBeRemoved() throws {
        let painter = CALayerPainter(size: CGSize(width: 10, height: 10), dpr: 1)
        painter.setBackgroundColor("#ff0000")
        painter.refresh([])
        XCTAssertEqual(try contents(painter).at(5, 5).r, 255)
        painter.setBackgroundColor(nil)
        painter.refresh([])
        XCTAssertEqual(try contents(painter).at(5, 5).a, 0)
    }
}
