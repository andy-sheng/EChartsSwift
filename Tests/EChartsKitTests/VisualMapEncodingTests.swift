// END-TO-END ENCODING TEST for the visualMap VISUAL stage (Phase 21).
// Drives ECharts with a value×value scatter series + a CONTINUOUS visualMap that colors the series by
// value, then asserts that the visualEncoding stage actually SET the per-datum visual color — i.e. the
// value->visual encoding ran end-to-end and the mapped `style.fill` VARIES across the value range (rather
// than every datum sharing the single palette color). The ENCODING is the key deliverable of this phase;
// this test asserts IT works even if the control widget does not fully render.
import XCTest
import ZRenderKit
@testable import EChartsKit

final class VisualMapEncodingTests: XCTestCase {

    private typealias Option = [String: Any]

    /// The continuous visualMap maps each datum's value dimension (y, the last non-calc dim) through the
    /// inRange color gradient, so the four ascending values must receive four DISTINCT colors.
    func testContinuousVisualMapColorsSeriesByValue() {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "grid": ["left": 50.0, "top": 20.0, "width": 300.0, "height": 200.0] as [String: Any],
            "xAxis": ["type": "value"] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "visualMap": [
                "type": "continuous",
                "min": 0.0,
                "max": 100.0,
                "calculable": true,
                "inRange": ["color": ["#50a3ba", "#eac736", "#d94e5d"]] as [String: Any]
            ] as [String: Any],
            "series": [["type": "scatter", "symbolSize": 12.0,
                        "data": [[10.0, 0.0], [20.0, 33.0], [30.0, 66.0], [40.0, 100.0]]] as [String: Any]]
        ])

        // The visualMap component resolved to the continuous subtype and loaded.
        var visualMapCount = 0
        ec.getModel()?.eachComponent("visualMap") { model, _ in
            XCTAssertEqual(model.type, "visualMap.continuous", "bare visualMap → continuous subtype")
            visualMapCount += 1
        }
        XCTAssertEqual(visualMapCount, 1, "one visualMap component should load")

        // Real data pipeline built 4 rows.
        guard let seriesModel = firstSeries(ec) else {
            return XCTFail("no series model")
        }
        let data = seriesModel.getData()
        XCTAssertEqual(data.count(), 4, "scatter should build 4 rows")

        // The encoding stage set each datum's `style.fill` (drawType 'fill' for scatter). Collect them.
        var fills: [String] = []
        for i in 0..<data.count() {
            let style = data.getItemVisual(i, "style") as? [String: Any]
            if let fill = style?["fill"] as? String, !fill.isEmpty {
                fills.append(fill)
            }
        }

        XCTAssertEqual(fills.count, 4, "every datum should carry an encoded style.fill")
        // The KEY assertion: the visualMap encoding produced DISTINCT colors across the value range (not the
        // single palette color a plain scatter would share). Ascending values → distinct gradient samples.
        XCTAssertEqual(Set(fills).count, 4, "continuous visualMap should map the 4 values to 4 distinct colors")

        // The endpoints must match the gradient endpoints (value 0 → first stop, value 100 → last stop).
        // color.parse/stringify normalize '#50a3ba' → 'rgb(80,163,186)' etc., so compare parsed RGB.
        XCTAssertEqual(parseRGB(fills.first!), parseRGB("#50a3ba"), "min value → first inRange color")
        XCTAssertEqual(parseRGB(fills.last!), parseRGB("#d94e5d"), "max value → last inRange color")
    }

    /// The `colorFromPalette` item-visual flag must be cleared once the encoding overwrites the color, so a
    /// later palette pass does not clobber the encoded color.
    func testEncodingClearsColorFromPalette() {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "grid": ["left": 50.0, "top": 20.0, "width": 300.0, "height": 200.0] as [String: Any],
            "xAxis": ["type": "value"] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "visualMap": [
                "type": "continuous", "min": 0.0, "max": 100.0,
                "inRange": ["color": ["#000", "#fff"]] as [String: Any]
            ] as [String: Any],
            "series": [["type": "scatter",
                        "data": [[10.0, 0.0], [40.0, 100.0]]] as [String: Any]]
        ])
        guard let data = firstSeries(ec)?.getData() else { return XCTFail("no data") }
        for i in 0..<data.count() {
            let fromPalette = data.getItemVisual(i, "colorFromPalette") as? Bool
            XCTAssertEqual(fromPalette, false, "encoded datum should no longer be colorFromPalette")
        }
    }

    /// These series have a visual of their own that needs the layout. visualMap comes after it, and the
    /// itemStyle of a data item after visualMap. The expected colors are the ones of echarts.js.
    func testEncodingOverwritesTheVisualOfTheChart() {
        func fills(_ series: [String: Any], dimension: Double? = nil) -> [String?] {
            var visualMap: [String: Any] = ["show": false, "min": 0, "max": 100,
                                            "inRange": ["color": ["#00ff00", "#0000ff"]] as [String: Any]]
            var option: [String: Any] = ["animation": false, "series": [series]]
            if let dimension = dimension {
                visualMap["dimension"] = dimension
                option["xAxis"] = ["data": ["a", "b"]] as [String: Any]
                option["yAxis"] = [String: Any]()
            }
            option["visualMap"] = visualMap
            let ec = ECharts(width: 500, height: 400)
            defer { ec.dispose() }
            ec.setOption(option)
            guard let data = firstSeries(ec)?.getData() else { return [] }
            return (0..<data.count()).map { (data.getItemVisual($0, "style") as? [String: Any])?["fill"] as? String }
        }
        func item(_ name: String, _ value: Double, _ more: [String: Any] = [:]) -> [String: Any] {
            return more.merging(["name": name, "value": value]) { a, _ in a }
        }

        XCTAssertEqual(
            fills(["type": "candlestick", "data": [
                [0, 50, 0, 60],
                [100, 50, 20, 110],
                ["value": [100, 50, 20, 110], "itemStyle": ["color": "red"]] as [String: Any]
            ] as [Any]], dimension: 1),
            ["rgba(0,255,0,1)", "rgba(0,0,255,1)", "red"]
        )
        XCTAssertEqual(
            fills(["type": "treemap", "leafDepth": 2, "data": [
                item("a", 40, ["itemStyle": ["color": "red"], "children": [
                    item("x", 30), item("y", 10, ["itemStyle": ["color": "black"]])
                ]]),
                item("b", 100)
            ]]),
            ["rgba(0,0,255,1)", "red", "rgba(0,179,77,1)", "black", "rgba(0,0,255,1)"]
        )
        XCTAssertEqual(
            fills(["type": "tree", "data": [item("r", 0, ["children": [item("b", 100)]])]]),
            [nil, "rgba(0,255,0,1)", "rgba(0,0,255,1)"]
        )
        XCTAssertEqual(
            fills(["type": "sankey", "data": [item("a", 10), item("b", 90)],
                   "links": [["source": "a", "target": "b", "value": 100] as [String: Any]]]),
            ["rgba(0,230,26,1)", "rgba(0,26,230,1)"]
        )
    }

    /// The symbol tasks run once, before the encoding. So visualMap overwrites what a callback returned, but not
    /// what an item says itself. The numbers are those of echarts.js.
    func testEncodingOverwritesSymbolCallbacks() throws {
        let size: SymbolSizeCallback<CallbackDataParams> = { _, _ in 7.0 }
        let symbol: SymbolCallback<CallbackDataParams> = { _, _ in "triangle" }
        func visuals(_ key: String, _ series: Option, _ inRange: Option, dimension: Double = 1, _ rest: Option = [:]) throws -> [Any?] {
            let ec = ECharts(width: 600, height: 400)
            ec.setOption((["animation": false, "series": [series], "visualMap": [
                "type": "continuous", "show": false, "min": 0.0, "max": 10.0, "dimension": dimension, "inRange": inRange
            ] as Option] as Option).merging(rest) { $1 })
            let data = try XCTUnwrap(firstSeries(ec)).getData()
            return (0..<data.count()).map { data.getItemVisual($0, key) }
        }
        func sizes(_ series: Option, dimension: Double = 0, _ rest: Option = [:]) throws -> [Double?] {
            try visuals("symbolSize", series.merging(["symbolSize": size]) { $1 }, ["symbolSize": [10.0, 50.0]],
                        dimension: dimension, rest).map { $0 as? Double }
        }
        let axes: Option = ["xAxis": Option(), "yAxis": Option()]
        for type in ["scatter", "effectScatter", "line"] {
            let data: [Any] = [["value": [1.0, 0.0], "symbolSize": 3.0] as Option, [2.0, 5.0], [3.0, 10.0]]
            XCTAssertEqual(try sizes(["type": type, "data": data], dimension: 1, axes), [3, 30, 50], type)
            XCTAssertEqual(
                try visuals("symbol", ["type": type, "symbol": symbol, "data": [[1.0, 0.0], [2.0, 5.0], [3.0, 10.0]]],
                            ["symbol": ["rect", "diamond"]], axes).map { $0 as? String },
                ["rect", "diamond", "diamond"], type
            )
        }
        XCTAssertEqual(try sizes(["type": "pictorialBar", "symbol": "rect", "data": [0.0, 5.0, 10.0]], dimension: 1,
                                 ["xAxis": ["data": ["a", "b", "c"]] as Option, "yAxis": Option()]), [10, 30, 50])
        XCTAssertEqual(try sizes(["type": "radar", "data": [["value": [0.0, 2.0]] as Option, ["value": [5.0, 4.0]] as Option]],
                                 ["radar": ["indicator": [["max": 10.0] as Option, ["max": 10.0] as Option]] as Option]), [10, 30])
        let children: [Option] = [["name": "b", "value": 5.0], ["name": "c", "value": 10.0]]
        // Item 0 is the virtual root, which is not drawn.
        XCTAssertEqual(try sizes(["type": "tree", "data": [["name": "a", "value": 0.0, "children": children] as Option]])
            .dropFirst(), [10, 30, 50])
        XCTAssertEqual(try sizes(["type": "graph", "layout": "circular", "data": [["name": "a", "value": 0.0] as Option] + children]),
                       [10, 30, 50])
    }

    /// The space of a node on the circle depends on the encoded size.
    func testCircularGraphUsesTheEncodedSizes() throws {
        let size: SymbolSizeCallback<CallbackDataParams> = { _, _ in 7.0 }
        let ec = ECharts(width: 600, height: 400)
        ec.setOption([
            "animation": false,
            "visualMap": ["show": false, "min": 0.0, "max": 10.0, "dimension": 0.0, "inRange": ["symbolSize": [10.0, 50.0]] as Option] as Option,
            "series": [["type": "graph", "layout": "circular", "symbolSize": size,
                        "left": 100.0, "right": 100.0, "top": 50.0, "bottom": 50.0, "data": [
                ["name": "a", "value": 0.0] as Option, ["name": "b", "value": 5.0] as Option, ["name": "c", "value": 10.0] as Option
            ]] as Option]
        ])
        let data = try XCTUnwrap(firstSeries(ec)).getData()
        for (i, want) in [[383.526, 324.593], [151.347, 220.056], [366.117, 65.358]].enumerated() {
            let point = try XCTUnwrap(data.getItemLayout(i) as? [Double])
            XCTAssertEqual(point[0], want[0], accuracy: 0.001)
            XCTAssertEqual(point[1], want[1], accuracy: 0.001)
        }
    }

    // MARK: helpers
    private func firstSeries(_ ec: ECharts) -> SeriesModel? {
        var found: SeriesModel?
        ec.getModel()?.eachSeries { s, _ in if found == nil { found = s } }
        return found
    }

    private func parseRGB(_ s: String) -> [Double]? {
        guard let arr = color.parse(s) else { return nil }
        return [arr[0], arr[1], arr[2]]
    }
}
