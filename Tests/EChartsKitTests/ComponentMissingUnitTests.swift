// Ported from echarts/test/ut/spec/model/componentMissing.test.ts — keep in sync with upstream
//
// upstream installs only `PieChart` and `TitleComponent` with `use([...])` and checks that the other
//   components are reported. The port has no `use()`: `ECharts.installOnce` installs everything, so the
//   'Should report grid / dataZoom / funnel ... missing error' cases can not happen. The test below checks
//   what takes their place: nothing upstream offers is missing.

import XCTest
@testable import EChartsKit

final class ComponentMissingUnitTests: XCTestCase {

    // upstream: BUITIN_COMPONENTS_MAP and BUILTIN_CHARTS_MAP in model/Global.ts
    private let builtinComponents = [
        "grid", "polar", "geo", "singleAxis", "parallel", "calendar", "matrix", "graphic", "toolbox", "tooltip",
        "axisPointer", "brush", "title", "timeline", "markPoint", "markLine", "markArea", "legend", "dataZoom",
        "visualMap", "xAxis", "yAxis", "angleAxis", "radiusAxis", "dataset"
    ]
    private let builtinCharts = [
        "line", "bar", "pie", "scatter", "radar", "map", "tree", "treemap", "graph", "chord", "gauge", "funnel",
        "parallel", "sankey", "boxplot", "candlestick", "effectScatter", "lines", "heatmap", "pictorialBar",
        "themeRiver", "sunburst", "custom"
    ]

    private func errors(_ option: [String: Any], theme: Any? = nil) -> String {
        let chart = createChart(theme: theme)
        defer { chart.dispose() }
        return captureStandardOutput { chart.setOption(option) }
    }

    func test_noBuiltinComponentIsMissing() {
        ECharts.installOnce()
        XCTAssertEqual(builtinComponents.filter { !ComponentModel.hasClass($0) }, [])
        XCTAssertEqual(builtinCharts.filter { ComponentModel.getClass("series", $0, false) == nil }, [])
        XCTAssertFalse(errors(["xAxis": [String: Any](), "yAxis": [String: Any](), "series": [Any]()])
            .contains("is used but not imported"))
        XCTAssertFalse(errors(["dataZoom": [String: Any]()]).contains("is used but not imported"))
        XCTAssertFalse(errors(["series": [["type": "funnel"]]]).contains("is used but not imported"))
    }

    func test_shouldNotReportTitleComponentMissing() {
        XCTAssertEqual(errors(["title": [String: Any](), "series": [Any]()]), "")
    }

    func test_shouldNotReportPieSeriesMissing() {
        XCTAssertEqual(errors(["series": [["type": "pie"]]]), "")
    }

    func test_shouldNotReportVisualMapMissingWhenUsingTheme() {
        XCTAssertEqual(errors([:], theme: ["visualMap": ["borderColor": "#71708A"]]), "")
    }

    /// The one kind of series that is missing here: a type that does not exist.
    func test_unknownSeriesIsReportedOnceAndLeftOut() {
        let option: [String: Any] = ["series": [["type": "componentMissingTest"], ["type": "pie", "data": [1]]]]
        let first = errors(option)
        #if DEBUG
        XCTAssertTrue(first.contains("[ECharts] Unknown series componentMissingTest"), first)
        #endif
        XCTAssertEqual(errors(option), "", "Error message will be cached.")
    }
}
