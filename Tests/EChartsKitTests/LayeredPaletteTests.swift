import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// `colorLayer` gives the smallest palette that has more colors than there are items. Expected colors from echarts.js.
final class LayeredPaletteTests: XCTestCase {
    func testColorsComeFromTheLayerWithEnoughColors() {
        let chart = ECharts(width: 400, height: 300)
        defer { chart.dispose() }
        let bars: [[String: Any]] = [1, 2, 3].map { ["type": "bar", "data": [$0]] }
        let pie: [String: Any] = ["type": "pie", "data": [1, 2, 3, 4].map { ["value": $0, "name": "n\($0)"] as [String: Any] }]
        chart.setOption([
            "animation": false,
            "colorLayer": [["#111111", "#222222"], ["#aaaaaa", "#bbbbbb", "#cccccc", "#dddddd", "#eeeeee"]],
            "xAxis": ["data": ["a"]], "yAxis": [String: Any](), "series": bars + [pie]
        ])
        func fill(_ style: Any?) -> String {
            let value = (style as? [String: Any])?["fill"]
            if let color = value as? EChartsKit.ZRColor, case let .color(text) = color { return text }
            return String(describing: value)
        }
        let model = chart.getModel()!
        XCTAssertEqual([0, 1, 2].map { fill(model.getSeriesByIndex($0)!.getData().getVisual("style")) }, ["#aaaaaa", "#bbbbbb", "#cccccc"])
        let slices = model.getSeriesByIndex(3)!.getData()
        XCTAssertEqual((0..<4).map { fill(slices.getItemVisual($0, "style")) }, ["#aaaaaa", "#bbbbbb", "#cccccc", "#dddddd"])
    }
}
