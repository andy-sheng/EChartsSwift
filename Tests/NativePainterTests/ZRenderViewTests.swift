import XCTest
import ZRenderKit
@testable import ApplePainterSupport
@testable import NativePainter

private final class CountingPainter: LayerHostedPainter {
    let rootLayer = CALayer()
    var frames = 0
    var sizes: [[Double?]] = []
    func refresh(_ displayList: [Displayable]) { frames += 1 }
    func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) { sizes.append([width, height, dpr]) }
    func clear() {}
    func getWidth() -> Double { return 100 }
    func getHeight() -> Double { return 100 }
    func dispose() {}
}

/// The frames, the size and the scale a `ZRenderView` gives its scene.
final class ZRenderViewTests: XCTestCase {

    private func makeView(_ painter: CountingPainter = CountingPainter(), dpr: Double? = 1) -> ZRenderView {
        return ZRenderView(frame: CGRect(x: 0, y: 0, width: 100, height: 100), dpr: dpr, painter: painter)
    }

    private func ticks(_ view: ZRenderView) -> Bool { view.frames?.isTicking ?? false }

    private func animate(_ el: Rect, for duration: Double, loop: Bool = false) {
        let animator = el.animate("shape", loop)
        animator.when(duration, ["width": 50.0]).start()
    }

    // MARK: Frames

    func testTheClockRunsOnlyWhileSomethingChanges() {
        let painter = CountingPainter()
        let view = makeView(painter)
        let el = rect(0, 0, 10, 10, fill: "#f00")
        view.zr.add(el)
        XCTAssertTrue(ticks(view))
        XCTAssertTrue(spin { !ticks(view) }, "nothing changes any more")
        let still = painter.frames
        XCTAssertGreaterThan(still, 0)

        el.attr("x", 5.0)
        XCTAssertTrue(ticks(view))
        XCTAssertTrue(spin { painter.frames == still + 1 })
        XCTAssertTrue(spin { !ticks(view) })
        XCTAssertEqual(painter.frames, still + 1)

        animate(el, for: 300)
        XCTAssertTrue(spin { !ticks(view) })
        XCTAssertEqual((el.shape as? RectShape)?.width, 50)
        XCTAssertGreaterThan(painter.frames, still + 3)
    }

    func testInputWakesTheClock() {
        let view = makeView()
        view.zr.add(rect(0, 0, 100, 100, fill: "#f00"))
        var moves = 0
        _ = view.zr.on("mousemove", { _, _ in moves += 1; return nil })
        XCTAssertTrue(spin { !ticks(view) })

        // The move waits for the next frame, so there has to be one.
        view.input.moved(NativeInputAdapter.Sample(x: 50, y: 50), which: NativeInputAdapter.Button.none)
        XCTAssertTrue(spin { moves == 1 })
        XCTAssertTrue(spin { !ticks(view) })
    }

    func testAnEventHandlerMayDisposeTheView() {
        let view = makeView()
        view.zr.add(rect(0, 0, 100, 100, fill: "#f00"))
        _ = view.zr.on("mousemove", { [weak view] _, _ in view?.zr.dispose(); return nil })
        view.input.moved(NativeInputAdapter.Sample(x: 50, y: 50), which: NativeInputAdapter.Button.none)
        XCTAssertTrue(spin { view.zr.isDisposed })
        XCTAssertTrue(spin { !ticks(view) })
        // Input, layout and another dispose after that do nothing.
        view.input.moved(NativeInputAdapter.Sample(x: 60, y: 50), which: NativeInputAdapter.Button.none)
        lay(view, 10, 10)
        view.zr.dispose()
        XCTAssertFalse(ticks(view))
    }

    func testAnArbitraryCallbackIsCalledUntilStopped() {
        var calls = 0
        let loop = AnimationLoop { calls += 1 }
        XCTAssertFalse(loop.isTicking)
        loop.start()
        XCTAssertTrue(spin { calls >= 3 })
        loop.stop()
        let stopped = calls
        _ = spin(0.1) { false }
        XCTAssertEqual(calls, stopped)
    }

    // MARK: Size and scale

    private func lay(_ view: ZRenderView, _ width: Double, _ height: Double) {
        view.frame = CGRect(x: 0, y: 0, width: width, height: height)
        #if canImport(UIKit)
        view.setNeedsLayout()
        view.layoutIfNeeded()
        #else
        view.layout()
        #endif
    }

    func testTheSurfaceFollowsTheView() {
        let painter = CountingPainter()
        let view = makeView(painter)
        view.zr.add(rect(0, 0, 10, 10, fill: "#f00"))
        lay(view, 300, 200)
        XCTAssertEqual(painter.rootLayer.frame, CGRect(x: 0, y: 0, width: 300, height: 200))
        XCTAssertEqual(painter.sizes, [[300, 200, nil]])
        XCTAssertEqual(painter.frames, 1, "painted with the layout, not with the next frame")
        // A layout that changes nothing costs nothing, and a collapsed view keeps its surface.
        lay(view, 300, 200)
        lay(view, 0, 200)
        XCTAssertEqual(painter.sizes.count, 1)
        XCTAssertEqual(painter.frames, 1)
    }

    func testPaintersChangeTheirScale() throws {
        let painter = CALayerPainter(size: CGSize(width: 40, height: 30), dpr: 1)
        painter.configLayer(1, LayerConfig(motionBlur: true, lastFrameAlpha: 0.9))
        let upper = rect(0, 0, 10, 10, fill: "#f00")
        upper.zlevel = 1
        painter.refresh([upper])
        painter.resize(nil, nil, 3)
        XCTAssertEqual(painter.surfaceSize, CGSize(width: 40, height: 30))
        XCTAssertEqual(painter.rootLayer.contentsScale, 3)
        XCTAssertEqual(painter.rootLayer.sublayers?.first?.contentsScale, 3)
        XCTAssertFalse(painter._testHasRetainedFrame(1), "drawn for the old scale")
        painter.configLayer(1, LayerConfig(motionBlur: false))
        painter.refresh([rect(0, 0, 10, 10, fill: "#f00")])
        XCTAssertEqual(try contents(painter).width, 120)
    }
}

#if canImport(AppKit) && !canImport(UIKit)
import AppKit

final class ZRenderViewWindowTests: XCTestCase {

    /// A window on a screen of another scale.
    private final class ScaledWindow: NSWindow {
        var scale: CGFloat = 3
        override var backingScaleFactor: CGFloat { return scale }
    }

    private func makeWindow() -> ScaledWindow {
        _ = NSApplication.shared
        let window = ScaledWindow(
            contentRect: NSRect(x: 0, y: 0, width: 100, height: 100), styleMask: [.borderless],
            backing: .buffered, defer: false
        )
        window.isReleasedWhenClosed = false
        return window
    }

    private func ticks(_ view: ZRenderView) -> Bool { view.frames?.isTicking ?? false }

    func testNoFramesOutsideTheWindow() {
        let window = makeWindow()
        let view = ZRenderView(frame: NSRect(x: 0, y: 0, width: 100, height: 100), dpr: 1)
        let el = rect(0, 0, 10, 10, fill: "#f00")
        view.zr.add(el)
        el.animate("shape", true).when(1000, ["width": 50.0]).start()
        XCTAssertTrue(ticks(view), "a view that was never in a window can still be animated")

        window.contentView?.addSubview(view)
        XCTAssertTrue(ticks(view))
        view.removeFromSuperview()
        XCTAssertFalse(ticks(view))
        el.attr("x", 5.0)
        XCTAssertFalse(ticks(view))
        window.contentView?.addSubview(view)
        XCTAssertTrue(ticks(view))
    }

    func testTheScaleIsThatOfTheScreen() throws {
        let window = makeWindow()
        let view = ZRenderView(frame: NSRect(x: 0, y: 0, width: 50, height: 40))
        view.zr.add(rect(0, 0, 10, 10, fill: "#f00"))
        window.contentView?.addSubview(view)
        view.layout()
        let painter = try XCTUnwrap(view.painter as? CALayerPainter)
        XCTAssertEqual(painter.dpr, 3)
        XCTAssertEqual(try contents(painter).width, 150, "painted with the layout, not with the next frame")

        window.scale = 1
        view.viewDidChangeBackingProperties()
        XCTAssertEqual(painter.dpr, 1)
        XCTAssertEqual(painter.surfaceSize, CGSize(width: 50, height: 40))
        view.zr.flush()
        XCTAssertEqual(try contents(painter).width, 50)
    }

    func testAGivenScaleStays() throws {
        let window = makeWindow()
        let view = ZRenderView(frame: NSRect(x: 0, y: 0, width: 50, height: 40), dpr: 2)
        window.contentView?.addSubview(view)
        view.layout()
        view.viewDidChangeBackingProperties()
        XCTAssertEqual((view.painter as? CALayerPainter)?.dpr, 2)
    }

    /// A painter that the app made for a scale of its own.
    func testAnInjectedPainterKeepsItsScale() throws {
        let window = makeWindow()
        let painter = CALayerPainter(size: CGSize(width: 50, height: 40), dpr: 1.5)
        let view = ZRenderView(frame: NSRect(x: 0, y: 0, width: 50, height: 40), painter: painter)
        view.zr.add(rect(0, 0, 10, 10, fill: "#f00"))
        window.contentView?.addSubview(view)
        view.layout()
        view.viewDidChangeBackingProperties()
        view.zr.flush()
        XCTAssertEqual(painter.dpr, 1.5)
        XCTAssertEqual(try contents(painter).width, 75)
    }

    /// The app did not ask for the new surface, and it will not add the content a second time.
    func testIncrementalContentSurvivesAnotherScreen() throws {
        let window = makeWindow()
        window.scale = 1
        let view = ZRenderView(frame: NSRect(x: 0, y: 0, width: 50, height: 40))
        window.contentView?.addSubview(view)
        view.layout()
        let incremental = IncrementalDisplayable()
        incremental.addDisplayable(rect(5, 10, 20, 15, fill: "#f00"))
        incremental.addDisplayable(rect(30, 10, 10, 15, fill: "#00f"), true)
        view.zr.add(incremental)
        view.zr.flush()
        let painter = try XCTUnwrap(view.painter as? CALayerPainter)
        for scale in [1, 2, 3, 1] {
            window.scale = CGFloat(scale)
            view.viewDidChangeBackingProperties()
            view.zr.refresh()
            view.zr.flush()
            let pixels = try contents(painter)
            XCTAssertEqual(pixels.width, 50 * scale)
            XCTAssertEqual(
                pixels.extent(where: { $0.a > 128 }),
                CGRect(x: 5 * scale, y: 10 * scale, width: 35 * scale, height: 15 * scale)
            )
            XCTAssertEqual(pixels.at(15 * scale, 17 * scale).r, 255)
            XCTAssertEqual(pixels.at(35 * scale, 17 * scale).b, 255)
            XCTAssertEqual(pixels.at(27 * scale, 17 * scale).a, 0)
        }
    }
}
#endif
