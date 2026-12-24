// Ported from echarts/test/ut/spec/component/dataZoom/helper.test.ts — keep in sync with upstream

import XCTest
@testable import EChartsKit

final class DataZoomHelperUnitTests: XCTestCase {

    private typealias Option = [String: Any]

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

    private func axes(_ count: Int) -> [Any] {
        return (0..<count).map { _ in Option() }
    }

    private func dataZoom(_ id: String, _ xAxisIndex: [Int], _ yAxisIndex: [Int]) -> Option {
        return ["id": id, "xAxisIndex": xAxisIndex, "yAxisIndex": yAxisIndex]
    }

    // upstream writes `expect(dzModels.length === 3)`, which asserts nothing. The ids are compared
    //   here, so the number is checked as well.
    private func effectedIds(_ type: String, _ other: Option = [:]) -> [String] {
        var payload = Payload(type: type)
        payload.other = other
        return findEffectedDataZooms(getECModel(chart), payload).map { $0.id }
    }

    func test_findLinkedNodes_base() {
        chart.setOption([
            "xAxis": axes(6),
            "yAxis": axes(6),
            "dataZoom": [
                dataZoom("dz0", [1, 2], [0]),
                dataZoom("dz1", [3], [1]),
                dataZoom("dz2", [5], []),
                dataZoom("dz3", [2, 5], [])
            ]
        ])

        XCTAssertEqual(effectedIds("dataZoom", ["dataZoomIndex": 0]), ["dz0", "dz3", "dz2"])
    }

    func test_findLinkedNodes_crossXY() {
        chart.setOption([
            "xAxis": axes(10),
            "yAxis": axes(10),
            "dataZoom": [
                dataZoom("dz0", [1, 2], [0]),
                dataZoom("dz1", [3], [3, 0]),
                dataZoom("dz2", [6, 3], [9]),
                dataZoom("dz3", [5, 3], []),
                dataZoom("dz4", [8], [4])
            ]
        ])

        XCTAssertEqual(effectedIds("dataZoom", ["dataZoomIndex": 0]), ["dz0", "dz1", "dz2", "dz3"])
    }

    func test_findLinkedNodes_emptySourceModel() {
        chart.setOption([
            "xAxis": axes(9),
            "yAxis": axes(9),
            "dataZoom": [
                dataZoom("dz0", [1, 2], [0]),
                dataZoom("dz1", [3], [3, 0]),
                dataZoom("dz2", [6, 3], [9]),
                dataZoom("dz3", [5, 3], []),
                dataZoom("dz4", [8], [4])
            ]
        ])

        // upstream writes `expect(dzModels.length === 0)`, which asserts nothing and is not what
        //   happens: a payload without an index, id or name selects every dataZoom.
        XCTAssertEqual(effectedIds("other"), ["dz0", "dz1", "dz2", "dz3", "dz4"])
    }
}
