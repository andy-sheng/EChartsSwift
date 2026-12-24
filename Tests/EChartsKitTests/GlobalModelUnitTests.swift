// Ported from echarts/test/ut/spec/model/Global.test.ts — keep in sync with upstream
//
// The numbers of the options are written like an app writes them, i.e. most of them are `Int`.

import XCTest
@testable import EChartsKit

final class GlobalModelUnitTests: XCTestCase {

    private typealias Option = [String: Any]

    private struct OriginModelView {
        let model: SeriesModel?
        let view: ChartView?
    }

    // describe modelAndOptionMapping

    private func getData0(_ chart: ECharts, _ seriesIndex: Int) -> Double {
        return number.numericToNumber(getSeries(chart, seriesIndex)?.getData().get("y", 0))
    }

    private func getSeries(_ chart: ECharts, _ seriesIndex: Int) -> SeriesModel? {
        return getECModel(chart).getComponent("series", Double(seriesIndex)) as? SeriesModel
    }

    private func getModel(_ chart: ECharts, _ type: ComponentMainType, _ index: Int) -> ComponentModel? {
        return getECModel(chart).getComponent(type, Double(index))
    }

    private func countSeries(_ chart: ECharts) -> Int {
        return countModel(chart, "series")
    }

    /// Upstream counts `_componentsMap.get(type)`, which has a hole for a removed component. None of these
    /// cases removes one.
    private func countModel(_ chart: ECharts, _ type: ComponentMainType) -> Int {
        return getECModel(chart).queryComponents(QueryConditionKindB(mainType: type)).count
    }

    private func countChartViews(_ chart: ECharts) -> Int {
        return chart.testChartViews.count
    }

    private func saveOrigins(_ chart: ECharts) -> [OriginModelView] {
        return (0..<countSeries(chart)).map { i in
            let series = getSeries(chart, i)
            return OriginModelView(model: series, view: getChartView(chart, series))
        }
    }

    private func modelEqualsToOrigin(
        _ chart: ECharts, _ idxList: [Int], _ origins: [OriginModelView], _ boolResult: Bool,
        file: StaticString = #filePath, line: UInt = #line
    ) {
        for idx in idxList {
            XCTAssertNotNil(origins[idx].model, "series \(idx)", file: file, line: line)
            XCTAssertEqual(origins[idx].model === getSeries(chart, idx), boolResult,
                           "model of series \(idx)", file: file, line: line)
        }
    }

    private func viewEqualsToOrigin(
        _ chart: ECharts, _ idxList: [Int], _ origins: [OriginModelView], _ boolResult: Bool,
        file: StaticString = #filePath, line: UInt = #line
    ) {
        for idx in idxList {
            XCTAssertNotNil(origins[idx].view, "series \(idx)", file: file, line: line)
            XCTAssertEqual(origins[idx].view === getChartView(chart, getSeries(chart, idx)), boolResult,
                           "view of series \(idx)", file: file, line: line)
        }
    }

    private func assertData0(
        _ chart: ECharts, _ expected: [Double], file: StaticString = #filePath, line: UInt = #line
    ) {
        XCTAssertEqual(expected.indices.map { getData0(chart, $0) }, expected, file: file, line: line)
    }

    private func assertCount(
        _ chart: ECharts, _ count: Int, file: StaticString = #filePath, line: UInt = #line
    ) {
        XCTAssertEqual(countChartViews(chart), count, "chart views", file: file, line: line)
        XCTAssertEqual(countSeries(chart), count, "series", file: file, line: line)
    }

    private func cartesian(_ series: [Option]) -> Option {
        return ["xAxis": ["data": ["a"]], "yAxis": Option(), "series": series]
    }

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

    // MARK: - describe idNoNameNo

    func test_idNoNameNo_sameTypeNotMerge() {
        let option = cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22]],
            ["type": "line", "data": [33]]
        ])
        chart.setOption(option)

        // Not merge
        let origins = saveOrigins(chart)
        chart.setOption(option, notMerge: true)
        assertCount(chart, 3)
        modelEqualsToOrigin(chart, [0, 1, 2], origins, false)
        viewEqualsToOrigin(chart, [0, 1, 2], origins, true)
    }

    func test_idNoNameNo_sameTypeMergeFull() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22]],
            ["type": "line", "data": [33]]
        ]))

        // Merge
        let origins = saveOrigins(chart)
        chart.setOption([
            "series": [
                ["type": "line", "data": [111]],
                ["type": "line", "data": [222]],
                ["type": "line", "data": [333]]
            ] as [Option]
        ])

        assertCount(chart, 3)
        assertData0(chart, [111, 222, 333])
        viewEqualsToOrigin(chart, [0, 1, 2], origins, true)
        modelEqualsToOrigin(chart, [0, 1, 2], origins, true)
    }

    func test_idNoNameNo_sameTypeMergePartial() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22]],
            ["type": "line", "data": [33]]
        ]))

        // Merge
        let origins = saveOrigins(chart)
        chart.setOption([
            "series": [
                ["data": [22222]]
            ] as [Option]
        ])

        assertCount(chart, 3)
        assertData0(chart, [22222, 22, 33])
        viewEqualsToOrigin(chart, [0, 1, 2], origins, true)
        modelEqualsToOrigin(chart, [0, 1, 2], origins, true)
    }

    func test_idNoNameNo_differentTypeMerge() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22]],
            ["type": "line", "data": [33]]
        ]))

        // Merge
        let origins = saveOrigins(chart)
        chart.setOption([
            "series": [
                ["type": "line", "data": [111]],
                ["type": "bar", "data": [222]],
                ["type": "line", "data": [333]]
            ] as [Option]
        ])

        assertCount(chart, 3)
        assertData0(chart, [111, 222, 333])
        XCTAssertEqual(getSeries(chart, 1)?.type, "series.bar")
        modelEqualsToOrigin(chart, [0, 2], origins, true)
        modelEqualsToOrigin(chart, [1], origins, false)
        viewEqualsToOrigin(chart, [0, 2], origins, true)
        viewEqualsToOrigin(chart, [1], origins, false)
    }

    // MARK: - describe idSpecified

    func test_idSpecified_sameTypeNotMerge() {
        let option = cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "id": 20],
            ["type": "line", "data": [33], "id": 30],
            ["type": "line", "data": [44]],
            ["type": "line", "data": [55]]
        ])
        chart.setOption(option)

        assertCount(chart, 5)
        assertData0(chart, [11, 22, 33, 44, 55])

        let origins = saveOrigins(chart)
        chart.setOption(option, notMerge: true)
        assertCount(chart, 5)

        modelEqualsToOrigin(chart, [0, 1, 2, 3, 4], origins, false)
        viewEqualsToOrigin(chart, [0, 1, 2, 3, 4], origins, true)
    }

    func test_idSpecified_sameTypeMerge() {
        let option = cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "id": 20],
            ["type": "line", "data": [33], "id": 30],
            ["type": "line", "data": [44]],
            ["type": "line", "data": [55]]
        ])
        chart.setOption(option)

        let origins = saveOrigins(chart)
        chart.setOption(option)
        assertCount(chart, 5)

        modelEqualsToOrigin(chart, [0, 1, 2, 3, 4], origins, true)
        viewEqualsToOrigin(chart, [0, 1, 2, 3, 4], origins, true)
    }

    func test_idSpecified_differentTypeNotMerge() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "id": 20],
            ["type": "line", "data": [33], "id": 30],
            ["type": "line", "data": [44]],
            ["type": "line", "data": [55]]
        ]))

        let origins = saveOrigins(chart)
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "bar", "data": [22], "id": 20],
            ["type": "line", "data": [33], "id": 30],
            ["type": "bar", "data": [44]],
            ["type": "line", "data": [55]]
        ]), notMerge: true)
        assertCount(chart, 5)

        modelEqualsToOrigin(chart, [0, 1, 2, 3, 4], origins, false)
        viewEqualsToOrigin(chart, [0, 2, 4], origins, true)
        viewEqualsToOrigin(chart, [1, 3], origins, false)
    }

    func test_idSpecified_differentTypeMergeFull() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "id": 20],
            ["type": "line", "data": [33], "id": 30, "name": "a"],
            ["type": "line", "data": [44]],
            ["type": "line", "data": [55]]
        ]))

        let origins = saveOrigins(chart)
        chart.setOption([
            "series": [
                ["type": "line", "data": [11]],
                ["type": "bar", "data": [22], "id": 20, "name": "a"],
                ["type": "line", "data": [33], "id": 30],
                ["type": "bar", "data": [44]],
                ["type": "line", "data": [55]]
            ] as [Option]
        ])
        assertCount(chart, 5)

        modelEqualsToOrigin(chart, [0, 2, 4], origins, true)
        modelEqualsToOrigin(chart, [1, 3], origins, false)
        viewEqualsToOrigin(chart, [0, 2, 4], origins, true)
        viewEqualsToOrigin(chart, [1, 3], origins, false)
    }

    func test_idSpecified_differentTypeMergePartial1() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "id": 20],
            ["type": "line", "data": [33]],
            ["type": "line", "data": [44], "id": 40],
            ["type": "line", "data": [55]]
        ]))

        let origins = saveOrigins(chart)
        chart.setOption([
            "series": [
                ["type": "bar", "data": [444], "id": 40],
                ["type": "line", "data": [333]],
                ["type": "line", "data": [222], "id": 20]
            ] as [Option]
        ])
        assertCount(chart, 5)

        assertData0(chart, [333, 222, 33, 444, 55])
        modelEqualsToOrigin(chart, [0, 1, 2, 4], origins, true)
        modelEqualsToOrigin(chart, [3], origins, false)
        viewEqualsToOrigin(chart, [0, 1, 2, 4], origins, true)
        viewEqualsToOrigin(chart, [3], origins, false)
    }

    func test_idSpecified_differentTypeMergePartial2() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "id": 20]
        ]))

        chart.setOption([
            "series": [
                ["type": "bar", "data": [444], "id": 40],
                ["type": "line", "data": [333]],
                ["type": "line", "data": [222], "id": 20],
                ["type": "line", "data": [111]]
            ] as [Option]
        ])
        assertCount(chart, 4)

        assertData0(chart, [333, 222, 444, 111])
    }

    func test_idSpecified_mergePartialDoNotMapToOtherId() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11], "id": 10],
            ["type": "line", "data": [22], "id": 20]
        ]))

        chart.setOption([
            "series": [
                ["type": "bar", "data": [444], "id": 40]
            ] as [Option]
        ])
        assertCount(chart, 3)

        assertData0(chart, [11, 22, 444])
    }

    func test_idSpecified_idDuplicate() throws {
        #if DEBUG
        // upstream: expect(function () { chart.setOption(option); }).toThrowError(/duplicate/);
        throw XCTSkip("`util.assert` stops the process in a debug build, which XCTest can not catch.")
        #else
        // A released app must survive it: the error is only logged, and both series stay.
        chart.setOption(cartesian([
            ["type": "line", "data": [11], "id": 10],
            ["type": "line", "data": [22], "id": 10]
        ]))
        XCTAssertEqual(countSeries(chart), 2)
        assertData0(chart, [11, 22])
        #endif
    }

    func test_idSpecified_nameTheSameButIdNotTheSame() {
        func xxxx(_ index: Int) -> String? {
            return (getModel(chart, "xAxis", index)?.option as? Option)?["xxxx"] as? String
        }
        func name(_ index: Int) -> String? {
            return (getModel(chart, "xAxis", index)?.option as? Option)?["name"] as? String
        }

        chart.setOption([
            "grid": Option(),
            "xAxis": [
                ["id": "x1", "name": "a", "xxxx": "x1_a"],
                ["id": "x2", "name": "b", "xxxx": "x2_b"]
            ],
            "yAxis": Option()
        ])

        XCTAssertEqual(xxxx(0), "x1_a")
        XCTAssertEqual(xxxx(1), "x2_b")
        XCTAssertEqual(name(1), "b")

        chart.setOption([
            "xAxis": [
                ["id": "k1", "name": "a", "xxxx": "k1_a"],
                ["id": "x2", "name": "a", "xxxx": "x2_a"]
            ]
        ])

        XCTAssertEqual(xxxx(0), "x1_a")
        XCTAssertEqual(xxxx(1), "x2_a")
        XCTAssertEqual(name(1), "a")
        XCTAssertEqual(xxxx(2), "k1_a")
    }

    // MARK: - describe noIdButNameExists

    func test_noIdButNameExists_sameTypeNotMerge() {
        let option = cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "name": "a"],
            ["type": "line", "data": [33], "name": "b"],
            ["type": "line", "data": [44]],
            ["type": "line", "data": [55], "name": "a"]
        ])
        chart.setOption(option)

        XCTAssertFalse(getSeries(chart, 1) === getSeries(chart, 4))

        assertCount(chart, 5)
        assertData0(chart, [11, 22, 33, 44, 55])

        let origins = saveOrigins(chart)
        chart.setOption(option, notMerge: true)
        assertCount(chart, 5)

        modelEqualsToOrigin(chart, [0, 1, 2, 3, 4], origins, false)
        viewEqualsToOrigin(chart, [0, 1, 2, 3, 4], origins, true)
    }

    func test_noIdButNameExists_sameTypeMerge() {
        let option = cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "name": "a"],
            ["type": "line", "data": [33], "name": "b"],
            ["type": "line", "data": [44]],
            ["type": "line", "data": [55], "name": "a"]
        ])
        chart.setOption(option)

        let origins = saveOrigins(chart)
        chart.setOption(option)
        assertCount(chart, 5)

        modelEqualsToOrigin(chart, [0, 1, 2, 3, 4], origins, true)
        viewEqualsToOrigin(chart, [0, 1, 2, 3, 4], origins, true)
    }

    func test_noIdButNameExists_differentTypeNotMerge() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "name": "a"],
            ["type": "line", "data": [33], "name": "b"],
            ["type": "line", "data": [44]],
            ["type": "line", "data": [55], "name": "a"]
        ]))

        let origins = saveOrigins(chart)
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "bar", "data": [22], "name": "a"],
            ["type": "line", "data": [33], "name": "b"],
            ["type": "bar", "data": [44]],
            ["type": "line", "data": [55], "name": "a"]
        ]), notMerge: true)
        assertCount(chart, 5)

        modelEqualsToOrigin(chart, [0, 1, 2, 3, 4], origins, false)
        viewEqualsToOrigin(chart, [0, 2, 4], origins, true)
        viewEqualsToOrigin(chart, [1, 3], origins, false)
    }

    func test_noIdButNameExists_differentTypeMergePartialOneMapTwo() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "name": "a"],
            ["type": "line", "data": [33]],
            ["type": "line", "data": [44], "name": "b"],
            ["type": "line", "data": [55], "name": "a"]
        ]))

        let origins = saveOrigins(chart)
        chart.setOption([
            "series": [
                ["type": "bar", "data": [444], "id": 40],
                ["type": "line", "data": [333]],
                ["type": "bar", "data": [222], "name": "a"]
            ] as [Option]
        ])
        assertCount(chart, 6)

        assertData0(chart, [333, 222, 33, 44, 55, 444])
        modelEqualsToOrigin(chart, [0, 2, 3, 4], origins, true)
        modelEqualsToOrigin(chart, [1], origins, false)
        viewEqualsToOrigin(chart, [0, 2, 3, 4], origins, true)
        viewEqualsToOrigin(chart, [1], origins, false)
    }

    func test_noIdButNameExists_differentTypeMergePartialTwoMapOne() {
        chart.setOption(cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22], "name": "a"]
        ]))

        chart.setOption([
            "series": [
                ["type": "bar", "data": [444], "name": "a"],
                ["type": "line", "data": [333]],
                ["type": "line", "data": [222], "name": "a"],
                ["type": "line", "data": [111]]
            ] as [Option]
        ])
        assertCount(chart, 4)

        assertData0(chart, [333, 444, 222, 111])
    }

    func test_noIdButNameExists_mergePartialCanMapToOtherName() {
        // Consider case: axis.name = 'some label', which can be overwritten.
        chart.setOption(cartesian([
            ["type": "line", "data": [11], "name": 10],
            ["type": "line", "data": [22], "name": 20]
        ]))

        chart.setOption([
            "series": [
                ["type": "bar", "data": [444], "name": 40],
                ["type": "bar", "data": [999], "name": 40],
                ["type": "bar", "data": [777], "id": 70]
            ] as [Option]
        ])
        assertCount(chart, 3)

        assertData0(chart, [444, 999, 777])
    }

    // MARK: - describe ohters

    func test_ohters_aBugCase() {
        func pie(_ center: [String], _ more: Option = [:]) -> Option {
            let common: Option = [
                "type": "pie",
                "radius": ["20%", "25%"],
                "center": center,
                "avoidLabelOverlap": true,
                "label": ["show": true, "position": "center", "fontSize": "30", "fontWeight": "bold"] as Option,
                "data": [["value": 135, "name": "视频广告"], ["value": 1548]] as [Option]
            ]
            return common.merging(more) { $1 }
        }
        chart.setOption([
            "series": [
                pie(["20%", "20%"], ["emphasis": ["scale": false, "label": ["show": true]] as Option])
            ]
        ])

        chart.setOption([
            "series": [pie(["20%", "20%"]), pie(["60%", "20%"])]
        ], notMerge: true)

        assertCount(chart, 2)
    }

    func test_ohters_color() {
        func backgroundColor() -> String? {
            return (getECModel(chart).option as? Option)?["backgroundColor"] as? String
        }
        var option = cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22]],
            ["type": "line", "data": [33]]
        ])
        option["backgroundColor"] = "rgba(1,1,1,1)"
        chart.setOption(option)
        XCTAssertEqual(backgroundColor(), "rgba(1,1,1,1)")

        // Not merge
        chart.setOption([
            "backgroundColor": "#fff"
        ], notMerge: true)

        XCTAssertEqual(backgroundColor(), "#fff")
    }

    func test_ohters_innerId() {
        var option = cartesian([
            ["type": "line", "data": [11]],
            ["type": "line", "data": [22]]
        ])
        option["toolbox"] = ["feature": ["dataZoom": Option()]]
        option["dataZoom"] = [
            ["type": "inside", "id": "a"],
            ["type": "slider", "id": "b"]
        ]
        chart.setOption(option)

        XCTAssertEqual(countModel(chart, "dataZoom"), 4)
        XCTAssertEqual(getModel(chart, "dataZoom", 0)?.id, "a")
        XCTAssertEqual(getModel(chart, "dataZoom", 1)?.id, "b")

        // Merge
        chart.setOption([
            "dataZoom": [
                ["type": "slider", "id": "c"],
                ["type": "slider", "name": "x"]
            ]
        ])

        XCTAssertEqual(countModel(chart, "dataZoom"), 5)
        XCTAssertEqual(getModel(chart, "dataZoom", 0)?.id, "a")
        XCTAssertEqual(getModel(chart, "dataZoom", 1)?.id, "b")
        XCTAssertEqual(getModel(chart, "dataZoom", 4)?.id, "c")
    }
}
