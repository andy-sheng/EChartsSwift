// The categories of a graph: their styles, the legend that toggles them, and nodes with a category that does not exist.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class GraphCategoryTests: XCTestCase {

    private typealias Option = [String: Any]

    private func graph(_ categories: [Any], _ series: Option = [:]) -> ECharts {
        let ec = ECharts(width: 400, height: 300)
        let nodes: [Option] = categories.enumerated().map { i, category in
            ["name": "n\(i)", "category": category, "x": Double(i * i) * 10, "y": Double(i) * 10]
        }
        let base: Option = [
            "type": "graph", "categories": [["name": "a", "itemStyle": ["color": "#111111"]], ["name": "b", "itemStyle": ["color": "#222222"]]],
            "data": nodes, "links": [["source": "n0", "target": "n1"]]
        ]
        ec.setOption(["animation": false, "legend": ["data": ["a", "b"]], "series": [base.merging(series) { $1 }]])
        return ec
    }

    private func data(_ ec: ECharts) throws -> SeriesData {
        return try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)).getData()
    }

    private func positions(_ ec: ECharts) throws -> [String: [Double]] {
        let data = try self.data(ec)
        return try (0..<data.count()).reduce(into: [:]) { result, i in
            let el = try XCTUnwrap(data.getItemGraphicEl(i))
            let m = try XCTUnwrap(el.getComputedTransform())
            result[data.getName(i)] = [m[4], m[5]].map { ($0 * 1e6).rounded() / 1e6 }
        }
    }

    private func toggle(_ ec: ECharts) {
        var payload = Payload(type: "legendToggleSelect")
        payload.other["name"] = "b"
        ec.dispatchAction(payload)
    }

    /// As in a JS list, an index that is not there finds no category.
    func testCategoryThatDoesNotExist() throws {
        let categories: [Any] = [0.0, "b", "0", 5.0, -1.0, 0.5, Double.nan, 1e300, NSNull(), "zz", [0.0], true]
        for layout in ["none", "circular", "force"] {
            let ec = graph(categories, ["layout": layout])
            let data = try self.data(ec)
            // The legend hides a node with the index of a missing category, but not one without a category.
            let shown = (0..<data.count()).map { data.getRawIndex($0) }
            XCTAssertEqual(shown.prefix(2), [0, 1], layout)
            XCTAssertTrue(shown.contains(8), layout)
            XCTAssertFalse(shown.contains(3), layout)
            let colors = shown.prefix(2).indices.map { (data.getItemVisual($0, "style") as? Option)?["fill"] as? String }
            XCTAssertEqual(colors, ["#111111", "#222222"], layout)
        }
    }

    func testTogglingTheLegendKeepsTheOtherNodesInPlace() throws {
        for layout in ["none", "circular"] {
            let ec = graph([0.0, 0.0, 1.0, 1.0, 0.0], ["layout": layout])
            let before = try positions(ec)
            toggle(ec)
            let after = try positions(ec)
            XCTAssertEqual(after.count, 3, layout)
            if layout == "none" {
                for (name, position) in after { XCTAssertEqual(position, before[name], name) }
            }
            toggle(ec)
            XCTAssertEqual(try positions(ec), before, layout)
        }
    }
}
