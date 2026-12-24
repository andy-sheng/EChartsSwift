import XCTest
@testable import EChartsKit

/// A `coordRange` of the brush action is in data values, so a category can be given by its name.
final class BrushCoordRangeTests: XCTestCase {
    private let grid: [String: Any] = ["left": 50.0, "right": 50.0, "top": 50.0, "bottom": 50.0]

    private func range(_ chart: EChartsView, _ area: [String: Any]) -> Any? {
        var brush = Payload(type: "brush")
        brush.other["areas"] = [area]
        chart.dispatchAction(brush)
        return (chart.ec.getModel()!.getComponent("brush") as! BrushModel).areas.first?["range"]
    }

    private func assertRange(
        _ range: Any?, _ expected: [[Double]], accuracy: Double = 1e-6, file: StaticString = #filePath, line: UInt = #line
    ) {
        guard let range = range as? [[Double]] else { return XCTFail("\(range ?? "nil")", file: file, line: line) }
        XCTAssertEqual(range.map { $0.count }, expected.map { $0.count }, file: file, line: line)
        for (a, b) in zip(range.joined(), expected.joined()) { XCTAssertEqual(a, b, accuracy: accuracy, file: file, line: line) }
    }

    func testCategoryX() {
        let chart = EChartsView(width: 400, height: 300)
        chart.setOption([
            "animation": false, "grid": grid, "brush": ["xAxisIndex": 0.0],
            "xAxis": ["type": "category", "data": (0..<10).map { "c\($0)" }] as [String: Any],
            "yAxis": [:] as [String: Any],
            "series": [["type": "bar", "data": [3.0, 5, 2, 8, 6, 9, 1, 4, 7, 10]] as [String: Any]]
        ])
        func lineX(_ coordRange: [Any]) -> [[Double]]? {
            return (range(chart, ["brushType": "lineX", "xAxisIndex": 0.0, "coordRange": coordRange]) as? [Double]).map { [$0] }
        }
        assertRange(lineX(["c2", "c5"]), [[125, 215]])
        assertRange(lineX(["c7", "c3"]), [[155, 275]])
        assertRange(lineX([2.0, "c5"]), [[125, 215]])
        assertRange(
            range(chart, ["brushType": "rect", "xAxisIndex": 0.0, "coordRange": [["c2", "c5"], [2.0, 6.0]] as [Any]]),
            [[125, 215], [130, 210]]
        )
        assertRange(
            range(chart, [
                "brushType": "polygon", "xAxisIndex": 0.0,
                "coordRange": [["c2", 1.0], ["c5", 8.0], ["c6", 3.0]] as [[Any]]
            ]),
            [[125, 230], [215, 90], [245, 190]]
        )
        let unknown = lineX(["nope", "c3"])?[0]
        XCTAssertEqual(unknown?.count, 2)
        XCTAssertEqual(unknown?[0].isNaN, true)
        XCTAssertEqual(unknown?[1], 155)
        chart.dispose()
    }

    func testTimeXAndCategoryY() {
        let chart = EChartsView(width: 400, height: 300)
        chart.setOption([
            "animation": false, "grid": grid, "brush": ["xAxisIndex": 0.0],
            "xAxis": ["type": "time"], "yAxis": ["type": "category", "data": ["a", "b", "c", "d"]] as [String: Any],
            "series": [[
                "type": "scatter", "data": [["2020-01-01", "a"], ["2020-01-05", "c"], ["2020-01-09", "d"]]
            ] as [String: Any]]
        ])
        assertRange(
            (range(chart, [
                "brushType": "lineX", "xAxisIndex": 0.0, "coordRange": ["2020-01-02", "2020-01-06"]
            ]) as? [Double]).map { [$0] },
            [[87.5, 237.5]]
        )
        assertRange(
            range(chart, [
                "brushType": "rect", "xAxisIndex": 0.0, "coordRange": [["2020-01-02", "2020-01-06"], ["b", "d"]]
            ]),
            [[87.5, 237.5], [75, 175]]
        )
        assertRange(
            (range(chart, ["brushType": "lineY", "yAxisIndex": 0.0, "coordRange": ["b", "c"]]) as? [Double]).map { [$0] },
            [[125, 175]]
        )
        chart.dispose()
    }
}
