// The `ecStat:*` dataset transforms against the output of echarts-stat (upstream/echarts/test/lib/ecStat.min.js).

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class EcStatTransformTests: XCTestCase {

    private typealias Option = [String: Any]

    /// The rows of both results as text, numbers with up to 6 significant digits.
    private func rows(_ source: [[Any]], _ type: String, _ config: Option, dimensions: [String]? = nil) -> (String, String) {
        var dataset: Option = ["source": source]
        if let dimensions = dimensions { dataset["dimensions"] = dimensions }
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "animation": false,
            "dataset": [
                dataset,
                ["transform": ["type": type, "config": config] as Option] as Option,
                ["fromDatasetIndex": 1.0, "fromTransformResult": 1.0] as Option
            ],
            "xAxis": Option(), "yAxis": Option(),
            "series": ["type": "scatter", "datasetIndex": 1.0] as Option
        ])
        func text(_ index: Double) -> String {
            let model = ec.getModel()!.getComponent("dataset", index) as! DatasetModel
            let data = (model.getSourceManager().getSource()?.data as? [Any]) ?? []
            return data.map { row in
                ((row as? [Any]) ?? []).map { ($0 as? Double).map { String(format: "%.6g", $0) } ?? "\($0)" }
                    .joined(separator: ",")
            }.joined(separator: "; ")
        }
        return (text(1), text(2))
    }

    private let points: [[Any]] = [[1.0, 2.0], [2.0, 3.0], [3.0, 5.0], [4.0, 4.0], [5.0, 9.0], [6.0, 7.0], [7.0, 12.0]]

    func testHistogramRoundsTheCentersAsJSDoes() {
        // 2.5 -> 3 and 12.5 -> 13
        let expected = "3,3,0,5,0 - 5; 8,3,5,10,5 - 10; 13,1,10,15,10 - 15"
        for method in ["squareRoot", "scott"] {
            XCTAssertEqual(rows(points, "ecStat:histogram", ["dimensions": [1.0], "method": method]).0, expected, method)
        }
    }

    /// 'scott' and 'freedmanDiaconis' divide by the spread of the values, and there is no nice step in it.
    func testHistogramOfEqualValues() {
        let equal: [[Any]] = [[2.5, 1.0], [2.5, 2.0], [2.5, 3.0]]
        XCTAssertEqual(rows(equal, "ecStat:histogram", Option()).0, "nan,3,nan,nan,NaN - NaN")
        XCTAssertEqual(rows(equal, "ecStat:histogram", ["method": "sturges"]).0, "nan,3,nan,nan,NaN - NaN")
        XCTAssertEqual(rows(equal, "ecStat:histogram", ["method": "scott"]).0, "")
        XCTAssertEqual(rows(equal, "ecStat:histogram", ["method": "freedmanDiaconis"]).0, "")
        let whole: [[Any]] = [[2.0, 1.0], [2.0, 2.0], [2.0, 3.0]]
        XCTAssertEqual(rows(whole, "ecStat:histogram", Option()).0, "2,0,1,2,1 - 2; 3,3,2,3,2 - 3")
    }

    func testRegression() {
        XCTAssertEqual(rows(points, "ecStat:regression", ["method": "linear"]).0.components(separatedBy: ",").last, "y = 1.5x + 0")
        XCTAssertEqual(rows(points, "ecStat:regression", ["method": "linearThroughOrigin"]).0,
                       "1,1.5,; 2,3,; 3,4.5,; 4,6,; 5,7.5,; 6,9,; 7,10.5,y = 1.5x")
        // Dimensions by name
        let named = rows(points, "ecStat:regression", ["method": "linear", "dimensions": ["b", "a"]], dimensions: ["a", "b"]).0
        XCTAssertEqual(named, rows(points, "ecStat:regression", ["method": "linear", "dimensions": [1.0, 0.0]]).0)
        XCTAssertFalse(named.isEmpty)
    }

    func testClusteringOutputDimensions() {
        let config: Option = ["clusterCount": 2.0, "outputType": "single", "outputClusterIndexDimension": 2.0]
        let plain = "1,2,0; 2,3,0; 3,5,0; 4,4,0; 5,9,1; 6,7,1; 7,12,1"
        XCTAssertEqual(rows(points, "ecStat:clustering", config).0, plain)
        // Only an array has an effect, and a negative index none.
        for value: Any in [3.0, [-1.0]] {
            XCTAssertEqual(rows(points, "ecStat:clustering", config.merging(["outputCentroidDimensions": value]) { $1 }).0, plain)
        }
        XCTAssertTrue(rows(points, "ecStat:clustering", config.merging(["outputCentroidDimensions": [3.0, 4.0]]) { $1 }).0
            .hasPrefix("1,2,0,2.5,3.5; "))
    }

    /// `+x.toFixed(p)` looks at the exact value: 2.675 is a little less than it seems to be.
    func testAverageLineRoundsAsJSDoes() {
        XCTAssertEqual(number.toFixedNumberJS(2.675, 2), 2.67)
        XCTAssertEqual(number.toFixedNumberJS(2.5, 0), 3)
        XCTAssertEqual(number.toFixedNumberJS(-0.125, 2), -0.13)
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "animation": false, "xAxis": ["type": "category", "data": ["a", "b"]] as Option, "yAxis": Option(),
            "series": ["type": "bar", "data": [2.65, 2.7],
                       "markLine": ["data": [["type": "average"] as Option]] as Option] as Option
        ])
        let texts = ec.getStorage().getDisplayList(true).compactMap { ($0 as? TSpan)?.tspanStyle?.text }
        XCTAssertTrue(texts.contains("2.67"), "\(texts)")
    }
}
