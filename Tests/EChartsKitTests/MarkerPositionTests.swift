import XCTest
@testable import ZRenderKit
@testable import EChartsKit

/// The ways to give the position of a marker, on every coordinate system. The expected values are those of
/// echarts.js: the number of elements of the whole chart, and the rects of the markers. Where echarts.js throws, the
/// chart only has to survive.
final class MarkerPositionTests: XCTestCase {

    private func grid(_ marker: String, _ type: String = "line") -> EChartsView {
        return jsonChart("""
        {"animation":false,"grid":{"left":50,"right":50,"top":50,"bottom":50},
         "xAxis":{"type":"category","data":["a","b","c","d"]},"yAxis":{},
         "series":[{"type":"\(type)","data":[1,2,3,4],\(marker)}]}
        """)
    }

    private func polar(_ marker: String) -> EChartsView {
        return jsonChart("""
        {"animation":false,"polar":{},"angleAxis":{"type":"value","min":0,"max":360},"radiusAxis":{"min":0,"max":10},
         "series":[{"type":"line","coordinateSystem":"polar","data":[[1,10],[5,100],[9,300]],\(marker)}]}
        """)
    }

    private func singleAxis(_ marker: String) -> EChartsView {
        return jsonChart("""
        {"animation":false,"singleAxis":{"type":"value","min":0,"max":10},
         "series":[{"type":"scatter","coordinateSystem":"singleAxis","data":[[1],[5],[9]],\(marker)}]}
        """)
    }

    private func calendar(_ marker: String) -> EChartsView {
        return jsonChart("""
        {"animation":false,"calendar":{"range":"2020-01","dayLabel":{"show":false},"monthLabel":{"show":false},
          "yearLabel":{"show":false}},
         "series":[{"type":"scatter","coordinateSystem":"calendar",
          "data":[["2020-01-05",1],["2020-01-15",2]],\(marker)}]}
        """)
    }

    private func check(
        _ chart: EChartsView, _ count: Int, _ expected: [[Double]], _ message: String,
        file: StaticString = #filePath, line: UInt = #line
    ) {
        defer { chart.dispose() }
        let items = scene(chart)
        XCTAssertEqual(items.count, count, message, file: file, line: line)
        for rect in expected {
            XCTAssertTrue(items.contains { $0.isAt(rect) }, "\(message): nothing at \(rect)", file: file, line: line)
        }
    }

    func testAreaInPixels() {
        let area = #""markArea":{"data":[[{"x":300,"y":60},{"x":340,"y":100}]]}"#
        check(grid(area), 21, [[300, 60, 40, 40]], "line")
        check(grid(area, "bar"), 20, [[300, 60, 40, 40]], "bar")
    }

    func testACoordWithoutAllItsEntries() {
        // Of a line and of an area the missing end is the end of the axis, a point is not drawn.
        let one = #"{"coord":["b"]}"#, other = #"{"coord":["c"]}"#, none = #"{"coord":[]}"#
        check(grid(#""markArea":{"data":[[\#(one),\#(other)]]}"#), 21, [[237.5, 50, 125, 300]], "one entry")
        check(grid(#""markArea":{"data":[[\#(one),\#(other)]]}"#, "bar"), 20, [[175, 50, 250, 300]], "one entry, bar")
        check(grid(#""markArea":{"data":[[\#(none),\#(none)]]}"#), 21, [[50, 50, 500, 300]], "no entry")
        check(
            grid(#""markArea":{"data":[[\#(one),{"coord":["c",2]}]]}"#), 21, [[237.5, 200, 125, 150]], "one corner"
        )
        check(grid(#""markLine":{"data":[[\#(one),\#(other)]]}"#), 20, [], "line, one entry")
        check(grid(#""markLine":{"data":[[\#(none),\#(none)]]}"#), 20, [], "line, no entry")
        check(grid(#""markPoint":{"data":[\#(one)]}"#), 20, [], "point, one entry")
        check(grid(#""markPoint":{"data":[\#(none)]}"#), 20, [], "point, no entry")
        check(grid(#""markPoint":{"data":[\#(one)]}"#, "bar"), 19, [], "point, one entry, bar")
    }

    func testPolar() {
        check(
            polar(#""markLine":{"data":[[{"coord":[2,10]},{"coord":[9,200]}]]}"#), 36,
            [[248.2, 166, 59.8, 171.8], [300.5, 163.4, 10.1, 10.1], [245.7, 318.5, 15.1, 18.5]], "line"
        )
        check(polar(#""markLine":{"data":[{"type":"average"}]}"#), 33, [], "average")
        check(polar(#""markPoint":{"data":[{"coord":[5,50]}]}"#), 34, [[346.3, 105, 30, 43.6]], "point")
        check(
            polar(#""markPoint":{"data":[{"type":"max"},{"type":"min"}]}"#), 37,
            [[160.3, 84.4, 30, 43.6], [287.8, 140.7, 30, 43.6]], "max and min"
        )
        check(polar(#""markPoint":{"data":[{"coord":[5]},{"coord":[]}]}"#), 33, [], "incomplete")
        check(
            polar(#""markLine":{"data":[[{"x":100,"y":100},{"x":200,"y":100}]]},"markPoint":{"data":[{"x":100,"y":100}]}"#),
            37, [[97.5, 98, 105, 5], [96, 96, 8, 8], [184, 94.7, 16, 10.7], [85, 56.4, 30, 43.6]], "pixels"
        )
        check(polar(#""markArea":{"data":[[{"coord":[2,10]},{"coord":[9,200]}]]}"#), 33, [], "area")
    }

    /// A bar on a polar finds its base axis through the coordinate system.
    func testBarsOnAPolarAreDrawn() {
        let chart = jsonChart("""
        {"animation":false,"polar":{},"angleAxis":{"type":"category","data":["a","b","c"]},"radiusAxis":{"max":4},
         "series":[{"type":"bar","coordinateSystem":"polar","data":[1,2,3]}]}
        """)
        defer { chart.dispose() }
        XCTAssertEqual(scene(chart).filter { $0.el is Sector && $0.rect.width > 0 }.count, 3)
    }

    func testSingleAxis() {
        check(
            singleAxis(#""markLine":{"data":[[{"coord":[2]},{"coord":[7]}]]}"#), 20,
            [[135.5, 198, 275, 5], [134, 196, 8, 8], [392, 194.7, 16, 10.7]], "line"
        )
        check(singleAxis(#""markPoint":{"data":[{"coord":[5]}]}"#), 18, [[285, 156.4, 30, 43.6]], "point")
        check(singleAxis(#""markPoint":{"data":[{"coord":[]}]}"#), 17, [], "no entry")
        check(singleAxis(#""markArea":{"data":[[{"coord":[2]},{"coord":[7]}]]}"#), 17, [], "area")
        singleAxis(#""markLine":{"data":[{"type":"average"}]}"#).dispose()
        singleAxis(#""markPoint":{"data":[{"type":"max"}]}"#).dispose()
    }

    func testCalendar() {
        check(
            calendar(#""markPoint":{"data":[{"coord":["2020-01-10"]}]}"#), 38, [[95, 126.4, 30, 43.6]], "point"
        )
        check(
            calendar(#""markLine":{"data":[[{"coord":["2020-01-03"]},{"coord":["2020-01-20"]}]]}"#), 40,
            [[87.5, 87.5, 65, 85], [84.4, 164.4, 11.2, 11.2], [136.1, 86.8, 18.1, 19.2]], "line"
        )
        check(calendar(#""markArea":{"data":[[{"coord":["2020-01-03"]},{"coord":["2020-01-20"]}]]}"#), 37, [], "area")
    }

    /// The color of the series is translucent as the fill of an area, a color of the area is not changed.
    func testFillOfAnArea() {
        let area = #""data":[[{"yAxis":1},{"yAxis":2}]]"#
        for (marker, fill) in [
            (#""markArea":{\#(area)}"#, "rgba(80,112,221,0.4)"),
            (#""itemStyle":{"color":"lime"},"markArea":{\#(area)}"#, "rgba(0,255,0,0.4)"),
            (#""color":["rgb(10,20,30)"],"markArea":{\#(area)}"#, "rgba(10,20,30,0.4)"),
            (#""markArea":{"itemStyle":{"color":"rgba(1,2,3,0.5)"},\#(area)}"#, "rgba(1,2,3,0.5)")
        ] {
            let chart = grid(marker)
            defer { chart.dispose() }
            XCTAssertEqual(scene(chart).filter { $0.isAt([50, 200, 500, 75]) }.map { $0.fill }, [fill])
        }
    }
}
