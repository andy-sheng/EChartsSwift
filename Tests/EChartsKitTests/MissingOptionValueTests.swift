import XCTest
@testable import ZRenderKit
@testable import EChartsKit

/// Options that leave out a value the engine asks for. The expected values are those of echarts.js.
final class MissingOptionValueTests: XCTestCase {

    /// A JSON option has `null` for a value that is not set.
    func testAnimationThatIsNullIsThatOfTheParent() throws {
        let chart = jsonChart("""
        {"xAxis":{"animation":null,"type":"category","data":["a"]},"yAxis":{"animation":false},
         "legend":{"animation":null},
         "series":[{"type":"bar","animation":null,"data":[1]},{"type":"bar","animation":false,"data":[1]}]}
        """)
        defer { chart.dispose() }
        let model = try XCTUnwrap(chart.ec.getModel())
        XCTAssertEqual(model.getComponent("xAxis")?.isAnimationEnabled(), true)
        XCTAssertEqual(model.getComponent("yAxis")?.isAnimationEnabled(), false)
        XCTAssertEqual(model.getComponent("legend")?.isAnimationEnabled(), true)
        XCTAssertEqual(model.getSeriesByIndex(0)?.isAnimationEnabled(), true)
        XCTAssertEqual(model.getSeriesByIndex(1)?.isAnimationEnabled(), false)
    }

    /// Series of one type share the index into the palette, also when one of them has a shorter list of its own.
    func testMoreColorsAreUsedThanTheSeriesHas() throws {
        for type in ["pie", "funnel"] {
            let chart = jsonChart("""
            {"animation":false,"legend":{},"series":[
             {"type":"\(type)","data":[{"name":"a","value":1},{"name":"b","value":2},{"name":"c","value":3}]},
             {"type":"\(type)","color":["#f00","#0f0"],"data":[{"name":"d","value":1},{"name":"e","value":2}]}]}
            """)
            defer { chart.dispose() }
            func fills() throws -> [String?] {
                return try [0.0, 1.0].flatMap { i -> [String?] in
                    let data = try XCTUnwrap(chart.ec.getModel()?.getSeriesByIndex(i)).getData()
                    return (0..<data.count()).map {
                        SceneItem.color((data.getItemGraphicEl($0) as? Path)?.pathStyle?.fill)
                    }
                }
            }
            XCTAssertEqual(try fills(), ["#5070dd", "#b6d634", "#505372", nil, "#f00"], type)
            chart.setOption(jsonOption("""
            {"series":[{},{"data":[{"name":"d","value":1},{"name":"e","value":2},{"name":"f","value":2},
             {"name":"g","value":2}]}]}
            """))
            XCTAssertEqual(try fills(), ["#5070dd", "#b6d634", "#505372", nil, "#f00", "#0f0", "#f00"], type)
        }
    }

    func testMoreCategoriesOrSectorsThanColors() {
        func series(_ type: String, _ i: Int) -> [String: Any] {
            var series: [String: Any] = ["type": type, "layout": "none"]
            if i == 1 { series["color"] = ["#f00"] }
            let names = i == 0 ? ["a", "b", "c"] : ["d", "e", "f"]
            series["data"] = names.enumerated().map { k, name -> [String: Any] in
                ["name": name, "value": 1, "x": k, "y": k, "category": k]
            }
            if type == "graph" { series["categories"] = names.map { ["name": $0] } }
            return series
        }
        for type in ["graph", "sunburst"] {
            let chart = EChartsView(width: 600, height: 400)
            defer { chart.dispose() }
            chart.setOption(["animation": false, "series": [series(type, 0), series(type, 1)]])
            let fills = scene(chart).filter { $0.text == nil }.map { $0.fill }
            XCTAssertEqual(fills, ["#5070dd", "#b6d634", "#505372", nil, "#f00", "#f00"], type)
        }
    }

    private func withoutValueDimension(_ type: String, _ more: String = "") -> EChartsView {
        return jsonChart("""
        {"animation":false,"dataset":{"source":[["c","v"],["a",1],["b",2]]},
         "series":[{"type":"\(type)","encode":{"x":"c","y":"v"}\(more)}]}
        """)
    }

    func testPieWithoutAValueDimension() {
        let chart = withoutValueDimension("pie")
        defer { chart.dispose() }
        assertRects(scene(chart), [[0, 0, 0, 0], [0, 0, 0, 0]])
        chart.setOption(jsonOption(#"{"series":[{"encode":{"itemName":"c","value":"v"}}]}"#))
        assertRects(scene(chart).filter { $0.el is Sector }, [[300, 100, 100, 150], [200, 100, 186.6, 200]])
    }

    func testFunnelWithoutAValueDimension() {
        let chart = withoutValueDimension("funnel")
        defer { chart.dispose() }
        // All values are 0. The first item is the lower one: the sort compares the indices.
        let items = scene(chart).filter { $0.el is ZRenderKit.Polygon }
        assertRects(items, [[299.5, 197, 1, 138.5], [299.5, 59.5, 1, 138.5]])
        XCTAssertEqual(items.map { $0.fill }, ["#5070dd", "#b6d634"])
        XCTAssertEqual(scene(chart).filter { $0.el is Polyline }.count, 2, "label lines")

        let horizontal = withoutValueDimension("funnel", #","orient":"horizontal","minSize":"10%","sort":"none""#)
        defer { horizontal.dispose() }
        assertRects(
            scene(horizontal).filter { $0.el is ZRenderKit.Polygon }, [[79.5, 183.3, 221, 28.5], [299.5, 183.3, 221, 28.5]]
        )
    }

    /// An object row of a dataset may lack the key of the category.
    func testARowWithoutACategoryHasNoAxisLabel() throws {
        let chart = jsonChart("""
        {"animation":false,"xAxis":{"type":"category"},"yAxis":{"axisLabel":{"show":false}},
         "dataset":{"source":[{"p":"a","v":1},{"v":2},{"p":"c","v":3}]},"series":[{"type":"bar"}]}
        """)
        defer { chart.dispose() }
        XCTAssertEqual(texts(chart) { _ in true }, ["a", "c"])
        let data = try XCTUnwrap(chart.ec.getModel()?.getSeriesByIndex(0)).getData()
        XCTAssertEqual(data.count(), 3)
    }
}
