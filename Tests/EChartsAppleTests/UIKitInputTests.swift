#if canImport(UIKit)
import XCTest
import UIKit
import ZRenderKit
@testable import EChartsApple

// Recognizers as UIKit reports them for the pointer of an iPad: a test cannot create trackpad events.
private final class StubHover: UIHoverGestureRecognizer {
    var at = CGPoint.zero
    var phase = UIGestureRecognizer.State.changed
    override var state: UIGestureRecognizer.State { get { phase } set { phase = newValue } }
    override func location(in view: UIView?) -> CGPoint { at }
}

private final class StubScroll: UIPanGestureRecognizer {
    var at = CGPoint(x: 50, y: 50)
    var distance = CGPoint.zero
    var phase = UIGestureRecognizer.State.changed
    override var state: UIGestureRecognizer.State { get { phase } set { phase = newValue } }
    override func location(in view: UIView?) -> CGPoint { at }
    override func translation(in view: UIView?) -> CGPoint { distance }
    override func setTranslation(_ translation: CGPoint, in view: UIView?) { distance = translation }
}

private final class StubPinch: UIPinchGestureRecognizer {
    var phase = UIGestureRecognizer.State.changed
    override var state: UIGestureRecognizer.State { get { phase } set { phase = newValue } }
    override func location(in view: UIView?) -> CGPoint { CGPoint(x: 50, y: 50) }
}

/// The trackpad, the mouse and the pinches of an iPad, and what a `UIView` needs around them.
final class UIKitInputTests: XCTestCase {

    private var view: ZRenderView!
    private var input: NativeInputAdapter { view.input }

    override func setUp() {
        view = ZRenderView(frame: CGRect(x: 0, y: 0, width: 100, height: 100), dpr: 1)
        view.zr.add(rect(0, 0, 100, 100, fill: "#f00"))
        input.pointer.coalescesMoves = false
    }

    override func tearDown() { view = nil }

    private func record(_ names: String...) -> () -> [String] {
        var log: [String] = []
        for name in names {
            _ = view.zr.on(name, { _, args in
                let e = args.first as? ElementEvent
                log.append("\(name) \(Int(e?.offsetX ?? -1)),\(Int(e?.offsetY ?? -1))")
                return nil
            })
        }
        return { defer { log = [] }; return log }
    }

    func testAHoveringPointerMovesAndLeaves() {
        let log = record("mousemove", "mousedown", "globalout")
        let hover = StubHover()
        hover.at = CGPoint(x: 20, y: 30)
        hover.phase = .began
        input.hoverChanged(hover)
        hover.at = CGPoint(x: 40, y: 50)
        hover.phase = .changed
        input.hoverChanged(hover)
        XCTAssertEqual(log(), ["mousemove 20,30", "mousemove 40,50"])
        hover.phase = .ended
        input.hoverChanged(hover)
        XCTAssertEqual(log().map { $0.split(separator: " ")[0] }, ["globalout"])
    }

    func testAScrollIsAWheel() {
        var deltas: [Double] = []
        _ = view.zr.on("mousewheel", { _, args in
            let e = args.first as? ElementEvent
            deltas.append(e?.wheelDelta ?? 0)
            (e?.event as? ZRRawEvent)?.preventDefault()
            return nil
        })
        let scroll = StubScroll()
        scroll.distance = CGPoint(x: 0, y: 12)
        scroll.phase = .possible
        XCTAssertTrue(input.gestureRecognizerShouldBegin(scroll), "the chart uses it")
        XCTAssertEqual(scroll.distance, .zero, "delivered steps are not delivered again")
        scroll.phase = .changed
        scroll.distance = CGPoint(x: 0, y: -9)
        input.scrollChanged(scroll)
        XCTAssertEqual(deltas.count, 2)
        XCTAssertGreaterThan(deltas[0], 0)
        XCTAssertLessThan(deltas[1], 0)
        scroll.phase = .ended
        scroll.distance = CGPoint(x: 0, y: 5)
        input.scrollChanged(scroll)
        XCTAssertEqual(deltas.count, 2)
    }

    /// Then an enclosing scroll view scrolls.
    func testAScrollNobodyListensToDoesNotBegin() {
        let scroll = StubScroll()
        scroll.distance = CGPoint(x: 0, y: 12)
        XCTAssertFalse(input.gestureRecognizerShouldBegin(scroll))
    }

    func testThePinchOfTwoFingersIsAPinch() {
        var scales: [Double] = []
        _ = view.zr.on("pinch", { _, args in
            scales.append((args.first as? ElementEvent)?.pinchScale ?? 0)
            return nil
        })
        let pinch = StubPinch()
        pinch.scale = 1.5
        input.pinchChanged(pinch)
        XCTAssertEqual(scales, [1.5])
        XCTAssertEqual(pinch.scale, 1)
    }

    func testTheViewListensToThePointerAndNotToPanningFingers() throws {
        XCTAssertTrue(view.isMultipleTouchEnabled)
        let recognizers = try XCTUnwrap(view.gestureRecognizers)
        XCTAssertTrue(recognizers.contains { $0 is UIHoverGestureRecognizer })
        let scroll = try XCTUnwrap(recognizers.compactMap { $0 as? UIPanGestureRecognizer }.first)
        XCTAssertEqual(scroll.allowedScrollTypesMask, .all)
        XCTAssertFalse(input.gestureRecognizer(scroll, shouldReceive: UIEvent()))
    }

    func testTheSurfaceFollowsTheViewAndTheScreen() throws {
        let view = ZRenderView(frame: CGRect(x: 0, y: 0, width: 100, height: 100))
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 400, height: 400))
        window.addSubview(view)
        window.isHidden = false
        view.layoutIfNeeded()
        XCTAssertEqual(Double(view.painter.rootLayer.contentsScale), Double(window.traitCollection.displayScale))
        view.frame = CGRect(x: 0, y: 0, width: 300, height: 200)
        view.layoutIfNeeded()
        XCTAssertEqual(view.zr.getWidth(), 300)
        XCTAssertEqual(view.zr.getHeight(), 200)
        XCTAssertEqual(view.painter.rootLayer.frame, view.bounds)
        view.removeFromSuperview()
        XCTAssertEqual(view.frames?.isSuspended, true)
        window.isHidden = true
    }
}
#endif
