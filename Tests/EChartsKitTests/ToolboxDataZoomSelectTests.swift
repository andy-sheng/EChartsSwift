// The zoom tool of the toolbox: a drag selects the window of the axes, `back` restores the last one.
// The expected windows were taken from echarts.js with the same option and the same mouse events.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class ToolboxDataZoomSelectTests: XCTestCase {

    private typealias Option = [String: Any]

    private func makeView(_ feature: Option, _ extra: Option = [:]) -> EChartsView {
        let view = EChartsView(width: 400, height: 300)
        let option: Option = [
            "animation": false,
            "grid": ["left": 50, "right": 50, "top": 50, "bottom": 50, "containLabel": false] as Option,
            "toolbox": ["feature": ["dataZoom": feature] as Option] as Option,
            "xAxis": ["type": "category", "data": (0..<10).map { "c\($0)" }] as Option,
            "yAxis": Option(),
            "series": [["type": "bar", "data": [3, 5, 2, 8, 6, 9, 1, 4, 7, 10]] as Option]
        ]
        view.setOption(option.merging(extra) { $1 })
        return view
    }

    private func windows(_ view: EChartsView) -> [String: [Double]] {
        var result: [String: [Double]] = [:]
        view.ec.getModel()!.eachComponent("dataZoom") { component, _ in
            guard let dataZoom = component as? DataZoomModel else { return }
            let name = dataZoom.subType + (dataZoom.id.hasSuffix("yAxis0") ? " y" : " x")
            result[name] = dataZoom.getValueRange()
        }
        return result
    }

    private func drag(_ view: EChartsView, _ points: [[Double]]) {
        view._injectPointerForTest(type: "mousemove", zrX: points[0][0], zrY: points[0][1])
        view._injectPointerForTest(type: "mousedown", zrX: points[0][0], zrY: points[0][1])
        for point in points.dropFirst() {
            view._injectPointerForTest(type: "mousemove", zrX: point[0], zrY: point[1])
        }
        view._injectPointerForTest(type: "mouseup", zrX: points.last![0], zrY: points.last![1])
    }

    private func feature(_ view: EChartsView) -> ToolboxDataZoomFeature {
        let toolbox = view.ec._componentsViews.compactMap { $0 as? ToolboxView }.first!
        return toolbox._features["dataZoom"] as! ToolboxDataZoomFeature
    }

    private func click(_ view: EChartsView, _ icon: String) {
        let feature = self.feature(view)
        feature.onclick(feature.ecModel, feature.api, icon)
    }

    func testSelectOnBothAxesAndGoBack() {
        let view = makeView([:])
        XCTAssertEqual(windows(view), ["select x": [0, 9], "select y": [0, 10]])
        var batches: [[String]] = []
        view.on("datazoom") { params in
            batches.append((params["batch"] as? [Option] ?? []).compactMap { $0["dataZoomId"] as? String })
        }

        click(view, "zoom")
        XCTAssertTrue(view.ec.dataZoomSelectActive)
        drag(view, [[110, 100], [150, 120], [230, 170]])
        XCTAssertEqual(windows(view), ["select x": [2, 6], "select y": [4, 7.5]])
        XCTAssertEqual(batches.count, 1)
        XCTAssertEqual(batches.first?.map { $0.hasSuffix("xAxis0") }, [true, false])
        drag(view, [[110, 100], [200, 120]])
        XCTAssertEqual(windows(view), ["select x": [3, 4], "select y": [6.28, 6.63]])

        click(view, "back")
        XCTAssertEqual(windows(view), ["select x": [2, 6], "select y": [4, 7.5]])
        click(view, "back")
        XCTAssertEqual(windows(view), ["select x": [0, 9], "select y": [0, 10]])
        click(view, "back")
        XCTAssertEqual(windows(view), ["select x": [0, 9], "select y": [0, 10]])

        click(view, "zoom")
        XCTAssertFalse(view.ec.dataZoomSelectActive)
        drag(view, [[110, 100], [200, 120]])
        XCTAssertEqual(windows(view), ["select x": [0, 9], "select y": [0, 10]], "the tool is off")
    }

    func testTheCoverIsVisibleDuringTheDrag() {
        let view = makeView([:])
        click(view, "zoom")
        view._injectPointerForTest(type: "mousedown", zrX: 110, zrY: 100)
        view._injectPointerForTest(type: "mousemove", zrX: 150, zrY: 120)
        view._injectPointerForTest(type: "mousemove", zrX: 230, zrY: 170)
        func covers() -> [Rect] {
            var rects: [Rect] = []
            feature(view)._brushController!.group.traverse { element in
                if let rect = element as? Rect, rect.name == "main" { rects.append(rect) }
                return false
            }
            return rects
        }
        XCTAssertEqual(covers().count, 1)
        XCTAssertEqual(covers().first?.pathStyle.fill.map { "\($0)" }, "\(ZRColor.string(tokens.color.backgroundTint))")
        view._injectPointerForTest(type: "mouseup", zrX: 230, zrY: 170)
        XCTAssertEqual(covers().count, 0)
    }

    /// `showTitle: false`, and the tool that is on stays highlighted when the pointer leaves its icon.
    func testTitleAndEmphasisUnderThePointer() throws {
        for showTitle in [true, false] {
            let view = makeView([:])
            view.setOption(["toolbox": ["showTitle": showTitle]])
            func pointer(_ type: ElementEventName) throws -> Path {
                let icon = try XCTUnwrap(toolboxIconPathsInner(feature(view).model).paths["zoom"] as? Path)
                let event = ElementEvent()
                event.type = type
                event.target = icon
                _ = icon.trigger(type.rawValue, event)
                view.ec.applyChangedStates()
                return icon
            }

            var icon = try pointer(.mouseover)
            XCTAssertEqual(icon.getTextContent()?.ignore, !showTitle)
            XCTAssertEqual(icon.currentStates, ["emphasis"])
            icon = try pointer(.mouseout)
            XCTAssertEqual(icon.getTextContent()?.ignore, true)
            XCTAssertEqual(icon.currentStates, [])

            click(view, "zoom")
            _ = try pointer(.mouseover)
            icon = try pointer(.mouseout)
            XCTAssertEqual(icon.getTextContent()?.ignore, true)
            XCTAssertEqual(icon.currentStates, ["emphasis"], "the box select is on")
        }
    }

    func testOnlyOneAxis() {
        let view = makeView(["yAxisIndex": false])
        click(view, "zoom")
        drag(view, [[110, 100], [150, 120], [230, 170]])
        XCTAssertEqual(windows(view), ["select x": [2, 6]])
    }

    /// The window of the user's own dataZoom moves too, its smallest span is kept, and the grid is not panned.
    func testWithAnInsideDataZoom() {
        for (extra, expected) in [([:], [3.0, 5.0]), (["minValueSpan": 4], [3.0, 7.0])] as [(Option, [Double])] {
            let inside: Option = ["type": "inside", "start": 20, "end": 80]
            let view = makeView([:], ["dataZoom": [inside.merging(extra) { $1 }]])
            click(view, "zoom")
            drag(view, [[110, 100], [150, 120], [230, 170]])
            XCTAssertEqual(windows(view), ["inside x": expected, "select x": expected, "select y": [4, 7.5]])
            click(view, "back")
            XCTAssertEqual(windows(view), ["inside x": [2, 7], "select x": [2, 7], "select y": [0, 9]])
            click(view, "zoom")
            drag(view, [[110, 100], [200, 120]])
            XCTAssertEqual(windows(view)["inside x"], [0, 6], "the tool is off, so the drag pans")
        }
    }

    func testTheBrushGoesAwayWithTheFeature() {
        let view = makeView([:])
        click(view, "zoom")
        weak var controller = feature(view)._brushController
        XCTAssertNotNil(controller)
        view.setOption(["toolbox": ["feature": ["dataZoom": ["show": false] as Option] as Option] as Option])
        XCTAssertNil(controller)
        XCTAssertFalse(view.ec.dataZoomSelectActive)
        drag(view, [[110, 100], [230, 170]])
        XCTAssertEqual(windows(view), ["select x": [0, 9], "select y": [0, 10]])
    }

    func testBothIconsAreThereWhateverTheTypeIs() {
        let view = makeView(["type": ["zoom"]])
        XCTAssertEqual(feature(view).model.get(["icon", "back"]) as? String != nil, true)
        let toolbox = view.ec._componentsViews.compactMap { $0 as? ToolboxView }.first!
        XCTAssertEqual(toolbox.group.children().filter { $0 is Path }.count, 3, "background and two icons")
    }
}
