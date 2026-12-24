import XCTest
import ZRenderKit
@testable import EChartsKit

final class EChartsSmokeTests: XCTestCase {

    /// The complete update cycle of a bar chart: model, coordinate system, axis views, series view.
    func testBarChartCycleRunsAndEmitsAxisElements() throws {
        let ec = ECharts(width: 400, height: 300)

        ec.setOption([
            "animation": false,
            "grid": ["left": 50.0, "top": 20.0, "width": 300.0, "height": 200.0] as [String: Any],
            "xAxis": ["type": "category", "data": ["A", "B", "C", "D"]] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "series": [["type": "bar", "data": [10.0, 20.0, 30.0, 40.0]] as [String: Any]]
        ])

        XCTAssertNotNil(ec.getModel()?.getComponent("grid", 0), "grid model was instantiated")

        var texts: Set<String> = []
        _ = ec.getRoot().traverse { el in
            if let text = (el as? ZRText)?.textStyle?.text { texts.insert(text) }
            return false
        }
        XCTAssertTrue(texts.isSuperset(of: ["A", "B", "C", "D", "0", "40"]), "axis labels: \(texts)")

        let data = try XCTUnwrap(ec.getModel()?.getSeriesByType("bar").first).getData()
        let heights = try (0..<data.count()).map { idx -> Double in
            let bar = try XCTUnwrap(data.getItemGraphicEl(idx) as? Path, "no bar for item \(idx)")
            return try XCTUnwrap(bar.shape as? RectShape).height
        }
        // y axis 0…40 over 200px, the bars grow upwards from the bottom.
        XCTAssertEqual(heights, [-50, -100, -150, -200])
    }
}
