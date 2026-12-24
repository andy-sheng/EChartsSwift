// The tooltip and the axis pointer of a live chart. The expected texts, and the positions of the box for
// `renderMode: 'richText'`, are the ones of echarts.js for the same option, chart size and pointer position.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class TooltipComponentViewTests: XCTestCase {

    private typealias Option = [String: Any]

    private let category: Option = ["type": "category", "data": ["a", "b", "c"]]

    private func makeView(_ option: Option, height: Double = 300) -> EChartsView {
        let view = EChartsView(width: 400, height: height)
        var option = option
        option["animation"] = false
        view.setOption(option)
        _ = view.zr.storage.getDisplayList(true)
        return view
    }

    private func bar(_ tooltip: Option, _ series: Option = [:]) -> Option {
        let base: Option = ["type": "bar", "data": [1.0, 2.0, 3.0]]
        return [
            "tooltip": tooltip, "xAxis": category, "yAxis": Option(),
            "series": [base.merging(series) { $1 }]
        ]
    }

    private func showTip(_ view: EChartsView, _ payload: Option) {
        var action = Payload(type: "showTip")
        action.other = payload
        view.ec.dispatchAction(action)
    }

    private func move(_ view: EChartsView, _ x: Double, _ y: Double) {
        view._injectPointerForTest(type: "mousemove", zrX: x, zrY: y)
    }

    private func click(_ view: EChartsView, _ x: Double, _ y: Double) {
        for type in ["mousedown", "mouseup", "click"] {
            view._injectPointerForTest(type: type, zrX: x, zrY: y)
        }
    }

    /// Longer than the default `hideDelay`, and than the next tick in which a render shows the tooltip again.
    private func waitForHide() {
        RunLoop.main.run(until: Date().addingTimeInterval(0.2))
    }

    /// The visible text without the markup of the rich text styles; nil when there is no visible box.
    private func text(_ view: EChartsView) -> String? {
        guard let el = view.tooltipView?.contentEl, !el.ignore, view.tooltipView!.isShown() else { return nil }
        return el.textStyle.text?
            .replacingOccurrences(of: #"\{[^|}]*\|([^}]*)\}"#, with: "$1", options: .regularExpression)
    }

    // MARK: showTip

    func testShowTipOfADataItemWithAnAxisTrigger() {
        let view = makeView(bar(["trigger": "axis"]))
        showTip(view, ["seriesIndex": 0.0, "dataIndex": 1.0])
        XCTAssertEqual(text(view), "b\n  2")
    }

    func testShowTipOfAPoint() {
        let view = makeView(bar(["trigger": "axis"]))
        showTip(view, ["x": 200.0, "y": 200.0])
        XCTAssertEqual(text(view), "b\n  2")
        waitForHide()
        XCTAssertEqual(text(view), "b\n  2")
    }

    /// With 'richText' the shadow counts as part of the box, with 'auto' ('html' in a browser) it does not.
    func testShowTipWithAPosition() {
        for (renderMode, x, y) in [("richText", 15.0, 15.0), ("auto", 6.0, 7.0)] {
            let view = makeView(bar(["trigger": "item", "renderMode": renderMode]))
            showTip(view, ["seriesIndex": 0.0, "dataIndex": 1.0, "position": [5.0, 6.0]])
            XCTAssertEqual(text(view), "  b2")
            XCTAssertEqual(view.tooltipView!.contentEl!.x, x, accuracy: 1e-6, renderMode)
            XCTAssertEqual(view.tooltipView!.contentEl!.y, y, accuracy: 1e-6, renderMode)
        }
    }

    func testShowTipWithItsOwnTooltipOption() {
        for (renderMode, x, y) in [("richText", 60.0, 69.0), ("auto", 51.0, 61.0)] {
            let view = makeView(bar(["trigger": "item", "renderMode": renderMode]))
            showTip(view, ["x": 30.0, "y": 40.0, "tooltip": ["formatter": "hello"] as Option])
            XCTAssertEqual(text(view), "hello")
            XCTAssertEqual(view.tooltipView!.contentEl!.x, x, accuracy: 1e-6, renderMode)
            XCTAssertEqual(view.tooltipView!.contentEl!.y, y, accuracy: 1e-6, renderMode)
        }
    }

    /// Without `confine`, only 'richText' keeps the box inside of the chart.
    func testConfineDefaultDependsOnTheRenderMode() {
        for (renderMode, confine, expected) in [
            ("auto", nil, false), ("richText", nil, true), ("auto", true, true), ("richText", false, false)
        ] as [(String, Bool?, Bool)] {
            var tooltip: Option = ["trigger": "item", "renderMode": renderMode]
            tooltip["confine"] = confine
            let view = makeView(bar(tooltip))
            showTip(view, ["seriesIndex": 0.0, "dataIndex": 1.0, "position": [395.0, 6.0]])
            XCTAssertEqual(view.tooltipView!.contentEl!.x < 395, expected, "\(renderMode) \(String(describing: confine))")
        }
    }

    func testShowTipOfDataThatDoesNotExist() {
        for payload in [["seriesIndex": 0.0, "dataIndex": 99.0], ["seriesIndex": 9.0, "dataIndex": 0.0],
                        ["seriesIndex": 0.0, "dataIndex": -1.0], ["seriesIndex": 0.0], ["dataIndex": 0.0], [:]] {
            for trigger in ["item", "axis", "none"] {
                let view = makeView(bar(["trigger": trigger]))
                showTip(view, payload)
                XCTAssertNil(text(view), "\(trigger) \(payload)")
            }
        }
    }

    // MARK: triggerOn and alwaysShowContent

    func testTriggerOnClick() {
        for (trigger, expected) in [("item", "  b2"), ("axis", "b\n  2")] {
            let view = makeView(bar(["trigger": trigger, "triggerOn": "click"]))
            move(view, 200, 200)
            XCTAssertNil(text(view), trigger)
            click(view, 200, 200)
            XCTAssertEqual(text(view), expected)
        }
    }

    func testTriggerOnNoneOnlyListensToActions() {
        let view = makeView(bar(["trigger": "item", "triggerOn": "none"]))
        move(view, 200, 200)
        click(view, 200, 200)
        XCTAssertNil(text(view))
        showTip(view, ["seriesIndex": 0.0, "dataIndex": 1.0])
        move(view, 200, 200)
        move(view, 200, 10)
        waitForHide()
        XCTAssertEqual(text(view), "  b2")
    }

    func testAlwaysShowContentStaysAfterThePointerLeft() {
        let view = makeView(bar(["trigger": "item", "alwaysShowContent": true]))
        move(view, 200, 200)
        move(view, 200, 10)
        waitForHide()
        XCTAssertEqual(text(view), "  b2")
    }

    // MARK: the option that the text comes from

    func testValueFormatter() {
        let formatter: (Any, Double) -> String = { value, _ in "\(number.jsNumberString(number.numberCoerce(value))) ml" }
        for trigger in ["item", "axis"] {
            let view = makeView(bar(["trigger": trigger, "valueFormatter": formatter]))
            move(view, 200, 200)
            XCTAssertEqual(text(view), trigger == "item" ? "  b2 ml" : "b\n  2 ml")
        }
    }

    func testAxisPointerLabelFormatterIsTheHeader() {
        var option = bar(["trigger": "axis"])
        option["xAxis"] = category.merging(["axisPointer": ["label": ["formatter": "X:{value}"] as Option] as Option]) { $1 }
        let view = makeView(option)
        move(view, 200, 150)
        XCTAssertEqual(text(view), "X:b\n  2")
    }

    func testTooltipOptionOfADataItem() {
        let data: [Any] = [1.0, ["value": 2.0, "tooltip": ["formatter": "ITEM"] as Option] as Option, 3.0]
        let view = makeView(bar(["trigger": "item"], ["data": data]))
        move(view, 200, 200)
        XCTAssertEqual(text(view), "ITEM")
        move(view, 310, 200)
        XCTAssertEqual(text(view), "  c3")
    }

    func testTooltipOfAMarkPoint() {
        let markPoint: Option = ["data": [["type": "max", "name": "Max"] as Option]]
        let view = makeView(bar(["trigger": "item"], ["name": "S", "markPoint": markPoint]))
        move(view, 310, 43.2)
        XCTAssertEqual(text(view), "S\nMax3")
    }

    func testTooltipOfAGraphEdge() {
        let graph: Option = [
            "type": "graph", "layout": "none",
            "data": [["name": "a", "x": 0.0, "y": 0.0] as Option, ["name": "b", "x": 100.0, "y": 100.0] as Option],
            "links": [["source": "a", "target": "b", "value": 4.0, "tooltip": ["formatter": "EDGE"] as Option] as Option]
        ]
        let view = makeView(["tooltip": Option(), "series": [graph]])
        move(view, 200, 150)
        XCTAssertEqual(text(view), "EDGE")
    }

    func testTooltipOfATimelineTick() {
        let timeline: Option = [
            "axisType": "category", "data": ["y1", "y2", "y3"], "symbolSize": 20.0,
            "tooltip": ["formatter": "T:{b}"] as Option
        ]
        let view = makeView([
            "baseOption": bar(["trigger": "item"]).merging(["timeline": timeline]) { $1 },
            "options": [Option(), Option(), Option()]
        ])
        let tick = view.zr.storage.getDisplayList(true).first {
            innerStore.getECData($0).dataModel is SliderTimelineModel && innerStore.getECData($0).dataIndex == 1
        }!
        let rect = tick.getBoundingRect()!
        let center = tick.transformCoordToGlobal(rect.x + rect.width / 2, rect.y + rect.height / 2)
        move(view, center[0], center[1])
        XCTAssertEqual(text(view), "T:y2")
    }

    func testAnEmptyTextHasNoBox() {
        for trigger in ["item", "axis"] {
            let formatter: (Any) -> String = { _ in "" }
            let view = makeView(bar(["trigger": trigger, "formatter": formatter]))
            move(view, 200, 200)
            XCTAssertNil(text(view), trigger)
        }
    }

    // MARK: axes other than the ones of a grid

    /// The line, shadow or sector of the axis pointer, and its label.
    private func pointerShapes(_ view: EChartsView) -> [Displayable] {
        let tooltip = view.tooltipView?.contentEl
        return view.zr.storage.getDisplayList(true).filter {
            var root: Element = $0
            while let parent = (root.parent as? Element) ?? root.__hostTarget { root = parent }
            return root !== view.ec.getRoot() && root !== tooltip
        }
    }

    func testAxisTooltipOnAPolar() {
        for pointer in ["line", "shadow"] {
            let view = makeView([
                "tooltip": ["trigger": "axis", "axisPointer": ["type": pointer] as Option] as Option,
                "polar": Option(), "angleAxis": category, "radiusAxis": Option(),
                "series": [["type": "bar", "coordinateSystem": "polar", "data": [1.0, 2.0, 3.0]] as Option]
            ])
            XCTAssertTrue(pointerShapes(view).isEmpty)
            for (x, y, expected) in [(220.0, 120.0, "a\n  1"), (180.0, 120.0, "c\n  3"), (200.0, 200.0, "b\n  2")] {
                move(view, x, y)
                XCTAssertEqual(text(view), expected)
                let shapes = pointerShapes(view)
                XCTAssertTrue(shapes.contains { pointer == "line" ? $0 is Line : $0 is Sector }, "\(shapes)")
            }
            move(view, 5, 5)
            waitForHide()
            XCTAssertNil(text(view))
            XCTAssertTrue(pointerShapes(view).isEmpty)
        }
    }

    func testAxisTooltipOnASingleAxis() {
        let view = makeView([
            "tooltip": ["trigger": "axis"] as Option,
            "singleAxis": ["type": "value", "min": 0.0, "max": 10.0] as Option,
            "series": [["type": "scatter", "coordinateSystem": "singleAxis", "data": [1.0, 5.0, 9.0]] as Option]
        ])
        move(view, 200, 150)
        XCTAssertEqual(text(view), "5.00\n  5")
        XCTAssertTrue(pointerShapes(view).contains { $0 is Line })
    }

    // MARK: linked axes

    func testTheOrderOfLinkedAxesIsTheOrderOfTheOption() {
        var names: [String] = []
        let formatter: ([TooltipCallbackDataParams]) -> String = { params in
            names = params.map { $0.seriesName ?? "" }
            return "x"
        }
        let indices = [0.0, 1.0, 2.0, 3.0]
        let view = makeView([
            "tooltip": ["trigger": "axis", "formatter": formatter] as Option,
            "axisPointer": ["link": [["xAxisIndex": "all"] as Option]] as Option,
            "grid": indices.map { ["top": 10 + $0 * 100, "height": 60.0] as Option },
            "xAxis": indices.map { category.merging(["gridIndex": $0]) { $1 } },
            "yAxis": indices.map { ["gridIndex": $0] as Option },
            "series": indices.map {
                ["type": "line", "name": "S\(Int($0))", "data": [1.0, 2.0, 3.0], "xAxisIndex": $0, "yAxisIndex": $0] as Option
            }
        ], height: 420)
        // The axis under the pointer comes first.
        for (y, expected) in [(240.0, ["S2", "S0", "S1", "S3"]), (40.0, ["S0", "S1", "S2", "S3"]),
                              (340.0, ["S3", "S0", "S1", "S2"])] {
            move(view, 200, y)
            XCTAssertEqual(names, expected)
        }
    }

    // MARK: a new option while the tooltip is shown

    private func hoveredLine() -> EChartsView {
        let view = makeView([
            "tooltip": ["trigger": "axis"] as Option, "xAxis": category, "yAxis": Option(),
            "series": [["type": "line", "data": [1.0, 2.0, 3.0]] as Option]
        ])
        move(view, 200, 150)
        XCTAssertEqual(text(view), "b\n  2")
        XCTAssertFalse(pointerShapes(view).isEmpty)
        return view
    }

    func testAnOptionWithoutATooltipRemovesTheBoxAndTheAxisPointer() {
        let view = hoveredLine()
        view.setOption(["animation": false, "series": [["type": "pie", "data": [1.0, 2.0]] as Option]], notMerge: true)
        XCTAssertNil(view.tooltipView)
        XCTAssertTrue(pointerShapes(view).isEmpty)
        waitForHide()
        XCTAssertTrue(pointerShapes(view).isEmpty)
        XCTAssertEqual(view.zr.storage.getRoots().count, 1)
    }

    func testNewDataUpdateTheShownTooltip() {
        let view = hoveredLine()
        view.setOption([
            "xAxis": ["data": ["a", "b", "c", "d", "e", "f"]] as Option,
            "series": [["type": "line", "data": [10.0, 20.0, 30.0, 40.0, 50.0, 60.0]] as Option]
        ])
        waitForHide()
        XCTAssertEqual(text(view), "b\n  20")
    }

    func testAShownTooltipOfDataThatAreGone() {
        for trigger in ["item", "axis"] {
            let view = makeView(bar(["trigger": trigger]))
            move(view, 310, 200)
            XCTAssertNotNil(text(view))
            view.setOption(["xAxis": ["data": ["a"]] as Option, "series": [["type": "bar", "data": [10.0]] as Option]])
            waitForHide()
            view.setOption(["series": [["type": "bar", "data": [Double]()] as Option]])
            waitForHide()
            move(view, 200, 200)
        }
    }

    // MARK: cost

    /// Reading the zlevel of the scene updates the display list, which takes milliseconds in a large chart.
    func testAPointerMoveDoesNotUpdateTheDisplayListOfTheChart() {
        let view = makeView(bar(["trigger": "item"], ["zlevel": 3.0]))
        move(view, 200, 200)
        XCTAssertEqual(view.tooltipView!.contentEl!.zlevel, 4)
        let list = view.zr.storage.getDisplayList(true)
        let probe = list.first { $0 is Rect && innerStore.getECData($0).dataIndex == 0 }!
        let zlevel = probe.zlevel
        probe.zlevel = 7
        move(view, 201, 201)
        XCTAssertEqual(view.tooltipView!.contentEl!.zlevel, 4)
        probe.zlevel = zlevel

        view.setOption(["series": [["type": "bar", "zlevel": 5.0] as Option]])
        waitForHide()
        move(view, 202, 202)
        XCTAssertEqual(view.tooltipView!.contentEl!.zlevel, 6)
    }
}
