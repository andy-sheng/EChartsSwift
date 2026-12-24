import XCTest
@testable import ZRenderKit
@testable import EChartsKit

/// The expected values are those of echarts.js.
final class AxisGeometryTests: XCTestCase {

    /// The arrow is at the end of the axis line, whichever way the axis runs on the screen.
    func testArrowOfTheAxisLine() {
        let arrow = #""axisLine":{"show":true,"symbol":["none","arrow"]}"#
        let bars = #""series":[{"type":"bar","data":[1,5]}]"#
        let cases: [(String, String, [[Double]])] = [
            ("inverse y axis on the right",
             #"{"xAxis":{"type":"category","data":["a","b"]},"yAxis":{"position":"right","inverse":true,\#(arrow)},\#(bars)}"#,
             [[533.3, 65, 13.3, 15]]),
            ("inverse second y axis", """
             {"xAxis":{"type":"category","data":["a","b"]},"yAxis":[{},{"inverse":true,\(arrow)}],
              "series":[{"type":"bar","data":[1,5]},{"type":"bar","yAxisIndex":1,"data":[1,5]}]}
             """, [[533.3, 65, 13.3, 15]]),
            ("inverse x axis",
             #"{"yAxis":{},"xAxis":{"inverse":true,\#(arrow)},"series":[{"type":"scatter","data":[[1,1],[2,5]]}]}"#,
             [[525, 313.3, 15, 13.3]]),
            ("parallel", """
             {"parallelAxis":[{"dim":0,\(arrow)},{"dim":1,"inverse":true,\(arrow)},{"dim":2,\(arrow)}],
              "series":[{"type":"parallel","data":[[1,2,3],[3,1,2]]}]}
             """, [[73.3, 60, 13.3, 15], [293.3, 60, 13.3, 15], [513.3, 60, 13.3, 15]]),
            ("radius axis to the left", """
             {"polar":{},"angleAxis":{"startAngle":180},"radiusAxis":{"axisLine":{"symbol":["arrow"]}},
              "series":[{"type":"line","coordinateSystem":"polar","data":[[1,1],[2,5]]}]}
             """, [[285, 193.3, 15, 13.3]])
        ]
        for (name, option, expected) in cases {
            let chart = jsonChart(option)
            defer { chart.dispose() }
            // AxisBuilder: z2 of the axis line + 10.
            assertRects(scene(chart).filter { $0.el.z2 == 11 }, expected, name)
        }
    }

    /// The labels of a vertical axis need room for their height, not for their width.
    func testLabelsOfAVerticalParallelAxis() {
        let chart = jsonChart("""
        {"animation":false,"parallelAxis":[
          {"type":"category","dim":0,"data":["2024-01-02","2024-01-04","2024-01-06","2024-01-07"]},{"dim":1}],
         "series":[{"type":"parallel","data":[["2024-01-02",3]]}]}
        """)
        defer { chart.dispose() }
        XCTAssertEqual(
            texts(chart) { $0.hasPrefix("2024") }, ["2024-01-07", "2024-01-06", "2024-01-04", "2024-01-02"]
        )
    }

    func testLabelsOfAVerticalSingleAxis() {
        let categories = (0..<30).map { "\"category-\($0)\"" }.joined(separator: ",")
        for position in ["right", "left"] {
            let chart = jsonChart("""
            {"animation":false,"singleAxis":{"type":"category","orient":"vertical","position":"\(position)",
              "left":100,"right":100,"data":[\(categories)]},
             "series":[{"type":"scatter","coordinateSystem":"singleAxis","data":[[0,1]]}]}
            """)
            defer { chart.dispose() }
            XCTAssertEqual(
                texts(chart) { $0.hasPrefix("category") },
                stride(from: 28, through: 0, by: -2).map { "category-\($0)" }, position
            )
        }
    }

    /// The zigzag lines across the plot. A break has two of them when it has a gap.
    private func breakLines(_ yAxis: String) -> [SceneItem] {
        let chart = jsonChart("""
        {"animation":false,"xAxis":{},"yAxis":[{\(yAxis)}],"series":[{"type":"scatter","data":[[1,1],[2,5]]}]}
        """)
        defer { chart.dispose() }
        let lines = scene(chart).filter { $0.el is Polyline }
        let across = lines.filter { $0.rect.width > 100 }
        if across.isEmpty { XCTAssertTrue(lines.isEmpty, "a marker on the axis line without a break") }
        return across
    }

    func testBreaksAreDrawnInsideTheExtentOfTheAxis() {
        let breaks = #""breaks":[{"start":30,"end":80}]"#
        assertRects(breakLines(breaks), [], "outside")
        assertRects(breakLines(#""min":0,"max":100,"# + breaks), [[87.5, 161, 455, 13]], "inside")
        assertRects(breakLines(#""min":0,"max":50,"# + breaks), [[87.5, 59, 455, 13]], "cut off")
        assertRects(
            breakLines(#""min":0,"max":100,"breaks":[{"start":10,"end":20,"gap":5},{"start":120,"end":150,"gap":5}]"#),
            [[87.5, 273, 455, 13], [87.5, 287, 455, 13]], "one of two"
        )
    }

    func testBreaksOfALogAxis() {
        assertRects(
            breakLines(#""type":"log","min":1,"max":1000,"breaks":[{"start":20,"end":500}]"#),
            [[87.5, 107, 455, 13]], "inside"
        )
        assertRects(
            breakLines(#""type":"log","min":1,"max":100,"breaks":[{"start":20,"end":500}]"#),
            [[87.5, 59, 455, 13]], "cut off"
        )
        assertRects(
            breakLines(#""type":"log","min":1,"max":100,"breaks":[{"start":200,"end":500}]"#), [], "outside"
        )
    }

    /// The names have to follow the bars. With these grids the labels are already measured, and cached, before the
    /// bars are sorted.
    func testNamesFollowTheBarsOfARealtimeSort() throws {
        let grids = [
            #"{"left":50,"right":50,"top":40,"bottom":40,"containLabel":true}"#,
            #"{"left":50,"right":50,"top":40,"bottom":40,"outerBoundsMode":"none"}"#,
            #"{"left":5,"right":5,"top":5,"bottom":5}"#
        ]
        for grid in grids {
            let chart = jsonChart("""
            {"animationDuration":0,"animationDurationUpdate":40,"grid":\(grid),"xAxis":{"show":false},
             "yAxis":{"type":"category","data":["a","b","c","d"],"inverse":true,"animationDuration":0,
              "animationDurationUpdate":40},
             "series":[{"type":"bar","realtimeSort":true,"data":[10,20,30,40]}]}
            """)
            defer { chart.dispose() }
            let names = ["a", "b", "c", "d"]
            func bars() throws -> [String] {
                let data = try XCTUnwrap(chart.ec.getModel()?.getSeriesByIndex(0)).getData()
                return (0..<4).sorted {
                    let first = (data.getItemGraphicEl($0) as? Rect)?.shape as? RectShape
                    let second = (data.getItemGraphicEl($1) as? Rect)?.shape as? RectShape
                    return (first?.y ?? 0) < (second?.y ?? 0)
                }.map { names[$0] }
            }
            func check(_ expected: [String]) throws {
                let end = Date().addingTimeInterval(5)
                while try bars() != expected || texts(chart, where: names.contains) != expected, Date() < end {
                    chart.zr.animation.update()
                    RunLoop.main.run(until: Date().addingTimeInterval(0.005))
                }
                XCTAssertEqual(try bars(), expected, "bars, \(grid)")
                XCTAssertEqual(texts(chart, where: names.contains), expected, "names, \(grid)")
            }
            try check(["d", "c", "b", "a"])
            chart.setOption(jsonOption(#"{"series":[{"data":[40,30,2,1]}]}"#))
            try check(["a", "b", "c", "d"])
            chart.setOption(jsonOption(#"{"series":[{"data":[5,30,2,50]}]}"#))
            try check(["d", "b", "a", "c"])
        }
    }
}
