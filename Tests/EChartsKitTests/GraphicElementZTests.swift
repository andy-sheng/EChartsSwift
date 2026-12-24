import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// `z`, `z2`, `zlevel` and `cursor` of a graphic element stay when an update does not mention them.
final class GraphicElementZTests: XCTestCase {
    private func elements(_ chart: EChartsView) -> [String] {
        return chart.zr.storage.getDisplayList(true).map { "\($0.z) \($0.z2) \($0.cursor)" }.sorted()
    }

    private func rect(_ id: String, _ other: [String: Any] = [:]) -> [String: Any] {
        return [
            "type": "rect", "id": id, "shape": ["x": 10.0, "y": 10.0, "width": 50.0, "height": 40.0]
        ].merging(other) { $1 }
    }

    func testMerge() {
        let chart = EChartsView(width: 400, height: 300)
        chart.setOption(["graphic": ["elements": [rect("r", ["z": 7.0, "z2": 5.0, "cursor": "move"]), rect("c")]]])
        XCTAssertEqual(elements(chart), ["0.0 0.0 pointer", "7.0 5.0 move"])
        chart.setOption(["graphic": ["elements": [["id": "r", "style": ["fill": "blue"]] as [String: Any]]]])
        XCTAssertEqual(elements(chart), ["0.0 0.0 pointer", "7.0 5.0 move"])
        chart.setOption(["graphic": ["elements": [
            ["id": "r", "z": NSNull(), "z2": NSNull(), "cursor": NSNull()] as [String: Any]
        ]]])
        XCTAssertEqual(elements(chart), ["0.0 0.0 pointer", "0.0 0.0 pointer"])
        chart.dispose()
    }

    /// An element always has a z, so the one of the component is not used.
    func testZOfTheComponent() {
        let chart = EChartsView(width: 400, height: 300)
        chart.setOption(["graphic": ["z": 20.0, "elements": [rect("r"), rect("q", ["z": 4.0])]] as [String: Any]])
        XCTAssertEqual(elements(chart), ["0.0 0.0 pointer", "4.0 0.0 pointer"])
        chart.dispose()
    }
}
