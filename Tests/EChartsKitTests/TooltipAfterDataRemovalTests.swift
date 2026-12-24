import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// An update refreshes the tooltip that is shown, although the data it was opened for may be gone.
final class TooltipAfterDataRemovalTests: XCTestCase {
    private let categories = (0..<10).map { "c\($0)" }
    private let points: [[Double]] = [3, 5, 2, 8, 6, 9, 1, 4, 7, 10].enumerated().map { [Double($0), $1] }

    private func texts(_ chart: EChartsView) -> [String] {
        // The refresh waits for the end of the update.
        RunLoop.main.run(until: Date().addingTimeInterval(0.03))
        return chart.zr.storage.getDisplayList(true).compactMap { ($0 as? TSpan).flatMap { $0.z == 60 ? $0.tspanStyle.text : nil } }
            .filter { !$0.trimmingCharacters(in: .whitespaces).isEmpty }
    }

    private func chart(_ data: Any) -> EChartsView {
        let chart = EChartsView(width: 400, height: 300)
        chart.setOption([
            "animation": false,
            "grid": ["left": 50.0, "right": 50.0, "top": 50.0, "bottom": 50.0],
            "tooltip": ["trigger": "axis", "renderMode": "richText"],
            "xAxis": ["type": "category", "data": categories] as [String: Any], "yAxis": [:] as [String: Any],
            "series": [["type": "bar", "name": "A", "dimensions": ["x", "y"], "data": data] as [String: Any]]
        ])
        _ = chart.zr.storage.getDisplayList(true)
        chart._injectPointerForTest(type: "mousemove", zrX: 245, zrY: 120)
        return chart
    }

    private func pointerValue(_ chart: EChartsView) -> Double? {
        let axis = chart.ec.getModel()!.getComponent("xAxis")!
        return number.optionNumber((axis.get("axisPointer") as? [String: Any])?["value"])
    }

    func testAxisTooltip() {
        func typed(_ points: [[Double]]) -> ContiguousArray<Double> { return ContiguousArray(points.joined()) }
        let few = Array(points.prefix(3))
        // The content is written again only when the datum is another one. Of a typed array it is always a new array.
        let refreshed = [(points, few, ["c6", "A", "-"]), (typed(points), typed(few), ["A", "-"])] as [(Any, Any, [String])]
        for (data, less, withoutCategory) in refreshed {
            let chart = chart(data)
            XCTAssertEqual(texts(chart), ["c6", "A", "1"])
            chart.setOption(["series": [["data": less]]])
            XCTAssertEqual(texts(chart), ["c6", "A", "-"])
            chart.setOption(["xAxis": ["data": ["c0", "c1", "c2"]]])
            XCTAssertEqual(texts(chart), withoutCategory)
            chart.dispose()
        }
    }

    /// The scale of an axis without categories has no extent, and the pointer goes to the end of it.
    func testPointerOfAnEmptyCategoryAxis() {
        let chart = chart(points)
        XCTAssertEqual(pointerValue(chart), 6)
        chart.setOption(["xAxis": ["data": [Any]()], "series": [["data": [Any]()]]])
        XCTAssertEqual(pointerValue(chart), .infinity)
        chart.setOption(["xAxis": ["data": ["c0", "c1", "c2"]], "series": [["data": Array(points.prefix(3))]]])
        XCTAssertEqual(pointerValue(chart), 2)
        chart.dispose()
    }

    /// The tile of the node "n2" is still there while the data has only the nodes before it.
    func testItemTooltip() {
        let chart = EChartsView(width: 400, height: 300)
        chart.setOption([
            "animation": false, "tooltip": ["renderMode": "richText"],
            "series": [["type": "treemap", "data": [
                ["name": "n1", "value": 3.0, "children": [["name": "k1", "value": 1.0], ["name": "k2", "value": 2.0]]],
                ["name": "n2", "value": 4.0]
            ] as [[String: Any]]] as [String: Any]]
        ])
        _ = chart.zr.storage.getDisplayList(true)
        chart._injectPointerForTest(type: "mousemove", zrX: 100, zrY: 150)
        XCTAssertEqual(texts(chart), ["n2", "4"])
        chart.setOption(["series": [["data": [
            ["name": "n1", "value": 3.0, "children": [["name": "k1", "value": 1.0], ["name": "k2", "value": 2.0]]]
        ] as [[String: Any]]]]])
        // The first frame puts the tiles at their old places. echarts.js draws it within `setOption`.
        chart.zr.animation.update(true)
        chart._injectPointerForTest(type: "mousemove", zrX: 101, zrY: 150)
        XCTAssertEqual(texts(chart), ["-", "-"])
        chart.dispose()
    }
}
