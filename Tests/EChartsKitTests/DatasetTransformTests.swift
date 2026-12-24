// Dataset transforms: numbers from JSON, a transform that the option describes wrongly, and the cost of a
// transform on many rows.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class DatasetTransformTests: XCTestCase {

    private func json(_ text: String) -> Any {
        return try! JSONSerialization.jsonObject(with: Data(text.utf8), options: .fragmentsAllowed)
    }

    private func values(_ source: Any, _ transform: Any, rest: [[String: Any]] = []) -> [Double] {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "animation": false, "xAxis": ["type": "category"] as [String: Any], "yAxis": [:] as [String: Any],
            "dataset": [["source": source] as [String: Any], ["transform": transform] as [String: Any]] + rest,
            "series": [["type": "bar", "datasetIndex": Double(1 + rest.count)] as [String: Any]]
        ])
        let data = ec.getModel()!.getSeriesByIndex(0)!.getData()
        return (0..<data.count()).map { (data.get("y", $0) as? Double) ?? Double.nan }
    }

    // MARK: - numbers and booleans from JSON

    func testFilterThresholdZeroAndOneFromJSON() {
        let rows = json(#"[["a", 0], ["b", 1], ["c", 5], ["d", 0]]"#)
        for (config, expected) in [
            (#"{"dimension": 1, "gte": 0}"#, [0, 1, 5, 0]), (#"{"dimension": 1, "eq": 0}"#, [0, 0]),
            (#"{"dimension": 1, "gt": 0}"#, [1, 5]), (#"{"dimension": 1, "eq": 1}"#, [1]),
            (#"{"dimension": 1, "gte": 1}"#, [1, 5]), (#"{"dimension": 1, "ne": 0}"#, [1, 5]),
            (#"{"dimension": 1, "lt": 1}"#, [0, 0]), ("true", [0, 1, 5, 0])
        ] as [(String, [Double])] {
            XCTAssertEqual(values(rows, ["type": "filter", "config": json(config)] as [String: Any]), expected, config)
        }
        XCTAssertEqual(values(rows, ["type": "filter", "config": json("false")] as [String: Any]), [])
    }

    func testIntRowsAndIntDimension() {
        let rows: [[Any]] = [["a", 3], ["b", 1], ["c", 2]]
        XCTAssertEqual(values(rows, ["type": "sort", "config": ["dimension": 1, "order": "asc"] as [String: Any]] as [String: Any]), [1, 2, 3])
        XCTAssertEqual(values(rows, ["type": "filter", "config": ["dimension": 1, ">=": 2] as [String: Any]] as [String: Any]), [3, 2])
        XCTAssertEqual(values(rows, ["type": "filter", "config": ["dimension": "1", ">=": 2] as [String: Any]] as [String: Any]), [3, 2])
    }

    // MARK: - bad options

    /// echarts.js throws and the chart stays as it was. An app can not catch that, so the transform is
    /// logged and its dataset is empty.
    func testABadTransformLeavesAnEmptyDataset() {
        let rows: [[Any]] = [["a", 3], ["b", 1]]
        let bad: [[String: Any]] = [
            ["type": "filter"], ["type": "filter", "config": ["dimension": "nope", "gt": 0] as [String: Any]],
            ["type": "filter", "config": ["dimension": 1, "between": 0] as [String: Any]], ["type": "filter", "config": "text"],
            ["type": "filter", "config": ["and": 5]], ["type": "sort", "config": ["dimension": 1, "order": "up"] as [String: Any]],
            ["type": "sort", "config": ["dimension": 7, "order": "asc"] as [String: Any]], ["type": "nope"], [:],
            ["type": "sort", "config": [[] as [Any]]]
        ] + ["", " ", "01", "0x1", "1.5", true, 1.5].map { (dimension: Any) in
            // `dimensions[dim]` is a property lookup: only "0" and "1" are indices.
            ["type": "filter", "config": ["dimension": dimension, "gte": 0] as [String: Any]]
        }
        for transform in bad {
            XCTAssertEqual(values(rows, transform), [], "\(transform)")
        }
    }

    func testDatasetsThatReadFromEachOther() {
        let ec = ECharts(width: 400, height: 300)
        let sort: [String: Any] = ["type": "sort", "config": ["dimension": 1, "order": "asc"] as [String: Any]]
        ec.setOption([
            "animation": false, "xAxis": ["type": "category"] as [String: Any], "yAxis": [:] as [String: Any],
            "dataset": [["id": "a", "fromDatasetId": "b", "transform": sort] as [String: Any],
                        ["id": "b", "fromDatasetId": "a", "transform": sort] as [String: Any]],
            "series": [["type": "bar", "datasetId": "a"]]
        ])
        XCTAssertEqual(ec.getModel()?.getSeriesByIndex(0)?.getData().count(), 0)
    }

    func testUnsupportedSource() {
        for source in [5, "text", ["a": 1]] as [Any] {
            let ec = ECharts(width: 400, height: 300)
            ec.setOption([
                "animation": false, "xAxis": ["type": "category"] as [String: Any], "yAxis": [:] as [String: Any],
                "dataset": ["source": source] as [String: Any], "series": [["type": "bar"]]
            ])
            XCTAssertNotNil(ec.getModel(), "\(source)")
        }
    }

    // MARK: - cost

    /// Eight times as many rows must cost about eight times as much, not sixty-four times.
    func testCostGrowsLinearlyWithTheRows() {
        let filter: [String: Any] = ["type": "filter", "config": ["dimension": 1, "gte": 0] as [String: Any]]
        let sort: [String: Any] = ["type": "sort", "config": ["dimension": 1, "order": "asc"] as [String: Any]]
        func rows(_ n: Int) -> [Any] { return (0..<n).map { ["n\($0)", $0 % 101] as [Any] } }
        func objects(_ n: Int) -> [Any] { return (0..<n).map { ["name": "n\($0)", "v": $0 % 101] as [String: Any] } }
        func columns(_ n: Int) -> [String: Any] {
            return ["name": (0..<n).map { "n\($0)" }, "v": (0..<n).map { $0 % 101 }]
        }
        func time(_ option: [String: Any]) -> Double {
            return (0..<3).map { _ -> Double in
                // The time that this thread works. What else the machine does has no influence on it.
                let start = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
                let ec = ECharts(width: 400, height: 300)
                ec.setOption(option)
                return Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - start)
            }.min()!
        }
        func option(_ dataset: [[String: Any]], _ dimension: Any) -> [String: Any] {
            // A symbol-less line keeps the drawing out of the measurement.
            return ["animation": false, "xAxis": ["type": "category"] as [String: Any], "yAxis": [:] as [String: Any], "dataset": dataset,
                    "series": [["type": "line", "showSymbol": false, "encode": ["x": 0, "y": dimension] as [String: Any],
                                "datasetIndex": dataset.count - 1] as [String: Any]]]
        }
        let cases: [(String, (Int) -> [String: Any])] = [
            ("filter", { option([["source": rows($0)], ["transform": filter]], 1) }),
            ("filter, sort", { option([["source": rows($0)], ["transform": [filter, sort]]], 1) }),
            ("object rows", { option([["source": objects($0)], ["transform": ["type": "filter", "config": ["dimension": "v", "gte": 0] as [String: Any]] as [String: Any]]], "v") }),
            ("keyed columns", { option([["source": columns($0)]], "v") })
        ]
        for (name, make) in cases {
            _ = time(make(100))
            let ratio = time(make(4000)) / time(make(500))
            XCTAssertLessThan(ratio, 24, name)
        }
    }
}
