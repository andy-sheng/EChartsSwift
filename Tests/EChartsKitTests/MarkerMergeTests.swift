// A later `setOption` changes the markers of a series. Upstream: MarkerModel.ts `_mergeOption`, where the option
// of the marker model and the option of the series are one object.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class MarkerMergeTests: XCTestCase {

    private typealias Option = [String: Any]

    private func item(_ type: String, _ value: Double) -> Any {
        return type == "markArea" ? [["yAxis": value], ["yAxis": value + 1]] : ["yAxis": value, "xAxis": 1]
    }

    private func chart(_ type: String, _ marker: Option) -> ECharts {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "animation": false,
            "xAxis": ["data": ["a", "b", "c"]],
            "yAxis": ["max": 20],
            "series": [["type": "line", "data": [5, 10, 15], type: marker]],
        ])
        return ec
    }

    private func marker(_ ec: ECharts, _ type: String) -> MarkerModel? {
        return ec.getModel()?.getSeriesByIndex(0).flatMap { MarkerModel.getMarkerModelFromSeries($0, type) }
    }

    private func merge(_ ec: ECharts, _ type: String, _ marker: Option) {
        ec.setOption(["series": [[type: marker]]])
    }

    func testMergedDataStyleAndEmptyData() throws {
        for type in ["markPoint", "markLine", "markArea"] {
            let ec = chart(type, ["data": [item(type, 5)]])
            func layouts() throws -> [String] {
                let data = try XCTUnwrap(marker(ec, type)).getData()
                return (0..<data.count()).map { "\(data.getItemLayout($0) ?? "-")" }
            }
            let model = try XCTUnwrap(marker(ec, type), type)
            let first = try layouts()
            XCTAssertEqual(first.count, 1, type)

            merge(ec, type, ["data": [item(type, 12)]])
            XCTAssertTrue(marker(ec, type) === model, type)
            XCTAssertEqual(try layouts().count, 1, type)
            XCTAssertNotEqual(try layouts(), first, "\(type), the marker moves")

            let moved = try layouts()
            merge(ec, type, ["itemStyle": ["color": "#ff0000"], "lineStyle": ["color": "#ff0000"]])
            XCTAssertEqual(try layouts(), moved, "\(type), the data stays")
            XCTAssertEqual(marker(ec, type)?.get(["itemStyle", "color"]) as? String, "#ff0000", type)

            merge(ec, type, ["data": [item(type, 5), item(type, 12)]])
            XCTAssertEqual(try layouts(), first + moved, type)

            merge(ec, type, ["data": [Any]()])
            XCTAssertEqual(try layouts(), [], type)
        }
    }

    /// `fillLabel` runs once, when the marker is created, and it changes the option of the series.
    func testLabelOfTheFirstDataIsEmphasised() throws {
        let ec = chart("markPoint", ["data": [["yAxis": 5, "xAxis": 1, "label": ["show": true]]]])
        func show(_ option: Any?) -> Bool? {
            let data = (option as? Option)?["data"] as? [Option]
            return ((data?.first?["emphasis"] as? Option)?["label"] as? Option)?["show"] as? Bool
        }
        XCTAssertEqual(show(marker(ec, "markPoint")?.option), true)
        XCTAssertEqual(show(ec.getModel()?.getSeriesByIndex(0)?.get("markPoint")), true)
        merge(ec, "markPoint", ["symbolSize": 20])
        XCTAssertEqual(show(marker(ec, "markPoint")?.option), true)
    }
}
