// When a highlight, a selection or the pointer changes the elements: in the next frame of a chart whose
// frames somebody draws, as in echarts.js, and at once for a chart without frames.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class StateTimingTests: XCTestCase {

    private let option: [String: Any] = [
        "xAxis": ["type": "category", "data": ["a", "b", "c"]] as [String: Any], "yAxis": [String: Any](),
        "series": [["type": "bar", "selectedMode": "multiple", "data": [1.0, 2.0, 3.0]] as [String: Any]]
    ]

    private func dispatch(_ view: EChartsView, _ type: String) {
        var payload = Payload(type: type)
        payload.other = ["seriesIndex": 0, "dataIndex": 1]
        view.dispatchAction(payload)
    }

    private func bar(_ view: EChartsView) throws -> Element {
        try XCTUnwrap(view.ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(1))
    }

    func testALiveChartChangesInTheNextFrame() throws {
        let view = EChartsView(width: 400, height: 300)
        defer { view.dispose() }
        view.zr.animation.onStartLoop = {}
        view.setOption(option)
        view.zr.animation.update()
        let bar = try self.bar(view)

        for (action, states) in [("highlight", ["emphasis"]), ("select", ["emphasis", "select"]), ("downplay", ["select"])] {
            let before = bar.currentStates
            dispatch(view, action)
            XCTAssertEqual(bar.currentStates, before, action)
            view.zr.animation.update()
            XCTAssertEqual(bar.currentStates.sorted(), states, action)
        }
    }

    /// The element does not start to fade in and out again.
    func testAHighlightThatIsTakenBackInTheSameFrame() throws {
        let view = EChartsView(width: 400, height: 300)
        defer { view.dispose() }
        view.zr.animation.onStartLoop = {}
        // The entrance must not end during the test.
        view.setOption(option.merging(["animationDuration": 1e9]) { $1 })
        view.zr.animation.update()
        let animators = try bar(view).animators.count
        dispatch(view, "highlight")
        dispatch(view, "downplay")
        view.zr.animation.update()
        XCTAssertEqual(try bar(view).currentStates, [])
        XCTAssertEqual(try bar(view).animators.count, animators)
    }

    func testAChartWithoutFramesChangesAtOnce() throws {
        let view = EChartsView(width: 400, height: 300)
        defer { view.dispose() }
        view.setOption(option)
        dispatch(view, "highlight")
        XCTAssertEqual(try bar(view).currentStates, ["emphasis"])
        dispatch(view, "downplay")
        XCTAssertEqual(try bar(view).currentStates, [])

        let ec = ECharts(width: 400, height: 300)
        ec.setOption(option)
        var payload = Payload(type: "highlight")
        payload.other = ["seriesIndex": 0, "dataIndex": 1]
        ec.dispatchAction(payload)
        XCTAssertEqual(ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(1)?.currentStates, ["emphasis"])
    }

    /// The clock of the host is stopped, or its view is hidden.
    func testAChartWithoutAClockChangesAtOnce() throws {
        let view = EChartsView(width: 400, height: 300)
        defer { view.dispose() }
        var available = true
        view.zr.animation.onStartLoop = {}
        view.zr.animation.isClockAvailable = { available }
        view.setOption(option)
        dispatch(view, "highlight")
        XCTAssertEqual(try bar(view).currentStates, [])
        available = false
        dispatch(view, "select")
        XCTAssertEqual(try bar(view).currentStates.sorted(), ["emphasis", "select"])
    }

    /// Only the zr of an `EChartsView` tells the chart about its frames.
    func testADriverInTheSceneOfSomeoneElse() throws {
        let other = EChartsView(width: 400, height: 300)
        defer { other.dispose() }
        let zr = try XCTUnwrap(other.zr)
        zr.animation.onStartLoop = {}
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(option)
        zr.add(ec.getRoot())
        var payload = Payload(type: "highlight")
        payload.other = ["seriesIndex": 0, "dataIndex": 1]
        ec.dispatchAction(payload)
        XCTAssertEqual(ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(1)?.currentStates, ["emphasis"])
    }

    private func toolboxView(_ feature: [String: Any]) -> EChartsView {
        let view = EChartsView(width: 400, height: 300)
        view.setOption(option.merging(["animation": false, "toolbox": ["feature": feature] as [String: Any]]) { $1 })
        return view
    }

    private func icon(_ view: EChartsView, _ feature: String, _ name: String) throws -> Displayable {
        let model = try XCTUnwrap(view.ec.getModel()?.getComponent("toolbox"))
        let toolbox = try XCTUnwrap(view.ec.api.getViewOfComponentModel(model) as? ToolboxView)
        return try XCTUnwrap(toolbox._features[feature].flatMap { toolboxIconPathsInner($0.model).paths[name] })
    }

    /// The icon is no dispatcher of the chart, its own handler sets the state.
    func testAToolboxIconUnderThePointerWithoutFrames() throws {
        let view = toolboxView(["restore": [String: Any]()])
        defer { view.dispose() }
        let restore = try icon(view, "restore", "restore")
        let rect = try XCTUnwrap(restore.getBoundingRect()).clone()
        if let transform = restore.getComputedTransform() { rect.applyTransform(transform) }
        view._injectPointerForTest(type: "mousemove", zrX: rect.x + rect.width / 2, zrY: rect.y + rect.height / 2)
        XCTAssertEqual(restore.currentStates, ["emphasis"])
        view._injectPointerForTest(type: "mousemove", zrX: 200, zrY: 295)
        XCTAssertEqual(restore.currentStates, [])
    }

    /// The icon of the present type stays highlighted, and "stack" and "tiled" change places.
    func testMagicTypeKeepsItsIcon() throws {
        let view = toolboxView(["magicType": ["type": ["line", "bar", "stack"]] as [String: Any]])
        defer { view.dispose() }
        func click(_ name: String) throws {
            let event = ElementEvent()
            event.type = .click
            _ = try icon(view, "magicType", name).trigger("click", event)
        }
        func emphasized() throws -> [String] {
            try ["line", "bar", "stack"].filter { try icon(view, "magicType", $0).currentStates == ["emphasis"] }
        }
        func title() throws -> String? { try icon(view, "magicType", "stack").getTextContent()?.textStyle.text }
        XCTAssertEqual(try emphasized(), [])
        try click("line")
        XCTAssertEqual(try emphasized(), ["line"])
        view.setOption(["series": [["name": "x"]]])
        XCTAssertEqual(try emphasized(), ["line"])
        try click("bar")
        XCTAssertEqual(try emphasized(), ["bar"])

        let stack = try title()
        try click("stack")
        let tiled = try title()
        XCTAssertNotEqual(tiled, stack)
        view.setOption(["series": [["name": "y"]]])
        XCTAssertEqual(try title(), tiled)
        try click("stack")
        XCTAssertEqual(try title(), stack)
    }
}
