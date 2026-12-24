import Foundation
import XCTest
import ZRenderKit
@testable import EChartsKit

/// `calendar.range` comes from the app or from a server. A value that is not a range of dates must not
/// take the app down, neither when the chart is created nor when a merge breaks a working calendar.
final class CalendarRangeTests: XCTestCase {
    private func option(_ range: Any?) -> [String: Any] {
        var calendar: [String: Any] = ["cellSize": ["auto", 20.0] as [Any]]
        calendar["range"] = range
        return [
            "animation": false,
            "visualMap": ["min": 0.0, "max": 10.0, "show": false] as [String: Any],
            "calendar": calendar,
            "series": [[
                "type": "heatmap", "coordinateSystem": "calendar",
                "data": [["2017-02-03", 3.0], ["2017-02-04", 8.0]] as [Any]
            ] as [String: Any]] as [Any]
        ]
    }

    private func cells(_ chart: EChartsView) -> Int {
        var count = 0
        for model in chart.ec.getModel()?.getSeries() ?? [] {
            let data = model.getData()
            for i in 0..<data.count() where data.getItemGraphicEl(i) != nil { count += 1 }
        }
        return count
    }

    func testRangesThatAreNoDates() {
        let ranges: [Any?] = [
            nil, NSNull(), "", "foo", "2017-02-", 12.5, Double.nan, [Any](), [""], ["", ""], ["foo", "bar"],
            ["2017-02-01", ""], ["", "2017-02-01"], ["2017-02-01", NSNull()] as [Any], ["a": 1.0] as [String: Any]
        ]
        for range in ranges {
            let name = String(describing: range)
            let chart = EChartsView(width: 600, height: 200)
            chart.setOption(option(range))
            _ = chart.zr.storage.getDisplayList(true)
            XCTAssertEqual(cells(chart), 0, name)

            // The chart is still usable, and it can be broken after it was fine.
            chart.setOption(["calendar": ["range": "2017-02"] as [String: Any]])
            XCTAssertEqual(cells(chart), 2, name)
            chart.setOption(["calendar": ["range": range ?? NSNull()] as [String: Any]])
            _ = chart.zr.storage.getDisplayList(true)
            var size = ZRenderResizeOpt()
            size.width = 500.0
            size.height = 200.0
            chart.resize(size)
            chart.dispose()
        }
    }

    func testRangesThatAreDates() {
        let ranges: [Any] = [
            "2017", 2017, 2017.0, "2017-02", "2017-02-03", ["2017-02"], ["2017-01-20", "2017-03-05"],
            ["2017-03-05", "2017-01-20"], "2017/02"
        ]
        for range in ranges {
            let chart = EChartsView(width: 600, height: 200)
            chart.setOption(option(range))
            XCTAssertGreaterThan(cells(chart), 0, String(describing: range))
            chart.dispose()
        }
    }
}
