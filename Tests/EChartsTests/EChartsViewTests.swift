// The view of a chart in a window, with the events of AppKit.

#if os(macOS)
import AppKit
@testable import ECharts
import XCTest

final class EChartsViewTests: CoreTestCase {

    private final class ScaledWindow: NSWindow {
        var scale: CGFloat = 1
        override var backingScaleFactor: CGFloat { return scale }
    }

    private let frame = CGRect(x: 0, y: 0, width: 400, height: 300)
    private var window: ScaledWindow!

    override func setUp() {
        super.setUp()
        _ = NSApplication.shared
        window = ScaledWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
    }

    override func tearDown() {
        window = nil
        super.tearDown()
    }

    private func bars(animation: Bool = false) -> [String: Any] {
        return [
            "animation": animation, "animationDuration": 100, "animationDurationUpdate": 100, "grid": ["top": 0, "bottom": 0],
            "xAxis": ["type": "category", "data": ["a", "b", "c"]], "yAxis": [:] as [String: Any],
            "series": [["type": "bar", "data": [1, 2, 3]]]
        ]
    }

    /// A view that fills the window
    private func makeView(_ option: [String: Any]? = nil) throws -> (EChartsView, EChartsChart) {
        let view = EChartsView(frame: frame)
        window.contentView = view
        let chart = try XCTUnwrap(view.chart)
        chart.setOption(option ?? bars())
        XCTAssertTrue(spin { !chart.wantsFrames })
        return (view, chart)
    }

    private func event(
        _ type: NSEvent.EventType, _ x: Double, _ y: Double, clicks: Int = 1, _ flags: NSEvent.ModifierFlags = []
    ) throws -> NSEvent {
        return try XCTUnwrap(NSEvent.mouseEvent(
            with: type, location: NSPoint(x: x, y: 300 - y), modifierFlags: flags, timestamp: 0,
            windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: clicks, pressure: 1
        ))
    }

    /// Turns the run loop until something is true.
    private func spin(_ seconds: Double = 5, until done: () -> Bool) -> Bool {
        let end = Date(timeIntervalSinceNow: seconds)
        while !done(), Date() < end { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.005)) }
        return done()
    }

    // MARK: Input

    func testHoverAndClickReachTheChart() throws {
        let (view, chart) = try makeView()
        var log: [String] = []
        for name in ["mouseover", "click", "mouseout"] {
            chart.on(name) { log.append("\(name) \($0["name"] ?? "-") \($0["dataIndex"] ?? "-")") }
        }
        view.mouseMoved(with: try event(.mouseMoved, 200, 250))
        XCTAssertTrue(spin { !log.isEmpty })
        view.mouseDown(with: try event(.leftMouseDown, 200, 250))
        view.mouseUp(with: try event(.leftMouseUp, 200, 250))
        view.mouseExited(with: try event(.mouseMoved, 400, 250))
        XCTAssertTrue(spin { log.count == 3 })
        XCTAssertEqual(log, ["mouseover b 1", "click b 1", "mouseout b 1"])
        XCTAssertTrue(spin { !chart.wantsFrames })
    }

    func testTheRightButtonIsNotAClick() throws {
        let (view, chart) = try makeView()
        var log: [String] = []
        for name in ["mousedown", "contextmenu", "mouseup", "click"] {
            chart.zr.on(name) { log.append("\(name) \($0["which"] ?? "-")") }
        }
        view.rightMouseDown(with: try event(.rightMouseDown, 200, 200))
        view.rightMouseUp(with: try event(.rightMouseUp, 200, 200))
        XCTAssertEqual(log, ["mousedown 3", "contextmenu 3", "mouseup 3"])
    }

    func testClicksAndModifiers() throws {
        let (view, chart) = try makeView()
        var log: [String] = []
        var down: [String: Any] = [:]
        for name in ["click", "dblclick"] { chart.zr.on(name) { _ in log.append(name) } }
        chart.zr.on("mousedown") { down = $0["event"] as? [String: Any] ?? [:] }
        for clicks in 1...3 {
            view.mouseDown(with: try event(.leftMouseDown, 10, 10, clicks: clicks, [.shift, .option]))
            view.mouseUp(with: try event(.leftMouseUp, 10, 10, clicks: clicks, [.shift, .option]))
        }
        XCTAssertEqual(log, ["click", "click", "dblclick", "click"])
        XCTAssertEqual(down["shiftKey"] as? Bool, true)
        XCTAssertEqual(down["altKey"] as? Bool, true)
        XCTAssertEqual(down["ctrlKey"] as? Bool, false)
    }

    func testScrollWheelUnits() throws {
        let (view, chart) = try makeView()
        var delta: Double?
        chart.zr.on("mousewheel") { delta = $0["wheelDelta"] as? Double }
        func scroll(_ units: CGScrollEventUnit, vertical: Int32, horizontal: Int32) throws -> Double {
            let event = try XCTUnwrap(CGEvent(
                scrollWheelEvent2Source: nil, units: units, wheelCount: 2,
                wheel1: vertical, wheel2: horizontal, wheel3: 0
            ))
            view.scrollWheel(with: try XCTUnwrap(NSEvent(cgEvent: event)))
            return try XCTUnwrap(delta)
        }
        XCTAssertEqual(try scroll(.pixel, vertical: 4, horizontal: 0), 0.1, accuracy: 1e-9)
        XCTAssertEqual(try scroll(.pixel, vertical: -40, horizontal: 0), -1, accuracy: 1e-9)
        XCTAssertEqual(try scroll(.pixel, vertical: 0, horizontal: 8), 0.2, accuracy: 1e-9)
        XCTAssertEqual(try scroll(.line, vertical: 1, horizontal: 0), 1, accuracy: 1e-9)
    }

    /// `magnification` is cumulative; what the chart gets has to multiply up to the pinch.
    func testMagnificationStepsMultiplyUpToThePinch() throws {
        final class Recognizer: NSMagnificationGestureRecognizer {
            var testState = NSGestureRecognizer.State.changed
            override var state: NSGestureRecognizer.State {
                get { testState }
                set { testState = newValue }
            }
        }
        let (view, chart) = try makeView()
        let own = view.gestureRecognizers.compactMap { $0 as? NSMagnificationGestureRecognizer }
        XCTAssertEqual(own.count, 1)
        let action = try XCTUnwrap(own.first?.action)
        var steps: [Double] = []
        chart.zr.on("pinch") { steps.append($0["pinchScale"] as? Double ?? 0) }
        let recognizer = Recognizer()
        view.addGestureRecognizer(recognizer)
        // Pinching from 1 to 1.3 and back to 1. AppKit adds each step to the current value.
        var scale = 1.0
        for (i, target) in [1.1, 1.2, 1.3, 1.1, 1.0].enumerated() {
            recognizer.testState = i == 0 ? .began : .changed
            recognizer.magnification += CGFloat(target / scale - 1)
            scale = target
            _ = view.perform(action, with: recognizer)
            XCTAssertEqual(steps.reduce(1, *), target, accuracy: 1e-6)
        }
        recognizer.testState = .ended
        _ = view.perform(action, with: recognizer)
        XCTAssertEqual(steps.count, 5)
    }

    // MARK: Frames

    func testInputWakesTheClock() throws {
        let (view, chart) = try makeView()
        var moves = 0
        chart.zr.on("mousemove") { _ in moves += 1 }
        for x in [198.0, 199, 200] { view.mouseMoved(with: try event(.mouseMoved, x, 200)) }
        XCTAssertEqual(moves, 0)
        XCTAssertTrue(chart.wantsFrames)
        XCTAssertTrue(spin { moves > 0 })
        XCTAssertEqual(moves, 1, "one move per frame")
        XCTAssertTrue(spin { !chart.wantsFrames })
    }

    func testNoFramesOutsideTheWindow() throws {
        let view = EChartsView(frame: frame)
        let chart = try XCTUnwrap(view.chart)
        chart.setOption(bars(animation: true))
        XCTAssertTrue(chart.wantsFrames, "a view that was never in a window can still be animated")
        let content = try XCTUnwrap(window.contentView)
        content.addSubview(view)
        XCTAssertTrue(chart.wantsFrames)
        view.removeFromSuperview()
        XCTAssertFalse(chart.wantsFrames)
        chart.setOption(["series": [["type": "bar", "data": [3, 2, 1]]]])
        XCTAssertFalse(chart.wantsFrames)
        content.addSubview(view)
        XCTAssertTrue(chart.wantsFrames)
        view.isHidden = true
        XCTAssertTrue(spin { !chart.wantsFrames }, "a hidden view finishes its animation")
    }

    // MARK: Size

    func testTheChartFollowsTheSizeOfItsView() throws {
        let (view, chart) = try makeView()
        view.frame.size = CGSize(width: 120, height: 80)
        view.layout()
        XCTAssertEqual([chart.width, chart.height], [120, 80])
        XCTAssertTrue(spin { !chart.wantsFrames })
        let contents = view.layer?.contents as AnyObject
        view.layout()
        XCTAssertFalse(chart.wantsFrames)
        XCTAssertTrue(contents === (view.layer?.contents as AnyObject), "nothing changed, nothing repainted")
        view.frame.size = CGSize(width: 0, height: 80)
        view.layout()
        XCTAssertEqual([chart.width, chart.height], [120, 80], "a collapsed view keeps its chart")
    }

    func testTheScaleIsThatOfTheScreen() throws {
        window.scale = 3
        let (view, chart) = try makeView()
        XCTAssertEqual(chart.devicePixelRatio, 3)
        XCTAssertEqual((view.layer?.contents).map { ($0 as! CGImage).width }, 1200)
        window.scale = 1
        view.viewDidChangeBackingProperties()
        XCTAssertEqual(chart.devicePixelRatio, 1, "the window is on another screen")
        view.devicePixelRatio = 5
        window.scale = 2
        view.viewDidChangeBackingProperties()
        XCTAssertEqual(chart.devicePixelRatio, 5, "a given one stays")
    }

    // MARK: Lifetime

    func testAnEventHandlerMayDisposeTheView() throws {
        let (view, chart) = try makeView()
        chart.on("click") { [unowned view] _ in view.dispose() }
        view.mouseDown(with: try event(.leftMouseDown, 200, 250))
        view.mouseUp(with: try event(.leftMouseUp, 200, 250))
        XCTAssertNil(view.chart)
        XCTAssertTrue(chart.isDisposed)
        // The view is still in the window, and gets its events.
        view.mouseMoved(with: try event(.mouseMoved, 200, 200))
        view.mouseDown(with: try event(.leftMouseDown, 200, 200))
        view.frame.size = CGSize(width: 100, height: 100)
        view.layout()
        view.dispose()
    }

    func testTheViewIsReleasedWithItsChart() throws {
        weak var released: EChartsView?
        weak var chart: EChartsChart?
        try autoreleasepool {
            let view = EChartsView(frame: frame)
            let owned = try XCTUnwrap(view.chart)
            var option = bars(animation: true)
            option["tooltip"] = ["trigger": "axis"]
            option["toolbox"] = ["feature": ["saveAsImage": [:] as [String: Any], "dataView": [:] as [String: Any]]]
            option["series"] = [["type": "bar", "data": [1, 2, 3]], ["type": "effectScatter", "data": [1, 2, 3]]]
            owned.setOption(option)
            owned.on("click") { _ in }
            _ = spin(0.05) { false }
            XCTAssertTrue(owned.wantsFrames, "the clock runs")
            released = view
            chart = owned
        }
        XCTAssertNil(released)
        XCTAssertNil(chart)
    }
}
#endif
