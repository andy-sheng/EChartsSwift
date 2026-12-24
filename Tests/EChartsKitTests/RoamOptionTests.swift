import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// `zoom` and `center` are options of a tree and a sankey series, also when nobody has roamed yet.
final class RoamOptionTests: XCTestCase {
    private func chart(_ type: String, _ roam: [String: Any]) -> ECharts {
        var series: [String: Any] = type == "tree"
            ? ["data": [["name": "r", "children": [["name": "a"], ["name": "b"]]] as [String: Any]]]
            : ["data": [["name": "n"], ["name": "m"]], "links": [["source": "n", "target": "m", "value": 1] as [String: Any]]]
        series["type"] = type
        series["roam"] = true
        series.merge(roam) { $1 }
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(["animation": false, "series": [series]])
        return ec
    }

    /// The horizontal extent of all paths.
    private func extent(_ ec: ECharts) -> (start: Double, width: Double) {
        var start = Double.infinity
        var end = -Double.infinity
        for path in ec.getStorage().getDisplayList(true) where path is Path {
            guard let rect = path.getBoundingRect()?.clone() else { continue }
            if let transform = path.getComputedTransform() { rect.applyTransform(transform) }
            start = min(start, rect.x)
            end = max(end, rect.x + rect.width)
        }
        return (start, end - start)
    }

    func testZoom() {
        for type in ["tree", "sankey"] {
            let plain = extent(chart(type, [:]))
            let zoomed = chart(type, ["zoom": 2])
            // The nodes of a tree keep their size.
            XCTAssertEqual(extent(zoomed).width, plain.width * 2, accuracy: 10, type)

            let changed = chart(type, [:])
            changed.setOption(["series": [["zoom": 2]]])
            XCTAssertEqual(extent(changed).width, extent(zoomed).width, accuracy: 0.5, type)
            changed.setOption(["series": [["zoom": 1]]])
            XCTAssertEqual(extent(changed).width, plain.width, accuracy: 0.5, type)
        }
    }

    func testCenter() {
        for type in ["tree", "sankey"] {
            let plain = extent(chart(type, [:]))
            let moved = extent(chart(type, ["center": ["0%", "50%"]]))
            XCTAssertGreaterThan(moved.start, plain.start + 50, type)
            XCTAssertEqual(moved.width, plain.width, accuracy: 0.5, type)
        }
    }
}
