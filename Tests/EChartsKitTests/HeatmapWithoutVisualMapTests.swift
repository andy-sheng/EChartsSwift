import XCTest
import ZRenderKit
@testable import EChartsKit

/// The production build of upstream draws the cells of a heatmap without a visualMap in the color of the
/// series. Only its development build throws.
final class HeatmapWithoutVisualMapTests: XCTestCase {
    func testCellsAreDrawn() {
        let chart = EChartsView(width: 400, height: 300)
        chart.setOption([
            "animation": false,
            "color": ["#123456"],
            "xAxis": ["type": "category", "data": ["a", "b"]] as [String: Any],
            "yAxis": ["type": "category", "data": ["c", "d"]] as [String: Any],
            "series": [["type": "heatmap", "data": [[0.0, 0.0, 1.0], [1.0, 1.0, 2.0]]] as [String: Any]] as [Any]
        ])
        let data = chart.ec.getModel()!.getSeriesByIndex(0)!.getData()
        let cells = (0..<data.count()).compactMap { data.getItemGraphicEl($0) as? Displayable }
        XCTAssertEqual(cells.count, 2)
        for cell in cells {
            guard case .string(let color)? = (cell as? Path)?.pathStyle.fill else { return XCTFail("no color") }
            XCTAssertEqual(color, "#123456")
        }
        chart.dispose()
    }
}
