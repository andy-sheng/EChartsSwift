// Gestures over a coordinate system with an inside dataZoom. The expected windows are the ones of echarts.js for
// the same option, chart size and events.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class InsideZoomViewTests: XCTestCase {

    private typealias Option = [String: Any]

    private enum Key { case shift, ctrl, alt }

    private static let names = (0..<10).map { "c\($0)" }
    private static let data = [5.0, 9, 7, 12, 6, 8, 4, 11, 3, 10]

    private func inside(_ option: Option = [:], full: Bool = false) -> Option {
        let window: Option = full ? [:] : ["start": 20.0, "end": 60.0]
        return ["type": "inside"].merging(window) { $1 }.merging(option) { $1 }
    }

    private func cartesian(_ dataZoom: [Option], xAxis: Option = [:]) -> Option {
        return [
            "grid": ["left": 50.0, "top": 20.0, "width": 300.0, "height": 200.0] as Option,
            "dataZoom": dataZoom,
            "xAxis": (["type": "category", "data": Self.names] as Option).merging(xAxis) { $1 }, "yAxis": Option(),
            "series": [["type": "bar", "data": Self.data] as Option]
        ]
    }

    private func makeView(_ option: Option) -> EChartsView {
        let view = EChartsView(width: 400, height: 300)
        var option = option
        option["animation"] = false
        view.setOption(option)
        _ = view.zr.storage.getDisplayList(true)
        return view
    }

    private func event(_ type: String, _ x: Double, _ y: Double, _ key: Key?) -> ZRRawEvent {
        let raw = ZRRawEvent()
        raw.type = type
        raw.zrX = x
        raw.zrY = y
        raw.which = 1
        raw.shiftKey = key == .shift
        raw.ctrlKey = key == .ctrl
        raw.altKey = key == .alt
        return raw
    }

    private func wheel(_ view: EChartsView, _ x: Double, _ y: Double, _ delta: Double, _ key: Key? = nil) {
        let raw = event("mousewheel", x, y, key)
        raw.zrDelta = delta
        view.zr.handler.mousewheel(raw)
        waitForThrottle()
    }

    private func drag(_ view: EChartsView, _ from: [Double], _ to: [Double], _ key: Key? = nil) {
        view.zr.handler.mousemove(event("mousemove", from[0], from[1], key))
        view.zr.handler.mousedown(event("mousedown", from[0], from[1], key))
        view.zr.handler.mousemove(event("mousemove", to[0], to[1], key))
        view.zr.handler.mouseup(event("mouseup", to[0], to[1], key))
        waitForThrottle()
    }

    private func pinch(_ view: EChartsView, _ x: Double, _ y: Double, _ scale: Double) {
        let raw = event("pinch", x, y, nil)
        raw.gestureEvent = "pinch"
        raw.pinchX = x
        raw.pinchY = y
        raw.pinchScale = scale
        view.zr.handler.dispatchToElement(HoveredResult(), .pinch, raw)
        waitForThrottle()
    }

    /// Longer than the default `throttle`.
    private func waitForThrottle() {
        RunLoop.main.run(until: Date().addingTimeInterval(0.15))
    }

    private func assertWindows(
        _ view: EChartsView, _ expected: [[Double]], _ message: String = "", line: UInt = #line
    ) {
        var windows: [[Double]] = []
        view.ec.getModel()!.eachComponent("dataZoom") { model, _ in
            windows.append((model as! DataZoomModel).getPercentRange() ?? [])
        }
        XCTAssertEqual(windows.count, expected.count, message, line: line)
        for (window, expected) in zip(windows, expected) {
            XCTAssertEqual(window.count, 2, message, line: line)
            for (value, expected) in zip(window, expected) {
                XCTAssertEqual(value, expected, accuracy: 1e-3, "\(message) \(windows)", line: line)
            }
        }
    }

    func testWheel() {
        let cases: [(String, [Option], Double, Double, Double, [[Double]])] = [
            ("in", [inside(full: true)], 125, 100, 1, [[2.2727, 93.1818]]),
            ("a mouse wheel", [inside(full: true)], 125, 100, 4, [[7.1429, 78.5714]]),
            ("out", [inside()], 125, 100, -2, [[18, 66]]),
            ("outside of the grid", [inside(full: true)], 20, 100, 1, [[0, 100]]),
            ("of the y axis", [inside(["yAxisIndex": 0.0], full: true)], 125, 70, 1, [[6.8182, 97.7273]]),
            ("of both axes", [inside(["xAxisIndex": 0.0], full: true), inside(["yAxisIndex": 0.0], full: true)],
             125, 70, 1, [[2.2727, 93.1818], [6.8182, 97.7273]]),
            ("minSpan", [inside(["minSpan": 95.0], full: true)], 125, 70, 4, [[5, 100]]),
            ("disabled", [inside(["disabled": true])], 125, 70, 1, [[20, 60]]),
            ("zoomLock", [inside(["zoomLock": true])], 125, 70, 1, [[20, 60]]),
            ("moveOnMouseWheel", [inside(["zoomOnMouseWheel": false, "moveOnMouseWheel": true])], 125, 70, 1,
             [[18, 58]]),
            ("zooms and moves", [inside(["moveOnMouseWheel": true])], 125, 70, 1, [[19.0909, 55.4545]])
        ]
        for (name, dataZoom, x, y, delta, expected) in cases {
            let view = makeView(cartesian(dataZoom))
            wheel(view, x, y, delta)
            assertWindows(view, expected, name)
        }
    }

    func testDrag() {
        let cases: [(String, Option, Option, [Double])] = [
            ("pan", [:], [:], [24, 64]),
            ("inverse", [:], ["inverse": true], [16, 56]),
            ("zoomLock", ["zoomLock": true], [:], [24, 64]),
            ("moveOnMouseMove", ["moveOnMouseMove": false], [:], [20, 60]),
            ("disabled", ["disabled": true], [:], [20, 60])
        ]
        for (name, dataZoom, xAxis, expected) in cases {
            let view = makeView(cartesian([inside(dataZoom)], xAxis: xAxis))
            drag(view, [200, 100], [170, 100])
            assertWindows(view, [expected], name)
        }
        let view = makeView(cartesian([inside()]))
        drag(view, [20, 100], [170, 100])
        assertWindows(view, [[20, 60]], "from outside of the grid")
    }

    func testModifierKeys() {
        let zoom: Option = ["zoomOnMouseWheel": "ctrl", "moveOnMouseWheel": "shift", "moveOnMouseMove": "alt"]
        for (key, delta, expected) in [
            (nil, 1.0, [20.0, 60.0]), (Key.alt, 1, [20, 60]), (.ctrl, 1, [20.9091, 57.2727]), (.shift, -4, [36, 76])
        ] {
            let view = makeView(cartesian([inside(zoom)]))
            wheel(view, 125, 70, delta, key)
            assertWindows(view, [expected], "\(String(describing: key))")
        }
        for (key, expected) in [(nil, [20.0, 60.0]), (Key.ctrl, [20, 60]), (.alt, [24, 64])] {
            let view = makeView(cartesian([inside(zoom)]))
            drag(view, [200, 100], [170, 100], key)
            assertWindows(view, [expected], "\(String(describing: key))")
        }
    }

    func testPinch() {
        let view = makeView(cartesian([inside()]))
        pinch(view, 125, 100, 1.5)
        assertWindows(view, [[20.9091, 57.2727]])
        pinch(view, 125, 100, 0.5)
        assertWindows(view, [[20, 60]])

        let locked = makeView(cartesian([inside(["zoomLock": true])]))
        pinch(locked, 125, 100, 1.5)
        assertWindows(locked, [[20, 60]])
    }

    func testSingleAxis() {
        let option: Option = [
            "dataZoom": [inside()], "singleAxis": ["type": "value", "min": 0.0, "max": 10.0] as Option,
            "series": [["type": "scatter", "coordinateSystem": "singleAxis", "data": [1.0, 5.0, 9.0]] as Option]
        ]
        var view = makeView(option)
        wheel(view, 125, 100, 1)
        assertWindows(view, [[21.0606, 57.4242]])
        view = makeView(option)
        drag(view, [200, 100], [170, 100])
        assertWindows(view, [[23.3333, 63.3333]])
    }

    func testPolar() {
        func option(_ axis: String) -> Option {
            return [
                "dataZoom": [inside([axis: 0.0])], "polar": Option(), "radiusAxis": Option(),
                "angleAxis": ["type": "category", "data": Self.names] as Option,
                "series": [["type": "bar", "coordinateSystem": "polar", "data": Self.data] as Option]
            ]
        }
        var view = makeView(option("angleAxisIndex"))
        wheel(view, 230, 100, 1)
        assertWindows(view, [[20.3128, 56.6764]])
        view = makeView(option("angleAxisIndex"))
        drag(view, [230, 100], [250, 130])
        assertWindows(view, [[15.8628, 55.8628]])
        view = makeView(option("radiusAxisIndex"))
        wheel(view, 230, 100, 1)
        assertWindows(view, [[21.767, 58.1306]])
        view = makeView(option("radiusAxisIndex"))
        drag(view, [230, 100], [250, 80])
        assertWindows(view, [[10.7621, 50.7621]])
    }

    /// One gesture over a coordinate system is one action for all the inside dataZooms of it.
    func testTwoDataZoomsOfOneCoordinateSystem() {
        let view = makeView([
            "grid": [["left": 50.0, "top": 10.0, "width": 300.0, "height": 100.0] as Option,
                     ["left": 50.0, "top": 160.0, "width": 300.0, "height": 100.0] as Option],
            "dataZoom": [inside(["xAxisIndex": [0.0, 1.0]], full: true),
                         inside(["xAxisIndex": 1.0, "zoomLock": true], full: true)],
            "xAxis": [["type": "category", "data": Self.names] as Option,
                      ["type": "category", "data": Self.names, "gridIndex": 1.0] as Option],
            "yAxis": [Option(), ["gridIndex": 1.0] as Option],
            "series": [["type": "bar", "data": Self.data] as Option,
                       ["type": "bar", "data": Self.data, "xAxisIndex": 1.0, "yAxisIndex": 1.0] as Option]
        ])
        var actions = 0
        view.on("datazoom") { _ in actions += 1 }
        wheel(view, 125, 200, 1)
        XCTAssertEqual(actions, 1)
        assertWindows(view, [[2.2727, 93.1818], [2.2727, 93.1818]])
        wheel(view, 125, 130, 1)
        XCTAssertEqual(actions, 1, "between the grids")
    }

    func testAnOptionThatRemovesOrDisablesTheDataZoom() {
        let view = makeView(cartesian([inside()]))
        view.setOption(["dataZoom": [["disabled": true] as Option]])
        wheel(view, 125, 100, 1)
        assertWindows(view, [[20, 60]])
        view.setOption(["dataZoom": [["disabled": false] as Option]])
        wheel(view, 125, 100, 1)
        assertWindows(view, [[20.9091, 57.2727]])
        var actions = 0
        view.on("datazoom") { _ in actions += 1 }
        view.setOption(cartesian([]), notMerge: true)
        wheel(view, 125, 100, 1)
        drag(view, [200, 100], [170, 100])
        XCTAssertEqual(actions, 0)
    }

    func testTheCursorShowsThatTheChartCanBeDragged() {
        var cursors: [String] = []
        let view = EChartsView(width: 400, height: 300, proxy: CursorProxy { cursors.append($0) })
        view.setOption(cartesian([inside()]).merging(["animation": false]) { $1 })
        for (type, x) in [("mousemove", 300.0), ("mousedown", 300), ("mousemove", 290), ("mouseup", 290)] {
            view._injectPointerForTest(type: type, zrX: x, zrY: 30)
        }
        XCTAssertTrue(cursors.contains("grab"), "\(cursors)")
        XCTAssertTrue(cursors.contains("grabbing"), "\(cursors)")
    }
}

private final class CursorProxy: HandlerProxyInterface {

    private let eventful = Eventful()
    private let onCursor: (String) -> Void
    weak var handler: Handler?

    init(_ onCursor: @escaping (String) -> Void) { self.onCursor = onCursor }

    func dispose() {}
    func setCursor(_ cursorStyle: String?) { onCursor(cursorStyle ?? "default") }
    func on(_ event: String, _ handler: @escaping EventCallback, _ context: AnyObject?) -> Eventful {
        return eventful.on(event, handler, context)
    }
}
