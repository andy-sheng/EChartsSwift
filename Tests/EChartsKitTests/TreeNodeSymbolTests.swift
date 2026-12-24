import XCTest
@testable import ZRenderKit
@testable import EChartsKit

/// A node of a tree has its edge and its label whatever its symbol is. The expected values are those of echarts.js.
final class TreeNodeSymbolTests: XCTestCase {

    private func tree(_ symbol: String, leaf: String = "") -> EChartsView {
        return jsonChart("""
        {"animation":false,"series":[{"type":"tree","symbol":"\(symbol)","label":{"show":true},"data":[
         {"name":"r","children":[{"name":"x","children":[{"name":"x1","value":1},{"name":"x2","value":2}]},
          {"name":"y","value":3\(leaf)}]}]}]}
        """)
    }

    private func check(_ chart: EChartsView, sizes: [Double], _ message: String) {
        let items = scene(chart)
        XCTAssertEqual(items.count, 14, message)
        assertRects(items.filter { $0.el is BezierCurve }, [
            [69.5, 175.8, 233, 48.4], [297.5, 132.4, 233, 48.4], [297.5, 175.8, 233, 48.4], [69.5, 219.2, 233, 48.4]
        ], message)
        XCTAssertEqual(items.compactMap { $0.text }.sorted(), ["r", "x", "x1", "x2", "y"], message)
        let symbols = items.filter { $0.el.z2 == 100 && $0.text == nil }
        XCTAssertEqual(symbols.map { $0.rect.width }.sorted(), sizes, message)
    }

    func testNodesWithoutASymbol() {
        let all = tree("none")
        defer { all.dispose() }
        check(all, sizes: [0, 0, 0, 0, 0], "no node has a symbol")

        let leaf = tree("emptyCircle", leaf: #","symbol":"none""#)
        defer { leaf.dispose() }
        check(leaf, sizes: [0, 9, 9, 9, 9], "a leaf has no symbol")
    }

    func testChangingTheSymbolLeavesNothingBehind() {
        let chart = tree("circle")
        defer { chart.dispose() }
        check(chart, sizes: [7, 7, 7, 7, 7], "circle")
        for symbol in ["rect", "none", "circle"] {
            chart.setOption(jsonOption(#"{"series":[{"symbol":"\#(symbol)"}]}"#))
            check(chart, sizes: [Double](repeating: symbol == "none" ? 0 : 7, count: 5), symbol)
        }
    }
}
