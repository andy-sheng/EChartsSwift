// The typed paths for large numeric data must give what the general path gives.
import XCTest
import ZRenderKit
@testable import EChartsKit

final class NumericSeriesDataTests: XCTestCase {

    // MARK: - Series data in different Swift types

    private struct Snapshot: Equatable {
        var values: [[String]] = []
        var extents: [[String]] = []
        var ids: [String] = []
        var names: [String] = []
        var rawItems: [String] = []
        var layouts: [String] = []
        var hasItemOption = false
    }

    private func describe(_ value: Any?) -> String {
        guard let value = value, !(value is NSNull) else { return "null" }
        if let number = value as? Double { return number.isNaN ? "NaN" : "\(number)" }
        if let items = value as? [Any] { return "[" + items.map { describe($0) }.joined(separator: ",") + "]" }
        if let dict = value as? [String: Any] {
            return "{" + dict.keys.sorted().map { "\($0):\(describe(dict[$0]))" }.joined(separator: ",") + "}"
        }
        return "\(value)"
    }

    private func snapshot(_ data: SeriesData) -> Snapshot {
        var result = Snapshot()
        result.hasItemOption = data.hasItemOption
        for dim in data.dimensions {
            result.values.append((0..<data.count()).map { describe(data.get(dim, $0)) })
            result.extents.append(data.getDataExtent(dim).map { describe($0) })
        }
        for i in 0..<data.count() {
            result.ids.append(data.getId(i))
            result.names.append(data.getName(i))
            result.rawItems.append(describe(data.getRawDataItem(i)))
            result.layouts.append(describe(data.getItemLayout(i)))
        }
        return result
    }

    private func chart(_ data: Any, type: String, xAxis: [String: Any], yAxis: [String: Any], large: Bool = false) -> ECharts {
        let ec = ECharts(width: 480, height: 320)
        ec.setOption([
            "animation": false,
            "xAxis": xAxis,
            "yAxis": yAxis,
            "series": [["type": type, "data": data, "large": large, "largeThreshold": 0.0] as [String: Any]]
        ] as [String: Any])
        return ec
    }

    private func assertSameForAllTypes(
        _ rows: [[Double]], type: String, xAxis: [String: Any], yAxis: [String: Any], file: StaticString = #filePath, line: UInt = #line
    ) throws {
        let general = rows.map { $0.map { $0 as Any } }
        for large in [false, true] {
            let expectedChart = chart(general, type: type, xAxis: xAxis, yAxis: yAxis, large: large)
            let expected = try XCTUnwrap(expectedChart.getModel()?.getSeriesByIndex(0)).getData()
            for (name, data) in [
                ("[[Double]]", rows as Any), ("[Any] of [Double]", rows as [Any]), ("[Any] of [Any]", general as [Any])
            ] {
                let actualChart = chart(data, type: type, xAxis: xAxis, yAxis: yAxis, large: large)
                let actual = try XCTUnwrap(actualChart.getModel()?.getSeriesByIndex(0)).getData()
                XCTAssertEqual(snapshot(actual), snapshot(expected), "\(name), large: \(large)", file: file, line: line)
                XCTAssertEqual(
                    (actual.getLayout("points") as? [Double])?.map(describe),
                    (expected.getLayout("points") as? [Double])?.map(describe), "\(name)", file: file, line: line)
            }
        }
    }

    private let rows: [[Double]] = [
        [3, 10], [1, .nan], [2, -5.25], [0, 0], [-0.0, 7], [5, 1e300], [2, 4, 99], [4]
    ]

    func testRowsOnValueAxes() throws {
        try assertSameForAllTypes(rows, type: "scatter", xAxis: ["type": "value"], yAxis: ["type": "value"])
        try assertSameForAllTypes(rows, type: "line", xAxis: ["type": "value"], yAxis: ["type": "value"])
        try assertSameForAllTypes([[.infinity, 1], [2, -.infinity], [1, 1]], type: "scatter",
                                  xAxis: ["type": "value"], yAxis: ["type": "value"])
    }

    func testRowsOnCategoryTimeAndLogAxes() throws {
        let categories: [String: Any] = ["type": "category", "data": ["a", "b", "c", "d", "e", "f"]]
        let full = rows.map { $0.count < 2 ? [$0[0], 2] : $0 }
        try assertSameForAllTypes(full, type: "scatter", xAxis: categories, yAxis: ["type": "value"])
        // The last row has no value for the category.
        try assertSameForAllTypes(rows, type: "scatter", xAxis: ["type": "value"], yAxis: categories)
        try assertSameForAllTypes([[1.5e12, 1], [1.5e12 + 0.4, 2], [1.6e12, 3]], type: "line",
                                  xAxis: ["type": "time"], yAxis: ["type": "value"])
        try assertSameForAllTypes([[1, 1], [2, 100], [3, 1000], [4, 0]], type: "line",
                                  xAxis: ["type": "value"], yAxis: ["type": "log"])
    }

    func testCandlestickRows() throws {
        let categories: [String: Any] = ["type": "category", "data": (0..<4).map { "d\($0)" }]
        try assertSameForAllTypes([[20, 34, 10, 38], [40, 35, 30, 50], [31, 31, 31, 31], [38, 15, 5, 42]],
                                  type: "candlestick", xAxis: categories, yAxis: ["type": "value"])
    }

    func testItemsOnACategoryAxis() throws {
        let items: [Double] = [3, .nan, -2, 0, 8.5]
        for xAxis in [["type": "category", "data": ["a", "b", "c", "b", "e"]], ["type": "category"]] as [[String: Any]] {
            for type in ["line", "bar", "scatter"] {
                let expectedChart = chart(items.map { $0 as Any? }, type: type, xAxis: xAxis, yAxis: ["type": "value"])
                let expected = snapshot(try XCTUnwrap(expectedChart.getModel()?.getSeriesByIndex(0)).getData())
                for data in [items as Any, items as [Any]] {
                    let actualChart = chart(data, type: type, xAxis: xAxis, yAxis: ["type": "value"])
                    XCTAssertEqual(
                        snapshot(try XCTUnwrap(actualChart.getModel()?.getSeriesByIndex(0)).getData()), expected, type)
                }
            }
        }
    }

    /// Integers and booleans are not `Double`: they must keep going through the general path.
    func testOtherNumberTypes() throws {
        let expectedChart = chart([[1, 2], [3, 4]] as [[Double]], type: "scatter", xAxis: [:], yAxis: [:])
        let expected = try XCTUnwrap(expectedChart.getModel()?.getSeriesByIndex(0)).getData()
        for data in [[[1, 2], [3, 4]] as [[Int]] as Any, [[1, 2.0], [3.0, 4]] as [[Any]],
                     [["1", "2"], [3, "4"]] as [[Any]]] {
            let actualChart = chart(data, type: "scatter", xAxis: [:], yAxis: [:])
            let actual = try XCTUnwrap(actualChart.getModel()?.getSeriesByIndex(0)).getData()
            XCTAssertEqual(snapshot(actual).values, snapshot(expected).values)
        }
    }

    // MARK: - appendData

    private func appended(_ first: Any, _ next: [[Any]]) -> Snapshot {
        let data = SeriesData(["x", "y"], Model())
        data.initData(first)
        for items in next { data.appendData(items) }
        return snapshot(data)
    }

    func testAppendDataToTypedRows() {
        let rows: [[Double]] = [[1, 10], [2, 20]]
        let general = rows.map { $0.map { $0 as Any } }
        let named: [Any] = [["name": "n", "value": [5.0, 50.0]] as [String: Any]]
        for next: [[Any]] in [
            [[[3.0, 30.0]]], [[[3.0, 30.0]], [[4.0, .nan]]], [[]], [named], [[[3.0, 30.0]], named, [[6.0, 60.0]]]
        ] {
            XCTAssertEqual(appended(rows, next), appended(general, next))
        }
    }

    // MARK: - Columns

    func testAColumnOfNumbersKeepsOtherValues() {
        for type in [DataStoreDimensionType.ordinal, .number] {
            var chunk = DataValueChunk(type, count: 3)
            XCTAssertTrue(chunk.isNumeric)
            chunk[0] = 1.5
            XCTAssertTrue(chunk.isNumeric)
            chunk[1] = "b"
            XCTAssertFalse(chunk.isNumeric)
            XCTAssertNil(chunk.float64Values)
            XCTAssertEqual(chunk[0] as? Double, 1.5)
            XCTAssertEqual(chunk[1] as? String, "b")
            XCTAssertTrue((chunk[2] as? Double)?.isNaN == true)
            chunk.append(true)
            XCTAssertEqual(chunk[3] as? Bool, true)
            chunk.unboxIfNumeric()
            XCTAssertFalse(chunk.isNumeric)
            chunk[1] = 2.0; chunk[3] = 4.0
            chunk.unboxIfNumeric()
            XCTAssertTrue(chunk.isNumeric)
            XCTAssertEqual(chunk.float64Values?.filter { !$0.isNaN }, [1.5, 2, 4])
        }
    }

    // MARK: - Lines

    /// The points of every line are those of the general `getLineCoords` and `dataToPoint`.
    func testLinesWithNumericCoords() throws {
        let square: [[Double]] = [[0, 0], [30, 0], [30, 10], [0, 10], [0, 0]]
        ECharts.registerMap("numeric-lines", [
            "type": "FeatureCollection",
            "features": [[
                "type": "Feature", "properties": ["name": "Land"] as [String: Any],
                "geometry": ["type": "Polygon", "coordinates": [square]] as [String: Any]
            ] as [String: Any]] as [Any]
        ] as [String: Any])
        let pairs: [[[Double]]] = [[[1, 2], [3, 4]], [[2, 1], [2.5, 8]], [[3, 3], [1, 0.5]]]
        let datas: [(String, Any, isNumeric: Bool)] = [
            ("rows", pairs, true),
            ("items", pairs.map { ["coords": $0, "lineStyle": ["curveness": 0.2]] as [String: Any] }, true),
            ("[Any]", pairs.map { $0.map { $0 as [Any] } as [Any] } as [Any], true),
            ("short and long", [[[1]], [[1, 2], [2, 3], [3, 1]], [[1, 2, 9], [3]]] as [[[Double]]], true),
            ("flat", [2, 1, 2, 3, 4, 3, 1, 1, 2, 2, 3, 1] as [Double], true),
            ("a string", [[["1", 2.0], [3.0, "4"]] as [[Any]], [[2.0, 1.0], [2.5, 8.0]] as [[Any]]] as [Any], false)
        ]
        let coordSystems: [(String, [String: Any])] = [
            ("geo", ["geo": ["map": "numeric-lines", "roam": true, "zoom": 1.5] as [String: Any]]),
            ("cartesian2d", ["xAxis": ["type": "value"], "yAxis": ["type": "log"]]),
            ("cartesian2d", ["xAxis": ["type": "category", "data": ["a", "b", "c", "d"]] as [String: Any], "yAxis": [String: Any]()])
        ]
        for (coordSystem, option) in coordSystems {
            for (name, data, isNumeric) in datas where coordSystem != "geo" || isNumeric {
                for (large, polyline) in [(false, false), (false, true), (true, false), (true, true)] {
                    let message = "\(coordSystem), \(name), large: \(large), polyline: \(polyline)"
                    let ec = ECharts(width: 480, height: 320)
                    ec.setOption(option.merging([
                        "animation": false,
                        "series": [[
                            "type": "lines", "coordinateSystem": coordSystem, "polyline": polyline,
                            "large": large, "largeThreshold": 0.0, "data": data
                        ] as [String: Any]]
                    ] as [String: Any]) { $1 })
                    let series = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0) as? LinesSeriesModel)
                    let coordSys = try XCTUnwrap(pointsLayoutCoordSys(series.coordinateSystem))
                    var expected: [Double] = []
                    var actual: [Double] = []
                    var coords: [[ScaleDataValue]] = []
                    var numericCoords: [VectorArray] = []
                    for i in 0..<series.getData().count() {
                        let count = series.getLineCoords(i, &coords)
                        XCTAssertEqual(count, series.getLineCoordsCount(i), message)
                        if isNumeric {
                            XCTAssertEqual(series.getLineCoordsNumeric(i, &numericCoords), count, message)
                        }
                        let points = coords.prefix(count).map { coordSys.dataToPoint($0, false) }
                        if large {
                            expected += (polyline ? [Double(count)] : []) + points.flatMap { $0 }
                        }
                        else if polyline || count >= 2 {
                            expected += (polyline ? points : Array(points.prefix(2))).flatMap { $0 }
                            let layout = try XCTUnwrap(series.getData().getItemLayout(i) as? [[Double]], message)
                            actual += (polyline ? layout : Array(layout.prefix(2))).flatMap { $0 }
                        }
                    }
                    if large {
                        actual = try XCTUnwrap(series.getData().getLayout("linesPoints") as? [Double], message)
                        // A line that is no polyline has the place of two points.
                        expected = Array(expected.prefix(actual.count))
                    }
                    XCTAssertFalse(actual.isEmpty, message)
                    XCTAssertEqual(actual.prefix(expected.count).map { describe($0) }, expected.map { describe($0) }, message)
                }
            }
        }
    }

    // MARK: - Numbers

    func testTextOfNumbersAndStrings() {
        for value in [0, -0.0, 1, -2.5, 1e21, 1e-7, 0.1 + 0.2, .infinity, .nan] {
            XCTAssertEqual(format._strOrNil(value), format._strOrNil(Optional(value) as Any), "\(value)")
        }
        XCTAssertEqual(format._strOrNil("a"), "a")
        XCTAssertEqual(format._strOrNil(""), "")
        XCTAssertEqual(format._strOrNil([1.0, "b"] as [Any]), "1,b")
        XCTAssertNil(format._strOrNil(nil))
        XCTAssertNil(format._strOrNil(NSNull()))
    }

    func testRoundWithoutAStringMatchesToFixed() {
        var generator = SystemRandomNumberGenerator()
        func check(_ x: Double, _ p: Int) {
            let expected = Double(number.toFixedJS(x, p))!
            let actual = number.toFixedNumberJS(x, p)
            XCTAssertEqual(actual.bitPattern, expected.bitPattern, "\(x).toFixed(\(p))")
        }
        for p in 0...25 {
            for x in [0, -0.0, 0.5, 1.5, 2.5, -0.5, -0.4, 1.005, 2.675, 0.125, -0.125, 0.1 + 0.2, 1e-7, 5e-324, 2308.5,
                      4503599627370495.5, 9007199254740993, 1e21, 123456789.987654321] {
                check(x, p)
            }
            for _ in 0..<200 {
                check(Double.random(in: -1000...1000, using: &generator), p)
                check(Double(Int.random(in: -100000...100000, using: &generator)) / 8, p)
                check(Double(Int.random(in: -1000000...1000000, using: &generator)) / 1000, p)
                check(Double.random(in: -1...1, using: &generator)
                    * number.mathPow(10, Double(Int.random(in: -20...20, using: &generator))), p)
            }
        }
    }

    // MARK: - Axes

    func testNumericDataToCoordMatchesDataToCoord() {
        let values: [Double] = [0, -0.0, 0.5, 1, 1.49, 2.5, 3, 5, -1, 7.2, 1e9, .nan, .infinity, -.infinity]
        func check(_ axis: Axis, _ name: String) {
            let dataToCoord = axis.makeNumericDataToCoord()
            for value in values {
                XCTAssertEqual(describe(dataToCoord(value)), describe(axis.dataToCoord(value)), "\(name) \(value)")
            }
        }
        let ordinal = OrdinalScale(OrdinalScaleSetting(ordinalMeta: ["a", "b", "c", "d"], extent: [0, 3]))
        let category = Axis("x", ordinal, [10, 400])
        for onBand in [false, true] {
            category.onBand = onBand
            check(category, "category")
            ordinal.setSortInfo(OrdinalSortInfo(ordinalNumbers: [2, 0, 3, 1]))
            check(category, "sorted category")
            ordinal.setSortInfo(nil)
        }
        for scale in [IntervalScale(), TimeScale(TimeScaleSetting(locale: Model(), useUTC: true)),
                      LogScale(LogScaleSetting(logBase: 10))] as [Scale] {
            for extent in [[1.0, 5.0], [3, 3]] {
                scale.setExtent(extent[0], extent[1])
                check(Axis("y", scale, [300, 20]), scale.type)
            }
        }
    }
}
