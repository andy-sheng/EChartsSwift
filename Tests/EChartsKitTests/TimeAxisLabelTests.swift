import XCTest
import ZRenderKit
@testable import EChartsKit

/// The values are those of echarts.js.
final class TimeAxisLabelTests: XCTestCase {
    /// `new Date(ms)` cuts a fraction of a millisecond off.
    func testFractionOfAMillisecond() {
        let start = 1577836800000.0
        let cases: [(Double, Double, [String])] = [
            (start + 0.6, start + 4000.7, ["00 000", "01 000", "02 000", "03 000", "04 000", "04 000"]),
            (start + 0.6, start + 9.7, ["00 000", "00 002", "00 004", "00 006", "00 008", "00 009"]),
            (-2000.6, 3000.3, ["58 000", "00 000", "03 000"]),
            (-3.6, 4.3, ["59 997", "00 000", "00 004"])
        ]
        for (first, last, expected) in cases {
            let chart = EChartsView(width: 600, height: 300)
            chart.setOption([
                "animation": false, "useUTC": true,
                "xAxis": ["type": "time", "axisLabel": [
                    "showMinLabel": true, "showMaxLabel": true, "hideOverlap": false, "formatter": "{ss} {SSS}"
                ] as [String: Any]] as [String: Any],
                "yAxis": ["show": false],
                "series": [["type": "line", "data": [[first, 1.0], [last, 2.0]]] as [String: Any]]
            ])
            let axis = (chart.ec.getModel()!.getComponent("xAxis") as? CartesianAxisModel)?.axis as? Axis2D
            XCTAssertEqual(axis?.getViewLabels().map { $0.formattedLabel }, expected)
            chart.dispose()
        }
    }

    /// The default labels of a time axis are rich text. The space for them is that of the text, without
    /// the markup.
    func testSpaceForTheLabels() throws {
        let day = 24.0 * 3600 * 1000
        let data = (0..<6).map { [Double($0) * 100, 1577836800000 + Double($0) * 20 * day] }
        let cases: [([String: Any], Double)] = [
            (["containLabel": true], 0),
            (["outerBoundsMode": "same", "outerBoundsContain": "axisLabel"], 3)
        ]
        for (grid, edge) in cases {
            let chart = EChartsView(width: 600, height: 400)
            chart.setOption([
                "animation": false, "useUTC": true,
                "grid": grid.merging(["left": 0.0, "right": 0.0, "top": 0.0, "bottom": 0.0]) { $1 },
                "xAxis": ["type": "value"], "yAxis": ["type": "time"],
                "series": [["type": "line", "data": data] as [String: Any]]
            ])
            var labels: [String: Double] = [:]
            for case let text as TSpan in chart.zr.storage.getDisplayList(true) {
                labels[text.tspanStyle.text ?? ""] = text.getBoundingRect().map {
                    let rect = $0.clone()
                    if let transform = text.transform { rect.applyTransform(transform) }
                    return rect.x
                }
            }
            // The widest label.
            XCTAssertEqual(try XCTUnwrap(labels["2020"]), edge, accuracy: 0.5, "\(grid)")
            chart.dispose()
        }
    }
}
