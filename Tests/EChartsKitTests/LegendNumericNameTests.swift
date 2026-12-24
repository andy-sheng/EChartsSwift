import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// A name in `legend.data` or in a legend action can be a number. The names of series and of data are strings.
final class LegendNumericNameTests: XCTestCase {
    /// The texts of the legend and their colors.
    private func items(_ chart: EChartsView) -> [String] {
        return chart.zr.storage.getDisplayList(true).compactMap { el in
            guard let text = el as? TSpan, text.z == 4, case let .string(fill)? = text.tspanStyle.fill else { return nil }
            return "\(text.tspanStyle.text ?? "nil") \(fill)"
        }
    }

    private func selected(_ chart: EChartsView) -> [String: Bool]? {
        return ((chart.getOption()?["legend"] as? [Any])?.first as? [String: Any])?["selected"] as? [String: Bool]
    }

    private func option(_ legend: [String: Any], _ names: [Any]) -> [String: Any] {
        return [
            "animation": false, "legend": legend, "xAxis": ["type": "category", "data": ["a", "b"]] as [String: Any],
            "yAxis": ["axisLabel": ["show": false]], "series": names.map { ["type": "bar", "name": $0, "data": [1.0, 2.0]] }
        ]
    }

    private func toggle(_ chart: EChartsView, _ name: Any) {
        var payload = Payload(type: "legendToggleSelect")
        payload.other["name"] = name
        chart.dispatchAction(payload)
    }

    /// The item is shown, in the inactive color because no name is identical to the number.
    func testNamesOfSeries() {
        let chart = EChartsView(width: 400, height: 300)
        chart.setOption(option(
            ["data": [["name": 2012.0], ["name": 2013.0]], "selectedMode": "single"], [2012.0, 2013.0]
        ))
        XCTAssertEqual(items(chart), ["2012 #cfd2d7", "2013 #cfd2d7"])
        XCTAssertEqual(selected(chart), ["2012": true, "2013": false])

        var event: Any?
        chart.on("legendselectchanged") { event = ($0 as? ECActionEvent)?["selected"] }
        toggle(chart, "2013")
        XCTAssertEqual(event as? [String: Bool], ["2012": false, "2013": false])
        XCTAssertEqual(selected(chart), ["2012": false, "2013": true])
        chart.dispose()
    }

    func testFormatter() {
        let chart = EChartsView(width: 400, height: 300)
        chart.setOption(option(["data": [2012.0, 2013.5, true, ""] as [Any], "formatter": "L{name}"], [2012.0, 2013.5]))
        XCTAssertEqual(items(chart), ["L2012 #cfd2d7", "L2013.5 #cfd2d7"])
        chart.dispose()
    }

    /// The names of data are compared with ===, so a number finds none of them. As the name of an action it does.
    func testNamesOfData() {
        let chart = EChartsView(width: 400, height: 300)
        chart.setOption([
            "animation": false, "legend": ["data": [2012.0, 2013.0, "2014"] as [Any]],
            "series": [["type": "pie", "data": [
                ["name": "2012", "value": 1.0], ["name": "2013", "value": 2.0], ["name": 2014.0, "value": 3.0]
            ]] as [String: Any]]
        ])
        XCTAssertEqual(items(chart).map { $0.prefix(4) }, ["2014"])

        toggle(chart, 2012.0)
        XCTAssertEqual(selected(chart), ["2012": false, "2013": false, "2014": true])
        let data = chart.ec.getModel()!.getSeriesByIndex(0)!.getData()
        XCTAssertEqual((0..<data.count()).map { data.getName($0) }, ["2014"])
        chart.dispose()
    }
}
