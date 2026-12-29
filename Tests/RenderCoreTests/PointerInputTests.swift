import XCTest
import ZRenderKit
import RenderCore

/// The event sequence zrender receives, as "name" or "name:detail" entries.
private final class EventLog {
    private(set) var entries: [String] = []
    private(set) var last: [String: ElementEvent] = [:]

    init(_ zr: ZRender, moves: Bool = false) {
        var names = ["mousedown", "mouseup", "click", "dblclick", "contextmenu", "mousewheel", "pinch", "globalout"]
        if moves { names.append("mousemove") }
        for name in names {
            _ = zr.on(name, { [unowned self] _, args in
                self.entries.append(name)
                self.last[name] = args.first as? ElementEvent
                return nil
            })
        }
    }

    func take() -> [String] {
        defer { entries = [] }
        return entries
    }

    func raw(_ name: String) -> ZRRawEvent? { last[name]?.event as? ZRRawEvent }
}

private func makeScene(draggable: Bool = false) -> (PointerInput, ZRender, Rect) {
    let proxy = HostHandlerProxy()
    let zr = ZRenderKit.`init`(nil, nil, painter: StubPainter(width: 200, height: 200), proxy: proxy)
    let el = rect(50, 50, 100, 100, fill: "#f00")
    if draggable { el.draggable = .true }
    zr.add(el)
    return (PointerInput(proxy: proxy, surfaceSize: { (200, 200) }), zr, el)
}

private func at(_ x: Double, _ y: Double) -> PointerInput.Sample {
    return PointerInput.Sample(x: x, y: y)
}

final class PointerInputTests: XCTestCase {

    typealias Button = PointerInput.Button

    // MARK: Mouse

    func testRightClickReleasesADraggedElement() {
        let (input, zr, el) = makeScene(draggable: true)
        defer { zr.dispose() }
        let log = EventLog(zr)
        input.pressed(at(100, 100), which: Button.right)
        input.released(at(100, 100), which: Button.right)
        input.moved(at(160, 170), which: Button.none)
        XCTAssertEqual(log.take(), ["mousedown", "contextmenu", "mouseup"])
        XCTAssertEqual(el.x, 0)
        XCTAssertEqual(el.y, 0)
        XCTAssertFalse(el.dragging)
    }

    /// A menu runs its own event loop, so the view never gets the release.
    func testReleaseSwallowedByAMenuIsSentWithTheNextMove() {
        let (input, zr, el) = makeScene(draggable: true)
        defer { zr.dispose() }
        let log = EventLog(zr)
        input.pressed(at(100, 100), which: Button.right)
        input.moved(at(160, 170), which: Button.none)
        XCTAssertEqual(log.take(), ["mousedown", "contextmenu", "mouseup"])
        XCTAssertEqual(el.x, 0)

        input.pressed(at(100, 100), which: Button.right)
        input.pressed(at(100, 100), which: Button.right)
        XCTAssertEqual(log.take(), ["mousedown", "contextmenu", "mouseup", "mousedown", "contextmenu"])

        // The menu is still open and the pointer leaves the view: the tooltip has to go.
        input.exited(at(250, 100), buttonHeld: false)
        XCTAssertEqual(log.take(), ["mouseup", "globalout"])
    }

    func testQuickClicks() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        let log = EventLog(zr)
        for count in 1...3 {
            var s = at(100, 100)
            s.clickCount = count
            input.pressed(s, which: Button.left)
            input.released(s, which: Button.left)
        }
        XCTAssertEqual(
            log.take().filter { $0.hasSuffix("click") }, ["click", "click", "dblclick", "click"]
        )
        XCTAssertEqual(log.raw("click")?.detail, 3)
        XCTAssertEqual(log.raw("click")?.which, 1)
        XCTAssertEqual(log.raw("click")?.button, 0)
    }

    func testOnlyTheLeftButtonClicks() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        let log = EventLog(zr)
        input.pressed(at(100, 100), which: Button.middle)
        input.released(at(100, 100), which: Button.middle)
        XCTAssertEqual(log.take(), ["mousedown", "mouseup"])
        XCTAssertEqual(log.raw("mousedown")?.button, 1)

        // Control-click is the context menu, also when the key goes up first.
        var s = at(100, 100)
        s.ctrl = true
        input.pressed(s, which: Button.left)
        input.released(at(100, 100), which: Button.left)
        XCTAssertEqual(log.take(), ["mousedown", "contextmenu", "mouseup"])
        XCTAssertEqual(log.raw("contextmenu")?.ctrlKey, true)
        input.pressed(at(100, 100), which: Button.left)
        input.released(at(100, 100), which: Button.left)
        XCTAssertEqual(log.take(), ["mousedown", "mouseup", "click"])
    }

    func testModifiersReachZrender() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        let log = EventLog(zr)
        var s = at(100, 100)
        s.shift = true; s.alt = true
        input.pressed(s, which: Button.left)
        XCTAssertEqual(log.raw("mousedown")?.shiftKey, true)
        XCTAssertEqual(log.raw("mousedown")?.altKey, true)
        XCTAssertEqual(log.raw("mousedown")?.ctrlKey, false)
        _ = input.wheel(s, dx: 0, dy: 1, precise: false)
        XCTAssertEqual(log.raw("mousewheel")?.shiftKey, true)
    }

    // MARK: Leaving the view

    func testGlobalOutIsSentOncePerExit() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        let log = EventLog(zr, moves: true)
        input.moved(at(100, 100), which: Button.none)
        input.exited(at(201, 100), buttonHeld: false)
        input.exited(at(201, 100), buttonHeld: false)
        XCTAssertEqual(log.take(), ["mousemove", "globalout"])
        input.moved(at(100, 100), which: Button.none)
        input.exited(at(201, 100), buttonHeld: false)
        XCTAssertEqual(log.take(), ["mousemove", "globalout"])
    }

    /// [DRAG_OUTSIDE] in Handler.ts.
    func testDragContinuesOutsideTheView() {
        let (input, zr, el) = makeScene(draggable: true)
        defer { zr.dispose() }
        let log = EventLog(zr)
        input.pressed(at(100, 100), which: Button.left)
        input.moved(at(150, 100), which: Button.left)
        input.moved(at(260, 100), which: Button.left)
        input.exited(at(260, 100), buttonHeld: true)
        XCTAssertEqual(log.take(), ["mousedown"], "no globalout while dragging")
        XCTAssertEqual(el.x, 160)
        input.released(at(270, 100), which: Button.left)
        XCTAssertEqual(log.take(), ["mouseup", "globalout"], "no click outside")
        input.exited(at(270, 100), buttonHeld: false)
        XCTAssertEqual(log.take(), [])
    }

    func testDragOutAndBackIsAnOrdinaryRelease() {
        let (input, zr, _) = makeScene(draggable: true)
        defer { zr.dispose() }
        let log = EventLog(zr)
        input.pressed(at(100, 100), which: Button.left)
        input.moved(at(260, 100), which: Button.left)
        input.moved(at(120, 100), which: Button.left)
        input.released(at(120, 100), which: Button.left)
        // zrender drops the click that ends a drag.
        XCTAssertEqual(log.take(), ["mousedown", "mouseup"])
        input.exited(at(260, 100), buttonHeld: false)
        XCTAssertEqual(log.take(), ["globalout"])
    }

    func testCoalescedMoveKeepsItsPlaceInTheSequence() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        input.coalescesMoves = true
        let log = EventLog(zr, moves: true)
        input.moved(at(60, 60), which: Button.none)
        input.moved(at(100, 100), which: Button.none)
        XCTAssertEqual(log.take(), [])
        input.flushPendingMove()
        input.flushPendingMove()
        XCTAssertEqual(log.take(), ["mousemove"])
        XCTAssertEqual(log.raw("mousemove")?.zrX, 100)
        input.moved(at(110, 100), which: Button.none)
        input.pressed(at(110, 100), which: Button.left)
        input.moved(at(111, 100), which: Button.left)
        input.released(at(111, 100), which: Button.left)
        input.moved(at(112, 100), which: Button.none)
        input.exited(at(201, 100), buttonHeld: false)
        XCTAssertEqual(
            log.take(), ["mousemove", "mousedown", "mousemove", "mouseup", "click", "mousemove", "globalout"]
        )
    }

    // MARK: Wheel and pinch

    func testWheelDeltaIsNormalizedLikeInABrowser() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        let log = EventLog(zr)
        func delta(_ dx: Double, _ dy: Double, precise: Bool) -> Double? {
            _ = input.wheel(at(100, 100), dx: dx, dy: dy, precise: precise)
            return log.take().isEmpty ? nil : log.last["mousewheel"]?.wheelDelta
        }
        XCTAssertEqual(delta(0, 4, precise: true), 0.1)
        XCTAssertEqual(delta(0, -40, precise: true), -1)
        XCTAssertEqual(delta(0, 1, precise: false), 1)
        XCTAssertEqual(delta(8, 0, precise: true), 0.2, "horizontal")
        XCTAssertEqual(delta(8, -4, precise: true), -0.1, "vertical first")
        XCTAssertNil(delta(0, 0, precise: true), "begin and end of a gesture")

        _ = input.wheel(at(100, 100), dx: 8, dy: -4, precise: true)
        XCTAssertEqual(log.raw("mousewheel")?.deltaX, -8)
        XCTAssertEqual(log.raw("mousewheel")?.deltaY, 4)
        XCTAssertEqual(log.raw("mousewheel")?.wheelDelta, -12)
    }

    func testWheelReportsWhetherItWasUsed() {
        let (input, zr, el) = makeScene()
        defer { zr.dispose() }
        XCTAssertFalse(input.wheel(at(100, 100), dx: 0, dy: 1, precise: false))
        el.on("mousewheel", { _, args in (args.first as? ElementEvent)?.stop?(); return nil })
        XCTAssertTrue(input.wheel(at(100, 100), dx: 0, dy: 1, precise: false))
        XCTAssertFalse(input.wheel(at(10, 10), dx: 0, dy: 1, precise: false))
    }

    func testPinchWithoutChangeIsNotSent() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        let log = EventLog(zr)
        input.pinched(at(100, 100), scale: 1)
        XCTAssertEqual(log.take(), [])
        input.pinched(at(100, 90), scale: 1.05)
        XCTAssertEqual(log.take(), ["pinch"])
        XCTAssertEqual(log.last["pinch"]?.pinchScale, 1.05)
        XCTAssertEqual(log.last["pinch"]?.pinchX, 100)
        XCTAssertEqual(log.last["pinch"]?.pinchY, 90)
    }

    // MARK: Touch

    private final class Finger {
        func sample(_ x: Double, _ y: Double) -> PointerInput.TouchSample {
            return .init(id: ObjectIdentifier(self).hashValue, x: x, y: y)
        }
    }

    func testTapIsAClick() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        let log = EventLog(zr, moves: true)
        let finger = Finger()
        for count in 1...2 {
            var s = at(0, 0)
            s.clickCount = count
            input.touches(.began, [finger.sample(100, 100)], s)
            input.touches(.ended, [finger.sample(100, 100)], s)
        }
        XCTAssertEqual(log.take(), [
            "mousemove", "mousedown", "mouseup", "click", "mousemove", "mousedown", "mouseup", "click", "dblclick"
        ])
        XCTAssertEqual(log.raw("click")?.zrByTouch, true)

        input.touches(.began, [finger.sample(100, 100)], at(0, 0))
        input.touches(.cancelled, [finger.sample(100, 100)], at(0, 0))
        XCTAssertEqual(log.take(), ["mousemove", "mousedown", "mouseup"])
    }

    func testFirstFingerDrivesThePointer() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        let log = EventLog(zr, moves: true)
        let first = Finger(), second = Finger()
        input.touches(.began, [first.sample(100, 100)], at(0, 0))
        input.touches(.began, [second.sample(20, 20)], at(0, 0))
        input.touches(.moved, [second.sample(10, 10)], at(0, 0))
        XCTAssertEqual(log.raw("mousemove")?.zrX, 100)
        XCTAssertEqual(log.raw("mousemove")?.targetTouches?.map { $0.clientX }, [100, 10])
        input.touches(.moved, [first.sample(110, 100), second.sample(5, 5)], at(0, 0))
        XCTAssertEqual(log.raw("mousemove")?.zrX, 110)
        input.touches(.ended, [first.sample(110, 100)], at(0, 0))
        XCTAssertEqual(log.raw("mouseup")?.zrX, 110)
        input.touches(.moved, [second.sample(6, 6)], at(0, 0))
        XCTAssertEqual(log.raw("mousemove")?.zrX, 6)
    }

    /// The platform's recognizer reports the pinch, so the two fingers must not do it again.
    func testTwoFingersAloneSendNoPinch() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        let log = EventLog(zr)
        let first = Finger(), second = Finger()
        input.touches(.began, [first.sample(90, 100), second.sample(110, 100)], at(0, 0))
        input.touches(.moved, [first.sample(80, 100), second.sample(120, 100)], at(0, 0))
        input.touches(.moved, [first.sample(70, 100), second.sample(130, 100)], at(0, 0))
        input.touches(.ended, [first.sample(70, 100), second.sample(130, 100)], at(0, 0))
        XCTAssertFalse(log.take().contains("pinch"))
    }

    /// A hovering pointer, whose moves are collected until the next frame, presses as a touch.
    func testAWaitingMoveIsSentBeforeATouch() {
        let (input, zr, el) = makeScene(draggable: true)
        defer { zr.dispose() }
        input.coalescesMoves = true
        let log = EventLog(zr, moves: true)
        let pointer = Finger()
        input.moved(at(80, 80), which: Button.none)
        input.touches(.began, [pointer.sample(100, 100)], at(0, 0))
        input.flushPendingMove()   // the next frame
        input.touches(.ended, [pointer.sample(100, 100)], at(0, 0))
        XCTAssertEqual(log.take(), ["mousemove", "mousemove", "mousedown", "mouseup", "click"])
        XCTAssertEqual([el.x, el.y], [0, 0], "the press did not move")

        input.moved(at(80, 80), which: Button.none)
        input.pinched(at(100, 100), scale: 1.1)
        input.flushPendingMove()
        XCTAssertEqual(log.take(), ["mousemove", "pinch"])
    }

    func testSecondaryButtonOfAnIndirectPointer() {
        let (input, zr, _) = makeScene()
        defer { zr.dispose() }
        let log = EventLog(zr)
        let pointer = Finger()
        input.touches(.began, [pointer.sample(100, 100)], at(0, 0), which: Button.right)
        input.touches(.ended, [pointer.sample(100, 100)], at(0, 0), which: Button.right)
        XCTAssertEqual(log.take(), ["mousedown", "contextmenu", "mouseup"])
        XCTAssertEqual(log.raw("contextmenu")?.which, 3)
    }
}
