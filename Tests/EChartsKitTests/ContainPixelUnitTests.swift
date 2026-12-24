// Ported from echarts/test/ut/spec/api/containPixel.test.ts — keep in sync with upstream

import XCTest
@testable import EChartsKit

final class ContainPixelUnitTests: XCTestCase {

    private typealias Option = [String: Any]

    private var chart: ECharts!

    override func setUp() {
        super.setUp()
        ECharts.registerMap("test1", testGeoJson(2000, 3000, 5000, 8000))
        ECharts.registerMap("test2", testGeoJson(200, 300, 500, 800))
        chart = createChart(width: 200, height: 150)
    }

    override func tearDown() {
        chart.dispose()
        chart = nil
        super.tearDown()
    }

    func test_geo() {
        chart.setOption([
            "geo": [
                ["id": "aa", "left": 10, "right": "50%", "top": 30, "bottom": 40, "map": "test1"],
                ["id": "bb", "layoutCenter": ["50%", 50] as [Any], "layoutSize": 20, "aspectScale": 1, "map": "test2"],
                [
                    "id": "cc", "aspectScale": 1, "left": 0, "width": "50%", "top": 0, "height": "50%",
                    "zoom": 0.5, // test roam
                    "map": "test1"
                ]
            ] as [Option],
            "series": [
                ["id": "k1", "type": "scatter", "coordinateSystem": "geo", "geoIndex": 1],
                ["id": "k2", "type": "scatter", "coordinateSystem": "geo"]
            ] as [Option]
        ])

        let width = chart.getWidth()

        XCTAssertTrue(chart.containPixel("geo", [15, 30]))
        XCTAssertFalse(chart.containPixel("geo", [9.5, 30]))
        XCTAssertTrue(chart.containPixel(["geoIndex": 1], [width / 2, 50]))
        XCTAssertFalse(chart.containPixel(["geoIndex": 1], [10, 20]))
        XCTAssertFalse(chart.containPixel(["geoId": "cc"], [0, 0]))
    }

    func test_map() {
        chart.setOption([
            "series": [
                [
                    "id": "k1", "type": "map", "map": "test1",
                    "left": 10, "right": "50%", "top": 30, "bottom": 40
                ],
                [
                    "id": "k2", "type": "map", "map": "test2",
                    "layoutCenter": ["50%", 50] as [Any], "layoutSize": 20, "aspectScale": 1
                ]
            ] as [Option]
        ])

        let width = chart.getWidth()

        XCTAssertTrue(chart.containPixel("series", [15, 30]))
        XCTAssertFalse(chart.containPixel("series", [9.5, 30]))
        XCTAssertTrue(chart.containPixel(["seriesId": "k2"], [width / 2, 50]))
        XCTAssertFalse(chart.containPixel(["seriesId": 1], [10, 20]))
    }

    func test_cartesian() {
        chart.setOption([
            "geo": [ // Should not affect grid converter.
                ["map": "test1"]
            ],
            "grid": [
                [
                    "id": "g0", "left": 10, "right": "50%", "top": 30, "bottom": 40,
                    "containLabel": false, "outerBoundsMode": "none"
                ],
                [
                    "id": "g1", "left": "50%", "right": 20, "top": 30, "bottom": 40,
                    "containLabel": false, "outerBoundsMode": "none"
                ]
            ] as [Option],
            "xAxis": [
                ["id": "x0", "type": "value", "min": -500, "max": 3000, "gridId": "g0"],
                ["id": "x1", "type": "value", "min": -50, "max": 300, "gridId": "g0"],
                ["id": "x2", "type": "value", "min": -50, "max": 300, "gridId": "g1"]
            ] as [Option],
            "yAxis": [
                ["id": "y0", "type": "value", "min": 6000, "max": 9000, "gridId": "g0"],
                // test inverse
                ["id": "y1", "type": "value", "inverse": true, "min": 600, "max": 900, "gridId": "g1"]
            ] as [Option],
            "series": [
                ["id": "k1", "type": "scatter", "data": [[1000, 700]]],
                ["id": "k2", "type": "scatter", "data": [[100, 800]]],
                ["id": "j1", "type": "scatter", "data": [[100, 800]], "xAxisIndex": 1],
                ["id": "i1", "type": "scatter", "data": [Any](), "xAxisId": "x2", "yAxisId": "y1"]
            ] as [Option]
        ])

        let width = chart.getWidth()

        XCTAssertTrue(chart.containPixel("grid", [15, 30]))
        XCTAssertFalse(chart.containPixel("grid", [9.5, 30]))
        XCTAssertTrue(chart.containPixel(["gridIndex": 1], [width / 2, 50]))
        XCTAssertFalse(chart.containPixel(["gridIndex": 1], [10, 20]))
    }

    func test_graph() {
        chart.setOption([
            "geo": [ // Should not affect graph converter.
                ["map": "test1"]
            ],
            "series": [
                [
                    "id": "k1", "type": "graph",
                    "left": 10, "right": "50%", "top": 30, "bottom": 40,
                    "data": [["x": 1000, "y": 2000], ["x": 1000, "y": 5000], ["x": 3000, "y": 5000], ["x": 3000, "y": 2000]],
                    "links": [Any]()
                ] as Option
            ]
        ])

        XCTAssertTrue(chart.containPixel("series", [15, 35]))
        XCTAssertFalse(chart.containPixel("series", [3, 4]))
    }
}
