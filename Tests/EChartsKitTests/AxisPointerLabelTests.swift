import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// The label of an axis pointer rounds the value to the precision of the axis.
final class AxisPointerLabelTests: XCTestCase {
    private func labels(_ chart: EChartsView, _ x: Double, _ y: Double) -> [String] {
        chart._injectPointerForTest(type: "mousemove", zrX: x, zrY: y)
        return chart.zr.storage.getDisplayList(true).compactMap { ($0 as? TSpan).flatMap { $0.z == 50 ? $0.tspanStyle.text : nil } }
    }

    func testLogAxis() {
        for precision in [nil, "auto", 2.0] as [Any?] {
            let axisPointer: [String: Any] = [
                "show": true, "label": precision.map { ["precision": $0] } ?? [:] as [String: Any]
            ]
            let chart = EChartsView(width: 400, height: 300)
            chart.setOption([
                "animation": false,
                "grid": ["left": 50.0, "right": 50.0, "top": 50.0, "bottom": 50.0],
                "tooltip": ["trigger": "axis", "axisPointer": ["type": "cross"], "showContent": false] as [String: Any],
                "xAxis": ["type": "log", "axisPointer": axisPointer] as [String: Any],
                "yAxis": ["type": "log", "logBase": 2.0, "axisPointer": axisPointer] as [String: Any],
                "series": [[
                    "type": "line", "data": [[1.0, 3.0], [7.0, 9.0], [90.0, 33.0], [812.5, 1000.0]]
                ] as [String: Any]]
            ])
            _ = chart.zr.storage.getDisplayList(true)
            XCTAssertEqual(labels(chart, 133, 97), ["236.39", "7.00"])
            XCTAssertEqual(labels(chart, 211, 190), ["13.00", "90.00"])
            XCTAssertEqual(labels(chart, 340, 60), ["749.61", "812.50"])
            chart.dispose()
        }
    }
}
