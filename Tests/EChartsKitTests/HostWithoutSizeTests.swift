import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// A native view often has no size when the chart is created, and gets one later from Auto Layout.
final class HostWithoutSizeTests: XCTestCase {
    private var options: [String: [String: Any]] {
        let axes: [String: Any] = ["xAxis": ["type": "category", "data": ["a", "b", "c"]] as [String: Any], "yAxis": ["type": "value"]]
        let tree: [String: Any] = ["name": "r", "children": [["name": "A", "value": 1], ["name": "B", "value": 2]] as [[String: Any]]]
        let nodes: [Any] = [["name": "a"], ["name": "b"]]
        let links: [Any] = [["source": "a", "target": "b", "value": 1] as [String: Any]]
        let visualMap: [String: Any] = ["min": 0, "max": 3]
        func chart(_ series: [String: Any], _ rest: [String: Any] = [:]) -> [String: Any] {
            return rest.merging(["series": [series]]) { $1 }
        }
        func dataZoom(_ orient: String) -> [String: Any] { ["type": "slider", "orient": orient] }
        return [
            "bar": chart(["type": "bar", "data": [1, 2, 3]], axes),
            "line": chart(["type": "line", "smooth": true, "areaStyle": [String: Any](), "data": [1, 2, 3]], axes),
            "all components": chart(["type": "bar", "name": "s", "data": [1, 2, 3]], axes.merging([
                "legend": [String: Any](), "title": ["text": "T"], "tooltip": ["trigger": "axis"],
                "toolbox": ["feature": ["restore": [String: Any]()]], "visualMap": visualMap,
                "dataZoom": [dataZoom("horizontal"), dataZoom("vertical"), ["type": "inside"]] as [Any]
            ]) { $1 }),
            "candlestick": chart(
                ["type": "candlestick", "data": [[1, 2, 0.5, 3], [1, 2, 0.5, 3], [1, 2, 0.5, 3]]],
                axes.merging(["dataZoom": [["type": "slider"]]]) { $1 }),
            "boxplot": chart(["type": "boxplot", "data": [[1, 2, 3, 4, 5], [1, 2, 3, 4, 5], [1, 2, 3, 4, 5]]], axes),
            "pictorialBar": chart([
                "type": "pictorialBar", "symbol": "rect", "symbolRepeat": true, "symbolSize": ["100%", 10] as [Any], "data": [1, 2, 3]
            ], axes),
            "pie": chart(["type": "pie", "data": [1, 2]]),
            "funnel": chart(["type": "funnel", "data": [1, 2]]),
            "gauge": chart(["type": "gauge", "data": [["value": 50]]]),
            "radar": chart(
                ["type": "radar", "data": [["value": [1, 2, 3]]]],
                ["radar": ["indicator": ["a", "b", "c"].map { ["name": $0, "max": 3] as [String: Any] }]]),
            "treemap": chart(["type": "treemap", "data": [tree]]),
            "tree": chart(["type": "tree", "data": [tree]]),
            "sunburst": chart(["type": "sunburst", "data": [tree]]),
            "sankey": chart(["type": "sankey", "data": nodes, "links": links]),
            "graph": chart(["type": "graph", "layout": "force", "data": nodes, "links": links]),
            "chord": chart(["type": "chord", "data": nodes, "links": links]),
            "heatmap": chart(
                ["type": "heatmap", "data": [[0, 0, 1], [1, 1, 2]]],
                ["xAxis": ["data": ["a", "b"]], "yAxis": ["type": "category", "data": ["a", "b"]] as [String: Any], "visualMap": visualMap]),
            "calendar": chart(
                ["type": "heatmap", "coordinateSystem": "calendar", "data": [["2017-01-02", 1] as [Any]]],
                ["calendar": ["range": "2017"], "visualMap": visualMap]),
            "polar": chart(["type": "bar", "coordinateSystem": "polar", "data": [1, 2]], [
                "polar": [String: Any](), "angleAxis": ["type": "category", "data": ["a", "b"]] as [String: Any],
                "radiusAxis": [String: Any]()
            ]),
            "parallel": chart(
                ["type": "parallel", "data": [[1, 2]]],
                ["parallelAxis": [["dim": 0, "name": "a"], ["dim": 1, "name": "b"]] as [[String: Any]]]),
            "themeRiver": chart(
                ["type": "themeRiver", "data": [["2015/11/08", 10, "DQ"], ["2015/11/09", 15, "DQ"]] as [[Any]]],
                ["singleAxis": ["type": "time"]])
        ]
    }

    func testEveryChartTypeSurvivesAndIsDrawnLater() {
        for (width, height) in [(0.0, 0.0), (0.0, 300.0), (400.0, 0.0), (0.5, 0.5)] {
            for (name, option) in options {
                let view = EChartsView(width: width, height: height)
                view.setOption(option)
                _ = view.zr.storage.getDisplayList(true)
                view.setOption(option)

                var size = ZRenderResizeOpt()
                size.width = 400
                size.height = 300
                view.resize(size)
                XCTAssertFalse(view.zr.storage.getDisplayList(true).isEmpty, "\(name) \(width)x\(height)")
                view.dispose()
            }
        }
    }
}
