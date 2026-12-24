import XCTest
@testable import ZRenderKit
@testable import EChartsKit

/// The expected values are those of echarts.js.
final class SeriesClipTests: XCTestCase {

    /// The rect that reveals the lines at the start is removed when they are shown, at once without animation.
    func testParallelLinesAreNotClippedAfterAResize() throws {
        let chart = jsonChart("""
        {"animation":false,"parallelAxis":[{"dim":0},{"dim":1},{"dim":2}],
         "series":[{"type":"parallel","data":[[1,2,3],[3,1,2]]}]}
        """)
        defer { chart.dispose() }
        let nextTurn = expectation(description: "next turn of the main queue")
        DispatchQueue.main.async { nextTurn.fulfill() }
        wait(for: [nextTurn], timeout: 10)

        var size = ZRenderResizeOpt()
        size.width = 900
        size.height = 600
        chart.resize(size)
        let lines = scene(chart).filter { $0.el is Polyline }
        assertRects(lines, [[77.5, 57.5, 745, 325], [77.5, 57.5, 745, 245]])
        for line in lines { XCTAssertEqual(line.el.__clipPaths?.count ?? 0, 0) }
    }

    /// The radius of the first point is outside of the axis.
    func testPointsOutsideOfAPolarAreNotDrawn() throws {
        for type in ["scatter", "effectScatter"] {
            let chart = jsonChart("""
            {"animation":false,"polar":{},"angleAxis":{},"radiusAxis":{"max":100},
             "series":[{"type":"\(type)","coordinateSystem":"polar","data":[[376,2],[50,1]]}]}
            """)
            defer { chart.dispose() }
            func points() throws -> [[Double]] {
                let data = try XCTUnwrap(chart.ec.getModel()?.getSeriesByIndex(0)).getData()
                return (0..<data.count()).compactMap { i in
                    data.getItemGraphicEl(i).map { [$0.x.rounded(), $0.y.rounded()] }
                }
            }
            XCTAssertEqual(try points(), [[300, 280]], type)
            chart.setOption(jsonOption(#"{"series":[{"clip":false}]}"#))
            XCTAssertEqual(try points(), [[300, -402], [300, 280]], type)
        }
    }
}
