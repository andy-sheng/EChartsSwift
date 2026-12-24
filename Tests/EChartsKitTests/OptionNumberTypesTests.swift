// An option may hold its numbers as Double, Int, Float, CGFloat, ... or as the NSNumber of a parsed JSON
// text. The chart must be the same in every case, as JavaScript has only one number type.

import XCTest
import CoreGraphics
@testable import EChartsKit
@testable import ZRenderKit

final class OptionNumberTypesTests: XCTestCase {

    private func json(_ text: String) -> [String: Any] {
        return try! JSONSerialization.jsonObject(with: Data(text.utf8)) as! [String: Any]
    }

    /// One line per element: type, position on the canvas, paint, text.
    private func render(_ option: [String: Any], theme: Any? = nil) -> [String] {
        let ec = ECharts(width: 400, height: 300, theme: theme)
        ec.setOption(option)
        return ec.getStorage().getDisplayList(true).map { el in
            var rect = el.getBoundingRect() ?? BoundingRect(0, 0, 0, 0)
            if let m = el.transform, !m.isEmpty { rect = rect.clone(); rect.applyTransform(m) }
            func r(_ v: Double) -> String { String(format: "%.2f", v) }
            var line = "\(el.type) \(r(rect.x)) \(r(rect.y)) \(r(rect.width)) \(r(rect.height)) z\(el.z)/\(el.z2)"
            if let path = el as? Path {
                line += " lw\(path.pathStyle.lineWidth ?? 0) sb\(path.pathStyle.shadowBlur ?? 0) o\(path.pathStyle.opacity ?? 1)"
            }
            if let text = el as? TSpan { line += " '\(text.tspanStyle.text ?? "")' \(text.tspanStyle.font ?? "")" }
            return line
        }
    }

    private let sampleJSON = #"""
    {
      "animation": false,
      "title": {"text": "T", "padding": 12, "left": 10, "textStyle": {"fontSize": 20}},
      "legend": {"itemWidth": 40, "itemHeight": 10, "itemGap": 30, "padding": [2, 4], "top": 30},
      "grid": {"left": 40, "right": 30, "top": 70, "bottom": 40},
      "xAxis": {"type": "category", "data": ["a", "b", "c", "d"], "axisLabel": {"rotate": 45, "interval": 1, "margin": 14}},
      "yAxis": {"min": 0, "max": 12, "interval": 4, "splitNumber": 3,
                "splitLine": {"lineStyle": {"width": 3}}, "axisLine": {"show": true, "lineStyle": {"width": 2}}},
      "dataZoom": [{"type": "slider", "start": 0, "end": 100, "height": 20, "bottom": 5}],
      "graphic": [{"type": "rect", "shape": {"x": 5, "y": 6, "width": 20, "height": 10}, "x": 3, "style": {"fill": "#f00", "lineWidth": 4}}],
      "series": [
        {"name": "bars", "type": "bar", "barWidth": 20, "data": [3, {"value": 5, "itemStyle": {"borderWidth": 3, "borderColor": "#000"}}, 0, 1],
         "label": {"show": true, "rotate": 30, "fontSize": 9, "distance": 8},
         "markLine": {"data": [{"yAxis": 4}, {"type": "average"}], "lineStyle": {"width": 5}, "precision": 1, "symbolSize": 6}},
        {"name": "line", "type": "line", "xAxisIndex": 0, "yAxisIndex": 0, "symbolSize": 14, "data": [1, 0, 7, 2],
         "lineStyle": {"width": 6, "shadowBlur": 3}, "areaStyle": {"opacity": 1}, "z": 5}
      ]
    }
    """#

    private func convertNumbers(_ value: Any, _ convert: (Double) -> Any) -> Any {
        if let n = value as? NSNumber, CFGetTypeID(n) == CFBooleanGetTypeID() { return n.boolValue }
        if let dictionary = value as? [String: Any] { return dictionary.mapValues { convertNumbers($0, convert) } }
        if let array = value as? [Any] { return array.map { convertNumbers($0, convert) } }
        if let n = value as? NSNumber { return convert(n.doubleValue) }
        return value
    }

    /// An option must draw the same chart whichever numeric type its integers have.
    func testChartDoesNotDependOnTheNumberTypeOfItsOption() {
        let fromJSON = json(sampleJSON)
        func option(_ convert: (Double) -> Any) -> [String: Any] {
            return convertNumbers(fromJSON, convert) as! [String: Any]
        }
        let expected = render(option { $0 })
        XCTAssertGreaterThan(expected.count, 40)
        XCTAssertTrue(expected.contains { $0.contains(" lw6.0") }, "the line series must have its own width")
        XCTAssertEqual(render(fromJSON), expected, "JSONSerialization")
        XCTAssertEqual(render(option { Int($0) }), expected, "Int")
        XCTAssertEqual(render(option { Float($0) }), expected, "Float")
        XCTAssertEqual(render(option { CGFloat($0) }), expected, "CGFloat")
        XCTAssertEqual(render(option { Int64($0) }), expected, "Int64")
        XCTAssertEqual(render(option { Decimal($0) }), expected, "Decimal")
    }

    func testThemeNumbersMayBeInts() {
        let option: [String: Any] = [
            "animation": false, "xAxis": ["type": "category", "data": ["a", "b"]] as [String: Any], "yAxis": [:] as [String: Any],
            "series": [["type": "line", "data": [1.0, 2.0]] as [String: Any]]
        ]
        let ints = render(option, theme: ["line": ["symbolSize": 20, "lineStyle": ["width": 7]] as [String: Any]] as [String: Any])
        let doubles = render(option, theme: ["line": ["symbolSize": 20.0, "lineStyle": ["width": 7.0]] as [String: Any]] as [String: Any])
        XCTAssertEqual(ints, doubles)
        XCTAssertTrue(ints.contains { $0.contains(" lw7.0") })

        ECharts.registerTheme("int-theme", ["line": ["symbolSize": 20, "lineStyle": ["width": 7]] as [String: Any]])
        XCTAssertEqual(render(option, theme: "int-theme"), doubles)
    }

    func testRenderItemMayReturnInts() {
        func option(_ element: @escaping () -> [String: Any]) -> [String: Any] {
            let renderItem: CustomSeriesRenderItem = { _, _ in element() }
            return [
                "animation": false, "xAxis": [:] as [String: Any], "yAxis": [:] as [String: Any],
                "series": [["type": "custom", "renderItem": renderItem, "data": [[1.0, 1.0]]] as [String: Any]]
            ]
        }
        let ints = render(option {
            ["type": "rect", "x": 10, "shape": ["x": 5, "y": 6, "width": 40, "height": 30], "style": ["lineWidth": 3, "opacity": 1] as [String: Any]]
        })
        let doubles = render(option {
            ["type": "rect", "x": 10.0, "shape": ["x": 5.0, "y": 6.0, "width": 40.0, "height": 30.0], "style": ["lineWidth": 3.0, "opacity": 1.0] as [String: Any]]
        })
        XCTAssertEqual(ints, doubles)
        XCTAssertTrue(ints.contains { $0.hasPrefix("rect 15.00 6.00 40.00 30.00") }, "\(ints.filter { $0.hasPrefix("rect") })")
    }

    func testActionPayloadMayBeInts() {
        func zoomed(_ start: Any, _ end: Any) -> [Double]? {
            let ec = ECharts(width: 400, height: 300)
            ec.setOption([
                "animation": false, "xAxis": [:] as [String: Any], "yAxis": [:] as [String: Any],
                "dataZoom": [["type": "inside"]], "series": [["type": "scatter", "data": [[0.0, 1.0], [100.0, 2.0]]] as [String: Any]]
            ])
            var payload = Payload(type: "dataZoom")
            payload.other = ["dataZoomIndex": 0, "start": start, "end": end]
            ec.dispatchAction(payload)
            let zoom = ec.getModel()?.getComponent("dataZoom", 0) as? DataZoomModel
            return zoom?.getPercentRange()
        }
        XCTAssertEqual(zoomed(20, 60), [20, 60])
        XCTAssertEqual(zoomed(20.0, 60.0), [20, 60])
    }

    // MARK: - index 0 from JSON

    private func jsonChart(_ text: String) -> ECharts {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(json(text))
        return ec
    }

    private func column(_ ec: ECharts, _ seriesIndex: Double) -> [Double?] {
        guard let data = ec.getModel()?.getSeriesByIndex(seriesIndex)?.getData() else { return [] }
        return (0..<data.count()).map { data.get("y", $0) as? Double }
    }

    /// `NSNumber(0) as? Bool` is `false`, but an index of 0 does not switch the reference off.
    func testAxisIndexZeroFromJSONFindsTheAxis() {
        let ec = jsonChart(#"""
        {"animation": false, "grid": [{"right": 200}, {"left": 220}],
         "xAxis": [{"gridIndex": 0, "data": ["a", "b"]}, {"gridIndex": 1, "data": ["c", "d"]}],
         "yAxis": [{"gridIndex": 0}, {"gridIndex": 1}],
         "series": [{"type": "bar", "xAxisIndex": 0, "yAxisIndex": 0, "data": [1, 2]},
                    {"type": "bar", "xAxisIndex": 1, "yAxisIndex": 1, "data": [3, 4]}]}
        """#)
        for i in 0..<2 {
            let grid = (ec.getModel()?.getSeriesByIndex(Double(i))?.coordinateSystem as? Cartesian2D)?.getAxis("x")?.model
            XCTAssertEqual(grid?.componentIndex, Double(i))
        }
    }

    /// `"xAxisIndex": null` is an axis index that is not given, so the first axis is used.
    func testNullIndexFromJSONIsTheDefault() {
        let ec = jsonChart(#"""
        {"animation": false, "grid": {}, "xAxis": {"gridIndex": null, "data": ["a", "b"]}, "yAxis": {"gridId": null},
         "series": [{"type": "bar", "xAxisIndex": null, "yAxisId": null, "data": [1, 2]}]}
        """#)
        XCTAssertEqual(column(ec, 0), [1, 2])
        XCTAssertNotNil(ec.getModel()?.getSeriesByIndex(0)?.coordinateSystem as? Cartesian2D)
    }

    func testPolarAndGeoIndexZeroFromJSON() {
        let ec = jsonChart(#"""
        {"animation": false, "polar": {}, "radiusAxis": {"polarIndex": 0}, "angleAxis": {"polarIndex": 0, "data": ["a", "b"]},
         "series": [{"type": "bar", "coordinateSystem": "polar", "polarIndex": 0, "data": [1, 2]}]}
        """#)
        XCTAssertTrue(ec.getModel()?.getSeriesByIndex(0)?.coordinateSystem is Polar)
    }

    func testDatasetIndexZeroFromJSON() {
        let ec = jsonChart(#"""
        {"animation": false, "xAxis": {"type": "category"}, "yAxis": {},
         "dataset": [{"source": [["a", 1], ["b", 2]]}, {"fromDatasetIndex": 0, "transform": {"type": "sort", "config": {"dimension": 1, "order": "desc"}}}],
         "series": [{"type": "bar", "datasetIndex": 0}, {"type": "bar", "datasetIndex": 1}]}
        """#)
        XCTAssertEqual(column(ec, 0), [1, 2])
        XCTAssertEqual(column(ec, 1), [2, 1])
    }

    func testDataZoomAndVisualMapIndexZeroFromJSON() {
        let ec = jsonChart(#"""
        {"animation": false, "xAxis": {}, "yAxis": {},
         "dataZoom": [{"type": "inside", "xAxisIndex": 0, "start": 0, "end": 50}],
         "visualMap": {"seriesIndex": 0, "min": 0, "max": 10, "dimension": 0, "inRange": {"symbolSize": [10, 30]}},
         "series": [{"type": "scatter", "data": [[0, 1], [4, 1], [10, 1]]}]}
        """#)
        let data = ec.getModel()!.getSeriesByIndex(0)!.getData()
        XCTAssertEqual(data.count(), 2, "the zoom must filter the third point")
        XCTAssertEqual(data.getItemVisual(0, "symbolSize") as? Double, 10)
        XCTAssertEqual(data.getItemVisual(1, "symbolSize") as? Double, 18)
    }

    // MARK: - values that are read every frame

    func testValueAnimationOfIntData() {
        for data in [[1, 2] as [Any], [NSNumber(value: 1), NSNumber(value: 2)], [Float(1), Float(2)]] {
            let ec = ECharts(width: 400, height: 300)
            func option(_ data: [Any], _ last: [Any]) -> [String: Any] {
                return [
                    "xAxis": ["type": "category", "data": ["a", "b"]] as [String: Any], "yAxis": [:] as [String: Any],
                    "series": [
                        ["type": "bar", "data": data, "label": ["show": true, "valueAnimation": true, "precision": 1] as [String: Any]] as [String: Any],
                        ["type": "line", "data": last, "endLabel": ["show": true, "valueAnimation": true, "precision": 1] as [String: Any]] as [String: Any]
                    ]
                ]
            }
            ec.setOption(option(data, data))
            ec.setOption(option(data.reversed(), data.reversed()))
            for _ in 0..<3 {
                usleep(20_000)
                ec.getZr()?.animation.update()
            }
        }
        let data = SeriesData(["x"], nil)
        XCTAssertEqual(model.interpolateRawValues(data, 1, 0, 10, 0.25) as? Double, 2.5)
        XCTAssertEqual(model.interpolateRawValues(data, 1, [0, 0], [10, 20], 0.5) as? [Double], [5, 10])
    }
}
