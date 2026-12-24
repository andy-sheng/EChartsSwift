import XCTest
@testable import ZRenderKit
@testable import EChartsKit

/// A link with a label of its own, and then an option without `data`: the nodes stay. The expected values are
/// those of echarts.js.
final class LinkLabelMergeTests: XCTestCase {

    private func graph(_ key: String) -> EChartsView {
        return jsonChart("""
        {"animation":false,"series":[{"type":"graph","layout":"none",
         "data":[{"name":"a","x":0,"y":0},{"name":"b","x":100,"y":50},{"name":"c","x":50,"y":100}],
         "\(key)":[{"source":"a","target":"b","label":{"show":true,"formatter":"X"}},{"source":"b","target":"c"}]}]}
        """)
    }

    private func nodes(_ chart: EChartsView) throws -> [String] {
        let data = try XCTUnwrap(chart.ec.getModel()?.getSeriesByIndex(0)).getData()
        return (0..<data.count()).map { data.getName($0) }
    }

    func testGraph() throws {
        for key in ["links", "edges"] {
            let chart = graph(key)
            defer { chart.dispose() }
            XCTAssertEqual(scene(chart).count, 6, key)

            chart.setOption(jsonOption(#"{"series":[{"symbolSize":20}]}"#))
            XCTAssertEqual(try nodes(chart), ["a", "b", "c"], key)
            let items = scene(chart)
            XCTAssertEqual(items.count, 6, key)
            assertRects(
                items.filter { $0.el.z2 == 100 && $0.text == nil },
                [[130, 30, 20, 20], [450, 190, 20, 20], [290, 350, 20, 20]], key
            )
            XCTAssertEqual(items.compactMap { $0.text }, ["X"], key)

            chart.setOption(jsonOption(
                #"{"series":[{"\#(key)":[{"source":"a","target":"b"},{"source":"b","target":"c"}]}]}"#
            ))
            XCTAssertEqual(try nodes(chart), ["a", "b", "c"], key)
            XCTAssertEqual(scene(chart).count, 5, "\(key), without the label")
        }
    }

    func testChord() throws {
        for key in ["links", "edges"] {
            let chart = jsonChart("""
            {"animation":false,"series":[{"type":"chord","data":[{"name":"a"},{"name":"b"},{"name":"c"}],
             "\(key)":[{"source":"a","target":"b","value":3,"label":{"show":true}},
              {"source":"b","target":"c","value":2}]}]}
            """)
            defer { chart.dispose() }
            XCTAssertEqual(scene(chart).count, 8, key)

            chart.setOption(jsonOption(#"{"series":[{"padAngle":5}]}"#))
            XCTAssertEqual(try nodes(chart), ["a", "b", "c"], key)
            XCTAssertEqual(scene(chart).count, 8, key)
            assertRects(
                scene(chart).filter { $0.el is Sector },
                [[300, 40.1, 160, 196.2], [140, 170.3, 310.3, 189.7], [147.5, 41.1, 140.3, 120.3]], key
            )
        }
    }
}
