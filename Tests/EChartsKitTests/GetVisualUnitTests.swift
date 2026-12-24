// Ported from echarts/test/ut/spec/api/getVisual.test.ts — keep in sync with upstream

import XCTest
@testable import EChartsKit

final class GetVisualUnitTests: XCTestCase {

    private typealias Option = [String: Any]

    // TODO
    // test each chart type, which may set visual on view which can not get from List.
    // each of which should test visual map.
    // symbol and symbolSize should be tested.

    private var chart: ECharts!

    override func setUp() {
        super.setUp()
        chart = createChart()
    }

    override func tearDown() {
        chart.dispose()
        chart = nil
        super.tearDown()
    }

    /// A color is a plain string or, if it comes from the palette, a `ZRColor`.
    private func color(_ finder: Option) -> String? {
        let color = chart.getVisual(finder, "color")
        if case .color(let string)? = color as? EChartsKit.ZRColor {
            return string
        }
        return color as? String
    }

    func test_scatter() {
        chart.setOption([
            "xAxis": Option(),
            "yAxis": Option(),
            "color": ["#000", "#111", "#222"],
            "visualMap": [
                "seriesIndex": 3,
                "dimension": 1,
                "min": 0,
                "max": 10000,
                "inRange": ["color": "red"]
            ] as Option,
            "series": [
                [
                    "id": "k0",
                    "type": "scatter",
                    "data": [[1000, 700], [333, 222]]
                ],
                [
                    "id": "k1",
                    "type": "scatter",
                    "data": [[10, 7]],
                    "itemStyle": ["color": "#fff"]
                ],
                [
                    "id": "k2",
                    "type": "scatter",
                    "data": [
                        [10, 7],
                        ["value": [333, 222], "itemStyle": ["color": "#ff0"]] as Option
                    ] as [Any],
                    "itemStyle": ["color": "#eee"]
                ],
                [
                    "id": "k3",
                    "type": "scatter",
                    "data": [
                        [10, 7],
                        ["value": [333, 9999], "itemStyle": ["color": "red"]] as Option
                    ] as [Any],
                    "itemStyle": ["color": "#eee"]
                ]
            ] as [Option]
        ])

        XCTAssertEqual(color(["dataIndex": 1]), "#000")

        XCTAssertEqual(color(["dataIndex": 0, "seriesIndex": 1]), "#fff")
        XCTAssertEqual(color(["seriesIndex": 1]), "#fff")

        XCTAssertEqual(color(["dataIndex": 1, "seriesId": "k2"]), "#ff0")
        XCTAssertEqual(color(["seriesId": "k2"]), "#eee")

        XCTAssertEqual(color(["dataIndex": 1, "seriesId": "k3"]), "red")
        XCTAssertEqual(color(["seriesId": "k3"]), "#eee")
    }

    func test_dataZoom() {
        chart.setOption([
            "xAxis": Option(),
            "yAxis": Option(),
            "color": ["#000", "#111", "#222"],
            "dataZoom": ["xAxisIndex": 0, "startValue": 45],
            "series": [
                [
                    "id": "k2",
                    "type": "scatter",
                    "data": [
                        [10, 7],
                        [20, 7],
                        [30, 7],
                        [40, 7],
                        ["value": [50, 222], "itemStyle": ["color": "#ff0"]] as Option
                    ] as [Any],
                    "itemStyle": ["color": "#eee"]
                ] as Option
            ]
        ])

        XCTAssertEqual(color(["dataIndex": 4, "seriesId": "k2"]), "#ff0")
        XCTAssertEqual(color(["dataIndexInside": 0, "seriesId": "k2"]), "#ff0")
        XCTAssertEqual(color(["dataIndex": 1, "seriesId": "k2"]), "#eee")
    }
}
