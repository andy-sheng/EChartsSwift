#if canImport(AppKit) && !canImport(UIKit)
import AppKit
import XCTest
import ZRenderKit
@testable import EChartsApple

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

/// The same through a real view and real `NSEvent`s.
final class AppKitInputTests: XCTestCase {

    private var window: NSWindow!
    private var view: ZRenderView!

    override func setUp() {
        super.setUp()
        _ = NSApplication.shared
        window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 300, height: 300), styleMask: [.borderless],
            backing: .buffered, defer: false
        )
        window.isReleasedWhenClosed = false
        view = ZRenderView(frame: NSRect(x: 0, y: 0, width: 300, height: 300), dpr: 1)
        window.contentView = view
        view.layout()
    }

    override func tearDown() {
        view = nil
        window = nil
        super.tearDown()
    }

    private func event(
        _ type: NSEvent.EventType, _ x: Double, _ y: Double, clicks: Int = 1, _ flags: NSEvent.ModifierFlags = []
    ) throws -> NSEvent {
        return try XCTUnwrap(NSEvent.mouseEvent(
            with: type, location: NSPoint(x: x, y: 300 - y), modifierFlags: flags, timestamp: 0,
            windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: clicks, pressure: 1
        ))
    }

    func testRightClickThenHoverDoesNotDrag() throws {
        let el = rect(50, 50, 100, 100, fill: "#f00")
        el.draggable = .true
        view.zr.add(el)
        let log = EventLog(view.zr)
        view.rightMouseDown(with: try event(.rightMouseDown, 100, 100))
        view.rightMouseUp(with: try event(.rightMouseUp, 100, 100))
        view.mouseMoved(with: try event(.mouseMoved, 160, 170))
        view.input?.pointer.flushPendingMove()
        XCTAssertEqual(el.x, 0)
        XCTAssertFalse(el.dragging)
        XCTAssertEqual(log.take(), ["mousedown", "contextmenu", "mouseup"])
        XCTAssertEqual(log.raw("contextmenu")?.which, 3)
        XCTAssertEqual(log.raw("contextmenu")?.zrY, 100)
    }

    func testClicksAndModifiers() throws {
        let log = EventLog(view.zr)
        for clicks in 1...3 {
            view.mouseDown(with: try event(.leftMouseDown, 10, 10, clicks: clicks, [.shift, .option]))
            view.mouseUp(with: try event(.leftMouseUp, 10, 10, clicks: clicks, [.shift, .option]))
        }
        XCTAssertEqual(log.take().filter { $0.hasSuffix("click") }, ["click", "click", "dblclick", "click"])
        XCTAssertEqual(log.raw("mousedown")?.shiftKey, true)
        XCTAssertEqual(log.raw("mousedown")?.altKey, true)
        XCTAssertEqual(log.raw("mousedown")?.ctrlKey, false)
    }

    func testScrollWheelUnits() throws {
        let log = EventLog(view.zr)
        func scroll(_ units: CGScrollEventUnit, vertical: Int32, horizontal: Int32) throws -> Double? {
            let event = try XCTUnwrap(CGEvent(
                scrollWheelEvent2Source: nil, units: units, wheelCount: 2,
                wheel1: vertical, wheel2: horizontal, wheel3: 0
            ))
            view.scrollWheel(with: try XCTUnwrap(NSEvent(cgEvent: event)))
            return log.last["mousewheel"]?.wheelDelta
        }
        XCTAssertEqual(try scroll(.pixel, vertical: 4, horizontal: 0) ?? 0, 0.1, accuracy: 1e-9)
        XCTAssertEqual(try scroll(.pixel, vertical: -40, horizontal: 0) ?? 0, -1, accuracy: 1e-9)
        XCTAssertEqual(try scroll(.pixel, vertical: 0, horizontal: 8) ?? 0, 0.2, accuracy: 1e-9)
        XCTAssertEqual(try scroll(.line, vertical: 1, horizontal: 0) ?? 0, 1, accuracy: 1e-9)
    }

    /// `magnification` is cumulative; what zrender gets has to multiply up to the pinch.
    func testMagnificationStepsMultiplyUpToThePinch() throws {
        final class Recognizer: NSMagnificationGestureRecognizer {
            var testState = NSGestureRecognizer.State.changed
            override var state: NSGestureRecognizer.State {
                get { testState }
                set { testState = newValue }
            }
        }
        XCTAssertEqual(view.gestureRecognizers.filter { $0 is NSMagnificationGestureRecognizer }.count, 1)
        let input = try XCTUnwrap(view.input)
        let log = EventLog(view.zr)
        var product = 1.0
        _ = view.zr.on("pinch", { _, args in
            product *= (args.first as? ElementEvent)?.pinchScale ?? 0
            return nil
        })
        let recognizer = Recognizer()
        view.addGestureRecognizer(recognizer)
        // Pinching from 1 to 1.3 and back to 1. AppKit adds each step to the current value.
        var scale = 1.0
        for (i, target) in [1.1, 1.2, 1.3, 1.1, 1.0].enumerated() {
            recognizer.testState = i == 0 ? .began : .changed
            recognizer.magnification += CGFloat(target / scale - 1)
            scale = target
            input.magnificationChanged(recognizer)
            XCTAssertEqual(product, target, accuracy: 1e-6)
        }
        recognizer.testState = .ended
        input.magnificationChanged(recognizer)
        XCTAssertEqual(log.take().count, 5)
        XCTAssertEqual(product, 1, accuracy: 1e-6)
    }

    func testAViewThatIsNotFlippedDeliversTheSameCoordinates() throws {
        final class PlainView: NSView {}
        let plain = PlainView(frame: NSRect(x: 0, y: 0, width: 300, height: 300))
        window.contentView = plain
        let input = NativeInputAdapter(view: plain, proxy: view.proxy)
        let log = EventLog(view.zr)
        input.mouseDown(with: try event(.leftMouseDown, 20, 30))
        XCTAssertEqual(log.raw("mousedown")?.zrX, 20)
        XCTAssertEqual(log.raw("mousedown")?.zrY, 30)
    }

    func testLayoutWithoutASizeChangeKeepsThePainter() throws {
        let painter = try XCTUnwrap(view.painter as? CALayerPainter)
        view.frame.size = CGSize(width: 120, height: 80)
        view.layout()
        XCTAssertEqual(painter.surfaceSize, CGSize(width: 120, height: 80))
        view.zr.flush()
        let contents = painter.rootLayer.contents as AnyObject
        view.layout()
        view.zr.flush()
        XCTAssertTrue(contents === (painter.rootLayer.contents as AnyObject), "nothing changed, nothing repainted")
    }

    func testViewIsReleased() {
        weak var released: ZRenderView?
        weak var zr: ZRender?
        autoreleasepool {
            let temporary = ZRenderView(frame: NSRect(x: 0, y: 0, width: 50, height: 50), dpr: 1)
            temporary.zr.add(rect(0, 0, 10, 10, fill: "#f00"))
            temporary.layout()
            released = temporary
            zr = temporary.zr
        }
        XCTAssertNil(released)
        XCTAssertNil(zr)
    }
}
#endif
