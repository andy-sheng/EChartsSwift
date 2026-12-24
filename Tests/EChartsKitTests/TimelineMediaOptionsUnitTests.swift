// Ported from echarts/test/ut/spec/model/timelineMediaOptions.test.ts — keep in sync with upstream
//
// The numbers of the options are written like an app writes them, i.e. most of them are `Int`.

import XCTest
@testable import EChartsKit

final class TimelineMediaOptionsUnitTests: XCTestCase {

    private typealias Option = [String: Any]

    private func getData0(_ chart: ECharts, _ seriesIndex: Double) -> Double {
        return number.numericToNumber(getSeries(chart, seriesIndex)?.getData().get("y", 0))
    }
    private func getSeries(_ chart: ECharts, _ seriesIndex: Double) -> SeriesModel? {
        return chart.getModel()?.getComponent("series", seriesIndex) as? SeriesModel
    }
    private func getLegendOption(_ chart: ECharts, _ key: String) -> Double? {
        let value = (chart.getModel()?.getComponent("legend", 0)?.option as? Option)?[key]
        return value == nil ? nil : number.numericToNumber(value)
    }
    private func getTimelineComponent(_ chart: ECharts) -> TimelineModel? {
        return chart.getModel()?.getComponent("timeline", 0) as? TimelineModel
    }

    private var chart: ECharts!

    override func setUp() {
        super.setUp()
        chart = ECharts(width: 10, height: 10)
    }

    override func tearDown() {
        chart.dispose()
        chart = nil
        super.tearDown()
    }

    private let mediaHasDefault: [Option] = [
        [
            "query": ["maxWidth": 670, "minWidth": 550],
            "option": ["legend": ["left": 50]]
        ],
        [
            "option": ["legend": ["left": 100]]
        ]
    ]

    private let timelineOptions: [Option] = [
        ["series": ["type": "line", "data": [88]] as Option],
        ["series": ["type": "line", "data": [99]] as Option]
    ]

    // describe parse_timeline_media_option

    func test_parse_media_has_baseOption_has_default() {
        let option: Option = [
            "baseOption": [
                "xAxis": ["data": ["a"]],
                "yAxis": Option(),
                "legend": ["left": 10],
                "series": ["name": "a", "type": "line", "data": [11]] as Option
            ] as Option,
            "legend": ["left": 999, "right": 123], // Illegal, should be ignored
            "media": mediaHasDefault
        ]
        chart.setOption(option)
        XCTAssertEqual(getLegendOption(chart, "left"), 100)
        XCTAssertNotEqual(getLegendOption(chart, "right"), 123)

        chart.resize(width: 600, height: 10)
        XCTAssertEqual(getLegendOption(chart, "left"), 50)
    }

    func test_parse_media_no_baseOption_has_default() {
        let option: Option = [
            "xAxis": ["data": ["a"]],
            "yAxis": Option(),
            "legend": ["left": 10],
            "series": ["name": "a", "type": "line", "data": [11]] as Option,
            "media": mediaHasDefault
        ]
        chart.setOption(option)
        XCTAssertEqual(getLegendOption(chart, "left"), 100)

        chart.resize(width: 600, height: 10)
        XCTAssertEqual(getLegendOption(chart, "left"), 50)
    }

    func test_parse_media_no_baseOption_no_default() {
        let option: Option = [
            "xAxis": ["data": ["a"]],
            "yAxis": Option(),
            "legend": ["left": 10],
            "series": ["name": "a", "type": "line", "data": [11]] as Option,
            "media": [mediaHasDefault[0]]
        ]
        chart.setOption(option)
        XCTAssertEqual(getLegendOption(chart, "left"), 10)

        chart.resize(width: 600, height: 10)
        XCTAssertEqual(getLegendOption(chart, "left"), 50)
    }

    func test_parse_timeline_media_has_baseOption() {
        let option: Option = [
            "baseOption": [
                "timeline": ["axisType": "category"],
                "xAxis": ["data": ["a"]],
                "yAxis": Option(),
                "legend": ["left": 10],
                "series": ["name": "a", "type": "line", "data": [11]] as Option
            ] as Option,
            "legend": ["left": 999, "right": 123], // Illegal, should be ignored
            "media": mediaHasDefault,
            "options": timelineOptions
        ]
        chart.setOption(option)
        XCTAssertEqual(getLegendOption(chart, "left"), 100)
        XCTAssertEqual(getData0(chart, 0), 88)
        XCTAssertNotEqual(getLegendOption(chart, "right"), 123)
        XCTAssertNotNil(getTimelineComponent(chart))

        chart.resize(width: 600, height: 10)
        XCTAssertEqual(getData0(chart, 0), 88)
        XCTAssertEqual(getLegendOption(chart, "left"), 50)

        chart.setOption(["timeline": ["currentIndex": 1]])
        XCTAssertEqual(getData0(chart, 0), 99)
        XCTAssertEqual(getLegendOption(chart, "left"), 50)
    }

    func test_parse_timeline_media_no_baseOption() {
        let option: Option = [
            "timeline": ["axisType": "category"],
            "xAxis": ["data": ["a"]],
            "yAxis": Option(),
            "legend": ["left": 10],
            "series": ["name": "a", "type": "line", "data": [11]] as Option,
            "media": mediaHasDefault,
            "options": timelineOptions
        ]
        chart.setOption(option)
        XCTAssertEqual(getLegendOption(chart, "left"), 100)
        XCTAssertEqual(getData0(chart, 0), 88)
        XCTAssertNotNil(getTimelineComponent(chart))

        chart.resize(width: 600, height: 10)
        XCTAssertEqual(getData0(chart, 0), 88)
        XCTAssertEqual(getLegendOption(chart, "left"), 50)

        chart.setOption(["timeline": ["currentIndex": 1]])
        XCTAssertEqual(getData0(chart, 0), 99)
        XCTAssertEqual(getLegendOption(chart, "left"), 50)
    }

    func test_parse_timeline_has_baseOption() {
        let option: Option = [
            "baseOption": [
                "timeline": ["axisType": "category"],
                "xAxis": ["data": ["a"]],
                "yAxis": Option(),
                "legend": Option(),
                "series": ["name": "a", "type": "line", "data": [11]] as Option
            ] as Option,
            "legend": ["right": 123], // Illegal, should be ignored
            "options": timelineOptions
        ]
        chart.setOption(option)
        XCTAssertEqual(getData0(chart, 0), 88)
        XCTAssertNotEqual(getLegendOption(chart, "right"), 123)
        XCTAssertNotNil(getTimelineComponent(chart))

        chart.setOption(["timeline": ["currentIndex": 1]])
        XCTAssertEqual(getData0(chart, 0), 99)
    }

    func test_parse_timeline_has_baseOption_compat() {
        let option: Option = [
            "timeline": ["axisType": "category"],
            "baseOption": [
                "xAxis": ["data": ["a"]],
                "yAxis": Option(),
                "legend": Option(),
                "series": ["name": "a", "type": "line", "data": [11]] as Option
            ] as Option,
            "legend": ["right": 123], // Illegal, should be ignored
            "options": timelineOptions
        ]
        chart.setOption(option)
        XCTAssertEqual(getData0(chart, 0), 88)
        XCTAssertNotEqual(getLegendOption(chart, "right"), 123)
        XCTAssertNotNil(getTimelineComponent(chart))

        chart.setOption(["timeline": ["currentIndex": 1]])
        XCTAssertEqual(getData0(chart, 0), 99)
    }

    func test_parse_timeline_no_baseOption() {
        let option: Option = [
            "timeline": ["axisType": "category"],
            "xAxis": ["data": ["a"]],
            "yAxis": Option(),
            "legend": Option(),
            "series": ["name": "a", "type": "line", "data": [11]] as Option,
            "options": timelineOptions
        ]
        chart.setOption(option)
        XCTAssertEqual(getData0(chart, 0), 88)
        XCTAssertNotEqual(getLegendOption(chart, "right"), 123)
        XCTAssertNotNil(getTimelineComponent(chart))

        chart.setOption(["timeline": ["currentIndex": 1]])
        XCTAssertEqual(getData0(chart, 0), 99)
    }

    // describe timeline_onceMore

    private func twoLines(_ a: Int, _ b: Int) -> Option {
        return ["series": [
            ["type": "line", "data": [a]] as Option,
            ["type": "line", "data": [b]] as Option
        ]]
    }

    func test_timeline_setOptionOnceMore_baseOption() {
        let option: Option = [
            "baseOption": [
                "timeline": ["axisType": "category", "autoPlay": false, "playInterval": 1000] as Option,
                "xAxis": ["data": ["a"]],
                "yAxis": Option()
            ] as Option,
            "options": [twoLines(11, 22), twoLines(111, 222)]
        ]
        chart.setOption(option)

        XCTAssertEqual(getData0(chart, 0), 11)
        XCTAssertEqual(getData0(chart, 1), 22)

        chart.setOption(["xAxis": ["data": ["b"]]])

        XCTAssertEqual(getData0(chart, 0), 11)
        XCTAssertEqual(getData0(chart, 1), 22)

        chart.setOption(["xAxis": ["data": ["c"]], "timeline": ["currentIndex": 1]])

        XCTAssertEqual(getData0(chart, 0), 111)
        XCTAssertEqual(getData0(chart, 1), 222)
    }

    func test_timeline_setOptionOnceMore_substitudeTimelineOptions() {
        let option: Option = [
            "baseOption": [
                "timeline": [
                    "axisType": "category", "autoPlay": false, "playInterval": 1000, "currentIndex": 2
                ] as Option,
                "xAxis": ["data": ["a"]],
                "yAxis": Option()
            ] as Option,
            "options": [twoLines(11, 22), twoLines(111, 222), twoLines(1111, 2222)]
        ]
        chart.setOption(option)

        XCTAssertEqual(getData0(chart, 0), 1111)
        XCTAssertEqual(getData0(chart, 1), 2222)

        chart.setOption([
            "baseOption": [
                "backgroundColor": "#987654",
                "xAxis": ["data": ["b"]]
            ] as Option,
            "options": [twoLines(55, 66), twoLines(555, 666)]
        ])

        XCTAssertEqual(chart.getOption()?["backgroundColor"] as? String, "#987654")
        XCTAssertEqual(getData0(chart, 0), 1111)
        XCTAssertEqual(getData0(chart, 1), 2222)

        chart.setOption(["timeline": ["currentIndex": 0]])

        XCTAssertEqual(getData0(chart, 0), 55)
        XCTAssertEqual(getData0(chart, 1), 66)

        chart.setOption(["timeline": ["currentIndex": 2]])

        // no 1111 2222 any more, replaced totally by new timeline.
        XCTAssertEqual(getData0(chart, 0), 55)
        XCTAssertEqual(getData0(chart, 1), 66)
    }
}
