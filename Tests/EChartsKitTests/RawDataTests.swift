// Raw data keeps the type the caller gave it. These tests cover what is read from it: values, names, ids,
// `encode`, `dimensions`, categories, dates, sampling and marker statistics. The expected results are those
// of echarts.js for the same option.

import XCTest
import CoreGraphics
@testable import EChartsKit
@testable import ZRenderKit

final class RawDataTests: XCTestCase {

    private func json(_ text: String) -> [String: Any] {
        return try! JSONSerialization.jsonObject(with: Data(text.utf8)) as! [String: Any]
    }

    private func chart(_ option: [String: Any]) -> ECharts {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(option.merging(["animation": false]) { own, _ in own })
        return ec
    }

    private func cartesian(_ series: [String: Any], xAxis: [String: Any] = [:], dataset: Any? = nil) -> ECharts {
        var option: [String: Any] = ["xAxis": xAxis, "yAxis": [:] as [String: Any], "series": [series]]
        if let dataset = dataset { option["dataset"] = dataset }
        return chart(option)
    }

    private func data(_ ec: ECharts, _ seriesIndex: Double = 0) -> SeriesData {
        return ec.getModel()!.getSeriesByIndex(seriesIndex)!.getData()
    }

    private func column(_ ec: ECharts, _ dim: String, _ seriesIndex: Double = 0) -> [Double] {
        let data = self.data(ec, seriesIndex)
        return (0..<data.count()).map { (data.get(dim, $0) as? Double) ?? Double.nan }
    }

    private func names(_ ec: ECharts, _ seriesIndex: Double = 0) -> [String] {
        let data = self.data(ec, seriesIndex)
        return (0..<data.count()).map { data.getName($0) }
    }

    private func texts(_ ec: ECharts) -> [String] {
        return ec.getStorage().getDisplayList(true).compactMap { ($0 as? TSpan)?.tspanStyle.text }
    }

    private func axisLabels(_ ec: ECharts, _ dim: String) -> [String] {
        let axis = (ec.getModel()?.getSeriesByIndex(0)?.coordinateSystem as? Cartesian2D)?.getAxis(dim)
        return axis?.getViewLabels().map { $0.formattedLabel } ?? []
    }

    // MARK: - numeric types

    func testEveryNumberTypeIsAValue() {
        let inputs: [(String, Any)] = [
            ("Double", [1.0, 2.0]), ("Int", [1, 2]), ("Float", [Float(1), 2]), ("CGFloat", [CGFloat(1), 2]),
            ("Int64", [Int64(1), 2]), ("Int32", [Int32(1), 2]), ("UInt", [UInt(1), 2]), ("Decimal", [Decimal(1), 2]),
            ("NSNumber", [NSNumber(value: 1), NSNumber(value: 2)]), ("String", ["1", "2"]),
            ("mixed", [Float(1), Int8(2)] as [Any]), ("items", [["value": Float(1)], ["value": Float(2)]])
        ]
        for (name, input) in inputs {
            let ec = cartesian(["type": "bar", "data": input], xAxis: ["type": "category", "data": ["a", "b"]])
            XCTAssertEqual(column(ec, "y"), [1, 2], name)
        }
    }

    func testTypedArrayData() {
        let inputs: [(String, Any)] = [
            ("Double", ContiguousArray<Double>([1, 2, 3, 4])), ("Float", ContiguousArray<Float>([1, 2, 3, 4])),
            ("Int32", ContiguousArray<Int32>([1, 2, 3, 4]))
        ]
        for (name, input) in inputs {
            let ec = cartesian(["type": "scatter", "dimensions": ["x", "y"], "data": input])
            XCTAssertEqual(column(ec, "x"), [1, 3], name)
            XCTAssertEqual(column(ec, "y"), [2, 4], name)
        }
    }

    func testValuesBeyondInt64AreFormatted() {
        XCTAssertEqual(column(cartesian(["type": "bar", "data": [1e19, 5e19]], xAxis: ["type": "category"]), "y"), [1e19, 5e19])
        let labelled = cartesian(["type": "bar", "data": [1.2e19, 5e18], "label": ["show": true]], xAxis: ["type": "category"])
        XCTAssertTrue(texts(labelled).contains("12000000000000000000"), "\(texts(labelled))")
        // As a category, and as the name of an item.
        XCTAssertEqual(axisLabels(cartesian(["type": "bar", "data": [1]], xAxis: ["type": "category", "data": [1e20]]), "x"),
                       ["100000000000000000000"])
        XCTAssertEqual(names(cartesian(["type": "bar", "data": [[1e20, 1.0]]], xAxis: ["type": "category"])), ["100000000000000000000"])
    }

    func testJSONNumbersAreValuesNotItemObjects() {
        let bar = chart(json("""
            {"xAxis": {"type": "category", "data": ["a", "b"]}, "yAxis": {},
             "series": [{"type": "bar", "data": [12.5, 34], "label": {"show": true}}]}
            """))
        XCTAssertFalse(data(bar).hasItemOption)
        XCTAssertTrue(Set(texts(bar)).isSuperset(of: ["12.5", "34"]), "\(texts(bar))")

        let timeline = chart(json("""
            {"baseOption": {"timeline": {"axisType": "category", "data": [1955, 1956]}, "series": []},
             "options": [{"title": {"text": "a"}}, {"title": {"text": "b"}}]}
            """))
        XCTAssertTrue(Set(texts(timeline)).isSuperset(of: ["1955", "1956"]), "\(texts(timeline))")
    }

    func testFlatLinesDataThatEndsEarly() {
        let inputs: [(String, [Double], Int)] = [
            ("complete", [2, 0, 0, 1, 1, 1, 5, 5], 2), ("one number missing", [2, 0, 0, 1, 1, 2, 5, 5, 6], 1),
            ("no count", [2, 0, 0, 1, 1, .nan, 5, 5], 1), ("negative count", [-1, 0, 0], 0), ("huge count", [1e300, 0, 0], 0)
        ]
        for (name, input, count) in inputs {
            let ec = cartesian(["type": "lines", "coordinateSystem": "cartesian2d", "polyline": true, "data": input])
            XCTAssertEqual(data(ec).count(), count, name)
        }
    }

    func testItemVisualByAnyIndexNumber() {
        let ec = cartesian(["type": "bar", "data": [["value": 1, "itemStyle": ["color": "#123456"]] as [String: Any], 2] as [Any]],
                           xAxis: ["type": "category", "data": ["a", "b"]])
        for index in [0, 0.0, Float(0), NSNumber(value: 0)] as [Any] {
            XCTAssertEqual(ec.getVisual(["seriesIndex": 0, "dataIndex": index], "color") as? String, "#123456", "\(type(of: index))")
        }
        // Not an index: the visual of the series, as without one.
        XCTAssertEqual(ec.getVisual(["seriesIndex": 0, "dataIndex": Double.nan], "color") as? String,
                       ec.getVisual(["seriesIndex": 0], "color") as? String)
    }

    // MARK: - encode, dimensions

    func testEncodeByIntIndex() {
        let rows: [[Any]] = [["a", 1, 10], ["b", 2, 50]]
        for encode in [["x": 0, "y": 2] as [String: Any], ["x": 0.0, "y": 2.0], ["x": [0], "y": [2]]] {
            let ec = cartesian(["type": "bar", "encode": encode], xAxis: ["type": "category"], dataset: ["source": rows] as [String: Any])
            XCTAssertEqual(column(ec, "y"), [10, 50], "\(encode)")
            XCTAssertEqual(axisLabels(ec, "x"), ["a", "b"], "\(encode)")
        }
        let pie = chart(["dataset": ["source": rows] as [String: Any],
                         "series": [["type": "pie", "encode": ["itemName": 0, "value": 2]] as [String: Any]]])
        XCTAssertEqual(names(pie), ["a", "b"])
        XCTAssertEqual(column(pie, "value"), [10, 50])
    }

    func testEncodeIndexThatIsNoColumnIsSkipped() {
        for index in [-1, 9] as [Any] + [0.5] {
            let ec = cartesian(["type": "scatter", "encode": ["x": 0, "y": [index, 1]] as [String: Any], "data": [[1, 2], [3, 4]]])
            XCTAssertEqual(data(ec).count(), 2, "\(index)")
        }
    }

    func testDimensionObjects() {
        let dimensions: [[String: Any]] = [["name": "p"], ["name": "a", "type": "float"], ["name": "b", "displayName": "BB"]]
        let ec = cartesian(["type": "bar", "encode": ["x": "p", "y": "b"]], xAxis: ["type": "category"],
                           dataset: ["dimensions": dimensions, "source": [["u", 1, 20], ["v", 2, 50]] as [[Any]]] as [String: Any])
        XCTAssertEqual(data(ec).dimensions, ["p", "a", "b"])
        XCTAssertEqual(column(ec, "b"), [20, 50])
        XCTAssertEqual(data(ec).getDimensionInfo("b").displayName, "BB")
        // The series takes its name from the value dimension of the default encoding.
        let named = cartesian(["type": "bar"], xAxis: ["type": "category"],
                              dataset: ["dimensions": [["name": "p"], ["name": "a", "displayName": "AA"]], "source": [["u", 1]] as [[Any]]] as [String: Any])
        XCTAssertEqual(named.getModel()?.getSeriesByIndex(0)?.name, "AA")
    }

    func testSourceHeaderCount() {
        let source: [[Any]] = [["p", "a"], ["unit", "kg"], ["u", 1], ["v", 2]]
        for header in [2, 2.0, NSNumber(value: 2)] as [Any] {
            let ec = cartesian(["type": "bar"], xAxis: ["type": "category"],
                               dataset: ["source": source, "sourceHeader": header] as [String: Any])
            XCTAssertEqual(axisLabels(ec, "x"), ["u", "v"], "\(Swift.type(of: header))")
        }
    }

    func testHeaderRowWithANullCorner() {
        let ec = chart(json(#"""
        {"xAxis": {"type": "category"}, "yAxis": {}, "dataset": {"source": [[null, "2015", "2016"], ["u", 1, 2], ["v", 3, 4]]},
         "series": [{"type": "bar"}, {"type": "bar"}]}
        """#))
        XCTAssertEqual(data(ec).count(), 2)
        XCTAssertEqual(ec.getModel()?.getSeriesByIndex(1)?.name, "2016")
    }

    func testUnknownMarkerDimensionDoesNotTrap() {
        let ec = cartesian(["type": "bar", "data": [1, 2], "markPoint": ["data": [["type": "max", "valueDim": "nope"]]]],
                           xAxis: ["type": "category"])
        XCTAssertEqual(column(ec, "y"), [1, 2])
    }

    // MARK: - names, ids, categories

    func testNumericNamesAndIds() {
        XCTAssertEqual(names(chart(["series": [["type": "pie", "data": [["name": 2020, "value": 5]]] as [String: Any]]])), ["2020"])
        let ec = cartesian(["type": "line", "name": 1, "id": 7, "data": [1, 2]], xAxis: ["type": "category"])
        XCTAssertEqual(ec.getModel()?.getSeriesByIndex(0)?.name, "1")
        XCTAssertEqual(ec.getModel()?.getSeriesByIndex(0)?.id, "7")
        XCTAssertEqual(names(cartesian(["type": "bar", "data": [[2019, 5], [2020, 6]]], xAxis: ["type": "category"])), ["2019", "2020"])
    }

    func testDataBeyondTheCategoriesHasNoName() {
        let ec = cartesian(["type": "bar", "data": [1, 2, 3]], xAxis: ["type": "category", "data": ["a", "b"]])
        XCTAssertEqual(names(ec), ["a", "b", ""])
    }

    func testCategoryLabelsPrintLikeJS() {
        XCTAssertEqual(axisLabels(cartesian(["type": "bar", "data": [5, 6, 7]], xAxis: ["type": "category"]), "x"), ["0", "1", "2"])
        XCTAssertEqual(axisLabels(cartesian(["type": "bar", "data": [[2012.0, 5.0], [2013.5, 6.0]]], xAxis: ["type": "category"]), "x"),
                       ["2012", "2013.5"])
    }

    func testNumericStackName() {
        for name in [1, 1.0, "s"] as [Any] {
            let ec = chart(["xAxis": ["type": "category"] as [String: Any], "yAxis": [:] as [String: Any],
                            "series": (0..<2).map { _ in ["type": "bar", "stack": name, "data": [1]] as [String: Any] }])
            let rects = (0..<2).compactMap { data(ec, Double($0)).getItemLayout(0) as? [String: Any] }
            XCTAssertEqual(rects.count, 2)
            XCTAssertEqual(rects.first?["x"] as? Double, rects.last?["x"] as? Double, "one bar on top of the other for \(name)")
        }
    }

    // MARK: - dates

    func testEmptyDateIsNoData() {
        XCTAssertTrue(number.parseDate("").timeIntervalSince1970.isNaN)
        let line = cartesian(["type": "line", "data": [["2020-01-01", 1], ["", 2], ["2020-01-03", 3]]], xAxis: ["type": "time"])
        XCTAssertTrue(column(line, "x")[1].isNaN)
        let calendar = chart(["calendar": ["range": "2020-01"],
                              "visualMap": ["min": 0, "max": 5] as [String: Any],
                              "series": [["type": "heatmap", "coordinateSystem": "calendar", "data": [["", 1], ["2020-01-02", 2]]] as [String: Any]]])
        XCTAssertEqual(data(calendar).count(), 2)
    }

    func testMillisecondTimestamps() {
        let start = 1_577_836_800_000.0
        for ms in 0..<1000 {
            XCTAssertEqual(time.format(start + Double(ms), "{SSS}", true), String(format: "%03d", ms))
        }
        // An integer timestamp is not changed by the way through Date.
        let ec = cartesian(["type": "line", "data": [[Int(start) + 1, 1], [Int(start) + 7, 2]]], xAxis: ["type": "time"])
        XCTAssertEqual(column(ec, "x"), [start + 1, start + 7])
    }

    func testMillisecondTicks() {
        let start = 1_577_836_800_000.0
        let ec = cartesian(["type": "line", "data": [[start, 1.0], [start + 7, 2.0]]], xAxis: ["type": "time"])
        let ticks = (ec.getModel()?.getSeriesByIndex(0)?.coordinateSystem as? Cartesian2D)?.getAxis("x")?.scale.getTicks().map { $0.value }
        XCTAssertEqual(ticks, (0...7).map { start + Double($0) })
    }

    // MARK: - sampling, statistics

    func testMedianOfDataWithNulls() {
        for values in [[nil, 1], [nil, nil], [1, nil, 3, nil, 5]] as [[Double?]] {
            let ec = cartesian(["type": "bar", "data": values.map { $0 ?? NSNull() as Any },
                                "markLine": ["data": [["type": "median"]]]], xAxis: ["type": "category"])
            XCTAssertEqual(data(ec).count(), values.count)
        }
    }

    func testLttbWithRegularGaps() {
        for parity in 0..<2 {
            let points: [Any] = (0..<1001).map { [Double($0), $0 % 2 == parity ? NSNull() : Double($0 % 17) as Any] as [Any] }
            let ec = cartesian(["type": "line", "sampling": "lttb", "data": points], xAxis: ["type": "value"])
            XCTAssertLessThanOrEqual(data(ec).count(), 1001)
            XCTAssertGreaterThan(data(ec).count(), 100)
        }
    }

    // MARK: - graph

    func testGraphNodeWithATakenNameIsLeftOut() {
        let ec = chart(["series": [["type": "graph", "layout": "none",
                                    "data": [["name": "a", "x": 0, "y": 0], ["name": "a", "x": 5, "y": 5], ["name": "b", "x": 9, "y": 9]] as [[String: Any]],
                                    "links": [["source": "a", "target": "b"]]] as [String: Any]]])
        XCTAssertEqual(names(ec), ["a", "b"])
    }

    func testGraphNodesByIntId() {
        let ec = chart(["series": [["type": "graph", "layout": "none",
                                    "data": [["id": 1, "x": 0, "y": 0], ["id": 2, "x": 5, "y": 5]],
                                    // By id, and by index: a number is an index.
                                    "links": [["source": "1", "target": "2"], ["source": 1, "target": 0]] as [[String: Any]]] as [String: Any]]])
        let edges = (ec.getModel()?.getSeriesByIndex(0) as? GraphSeriesModel)?.getGraph().edges ?? []
        XCTAssertEqual(edges.map { [$0.node1.id, $0.node2.id] }, [["1", "2"], ["2", "1"]])
    }
}
