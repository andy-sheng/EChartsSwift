import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// Where the options of a tooltip come from, and what a pointer move without a tooltip costs.
final class TooltipOptionSourcesTests: XCTestCase {
    private func center(_ view: EChartsView, _ seriesIndex: Double, _ dataIndex: Int) -> [Double]? {
        let data = view.ec.getModel()?.getSeriesByIndex(seriesIndex)?.getData()
        guard let element = data?.getItemGraphicEl(dataIndex), let rect = element.getBoundingRect()?.clone() else { return nil }
        if let transform = element.getComputedTransform() { rect.applyTransform(transform) }
        return [rect.x + rect.width / 2, rect.y + rect.height / 2]
    }

    private func hover(_ view: EChartsView, _ point: [Double]) -> String? {
        _ = view.zr.storage.getDisplayList(true)
        view._injectPointerForTest(type: "mousemove", zrX: point[0], zrY: point[1])
        guard view.tooltipView?.isShown() == true else { return nil }
        return view.tooltipView?.contentEl?.textStyle.text
    }

    func testTooltipOptionOfEveryCoordinateSystem() {
        let square: [[Double]] = [[0, 0], [30, 0], [30, 10], [0, 10], [0, 0]]
        ECharts.registerMap("tooltip-option-sources", [
            "type": "FeatureCollection",
            "features": [[
                "type": "Feature", "properties": ["name": "Land"] as [String: Any],
                "geometry": ["type": "Polygon", "coordinates": [square]] as [String: Any]
            ] as [String: Any]] as [Any]
        ] as [String: Any])
        let value: [String: Any] = ["type": "value", "min": 0, "max": 10]
        func scatter(_ coordinateSystem: String, _ data: [Any]) -> [Any] {
            return [["type": "scatter", "coordinateSystem": coordinateSystem, "symbolSize": 30, "data": [data]] as [String: Any]]
        }
        for tooltip in [["formatter": "of the coordinate system"], ["trigger": "axis"]] as [[String: Any]] {
            let cases: [String: [String: Any]] = [
                "grid": ["grid": ["tooltip": tooltip], "xAxis": value, "yAxis": value, "series": scatter("cartesian2d", [5, 5])],
                "polar": [
                    "polar": ["tooltip": tooltip], "angleAxis": value, "radiusAxis": value, "series": scatter("polar", [5, 3])
                ],
                "geo": [
                    "geo": ["map": "tooltip-option-sources", "silent": true, "tooltip": tooltip] as [String: Any],
                    "series": scatter("geo", [15, 5])
                ],
                "singleAxis": [
                    "singleAxis": value.merging(["tooltip": tooltip]) { $1 }, "series": scatter("singleAxis", [5])
                ],
                "calendar": [
                    "calendar": ["range": "2017-01", "tooltip": tooltip] as [String: Any],
                    "series": scatter("calendar", ["2017-01-10", 5])
                ]
            ]
            for (name, option) in cases {
                let view = EChartsView(width: 600, height: 400)
                view.setOption(option.merging(["animation": false, "tooltip": ["trigger": "item"]]) { $1 })
                guard let point = center(view, 0, 0) else { XCTFail(name); continue }
                let text = hover(view, point)
                if tooltip["formatter"] != nil {
                    XCTAssertEqual(text, "of the coordinate system", name)
                }
                else if name == "geo" || name == "calendar" {
                    XCTAssertNil(text, "\(name) has no axis that could show it")
                }
                view.dispose()
            }
        }
    }

    func testSeriesWithItemTriggerIsNotInTheAxisTooltip() {
        let view = EChartsView(width: 600, height: 400)
        view.setOption([
            "animation": false, "tooltip": ["trigger": "axis"],
            "xAxis": ["type": "category", "data": ["Mon", "Tue"]] as [String: Any], "yAxis": ["max": 20],
            "series": [
                ["type": "line", "name": "LINE", "data": [5, 6]] as [String: Any],
                ["type": "bar", "name": "BAR", "data": [5, 6], "tooltip": ["trigger": "item"]] as [String: Any]
            ]
        ])
        let bar = center(view, 1, 1)!
        let text = hover(view, [bar[0], 80])
        XCTAssertEqual(text?.contains("LINE"), true)
        XCTAssertEqual(text?.contains("BAR"), false)
        view.dispose()
    }

    private final class CountingPainter: PainterBase {
        var count = 0
        func refresh(_ displayList: [Displayable]) { count += 1 }
        func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) {}
        func clear() {}
        func getWidth() -> Double { return 600 }
        func getHeight() -> Double { return 400 }
        func dispose() {}
    }

    func testPointerMoveWithoutTooltipDoesNotRepaint() {
        let painter = CountingPainter()
        let view = EChartsView(width: 600, height: 400, painter: painter)
        view.setOption([
            "animation": false, "tooltip": ["trigger": "item"],
            "xAxis": ["type": "value"], "yAxis": ["type": "value", "max": 200] as [String: Any],
            "series": [["type": "scatter", "data": (0..<100).map { [Double($0), 150.0] }] as [String: Any]]
        ])
        view.zr.flush()
        view._injectPointerForTest(type: "mousemove", zrX: 300, zrY: 300)
        view.zr.flush()
        let count = painter.count
        for i in 0..<20 {
            view._injectPointerForTest(type: "mousemove", zrX: 300 + Double(i), zrY: 300)
            view.zr.flush()
        }
        XCTAssertEqual(painter.count, count)
        view.dispose()
    }
}
