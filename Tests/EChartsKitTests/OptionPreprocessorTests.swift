// The option preprocessors must see every place an option can come from: the root option, `baseOption`,
// each entry of the timeline `options` and each `media` option (model/OptionManager.ts parseRawOption).

import XCTest
@testable import EChartsKit
import ZRenderKit

final class OptionPreprocessorTests: XCTestCase {

    private let xAxis: [String: Any] = ["type": "category", "data": ["a", "b"]]
    private let bar: [String: Any] = ["type": "bar", "data": [1, 2]]

    private func barCount(_ ec: ECharts) -> Int {
        var n = 0
        _ = ec.getRoot().traverse { el in
            if let r = el as? Rect, r.name == "item" { n += 1 }
            return false
        }
        return n
    }

    /// Without the grid preprocessor the axes find no grid and the update trapped.
    func testBaseOptionGetsImplicitGrid() {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(["baseOption": [
            "xAxis": xAxis, "yAxis": [String: Any](), "series": [bar],
        ] as [String: Any]])
        XCTAssertNotNil(ec.getModel()?.getComponent("grid"))
        XCTAssertNotNil(ec.getModel()?.getComponent("axisPointer"))
        XCTAssertEqual(barCount(ec), 2)
        ec.dispose()
    }

    func testBaseOptionIsNormalizedLikeRootOption() {
        let base: [String: Any] = [
            "xAxis": xAxis, "yAxis": [String: Any](),
            "graphic": ["type": "circle", "shape": ["cx": 10, "cy": 10, "r": 5]] as [String: Any],
            "series": [["type": "bar", "data": [1, 2],
                        "markPoint": ["data": [["type": "max"]]] as [String: Any]] as [String: Any]],
        ]
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(["baseOption": base])
        XCTAssertNotNil(ec.getModel()?.getComponent("markPoint"))
        let elements = (ec.getModel()?.getComponent("graphic")?.option as? [String: Any])?["elements"] as? [Any]
        XCTAssertEqual(elements?.count, 1)
        ec.dispose()
    }

    /// `grid: null` from JSON is "not declared", as in upstream's `!option.grid`.
    func testNullGridCountsAsAbsent() {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(["grid": NSNull(), "xAxis": xAxis, "yAxis": [String: Any](), "series": [bar]])
        XCTAssertNotNil(ec.getModel()?.getComponent("grid"))
        XCTAssertEqual(barCount(ec), 2)
        ec.dispose()
    }

    func testTimelineAndMediaOptionsArePreprocessed() {
        let ec = ECharts(width: 400, height: 300)
        // 'k' is the ec2 name that candlestickPreprocessor translates.
        ec.setOption([
            "baseOption": [
                "timeline": ["axisType": "category", "data": ["t0", "t1"]] as [String: Any],
                "xAxis": xAxis, "yAxis": [String: Any](),
            ] as [String: Any],
            "options": [["series": [["type": "k", "data": [[1, 2, 0, 3], [2, 1, 0, 3]]] as [String: Any]]]],
            "media": [[
                "query": ["minWidth": 100],
                "option": ["graphic": ["type": "circle", "shape": ["r": 5]] as [String: Any]],
            ] as [String: Any]],
        ])
        XCTAssertEqual(ec.getModel()?.getSeriesByIndex(0)?.subType, "candlestick")
        let elements = (ec.getModel()?.getComponent("graphic")?.option as? [String: Any])?["elements"] as? [Any]
        XCTAssertEqual(elements?.count, 1)
        ec.dispose()
    }

    /// The default brush buttons are only added by the first setOption (`isNew`).
    func testPreprocessorsKnowWhetherTheOptionIsNew() {
        var seen: [Bool] = []
        ECharts.registerPreprocessor { option, isNew in
            if option["__optionPreprocessorTests"] != nil { seen.append(isNew) }
        }
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(["__optionPreprocessorTests": 1, "series": [Any]()])
        ec.setOption(["__optionPreprocessorTests": 1])
        XCTAssertEqual(seen, [true, false])
        ec.dispose()
    }

    func testAxisPointerLinkIsNormalizedToArray() {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "axisPointer": ["link": ["xAxisIndex": "all"] as [String: Any]] as [String: Any],
            "xAxis": xAxis, "yAxis": [String: Any](), "series": [bar],
        ])
        let link = ec.getModel()?.getComponent("axisPointer")?.get("link")
        XCTAssertEqual((link as? [Any])?.count, 1)
        ec.dispose()
    }

    /// A preprocessor of the app may write any number type, like the option itself.
    func testIntWrittenByAPreprocessor() {
        ECharts.registerPreprocessor { option, _ in
            guard option["__intPreprocessorTest"] != nil, var series = option["series"] as? [[String: Any]] else { return }
            series[0]["barWidth"] = 20
            option["series"] = series
        }
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "__intPreprocessorTest": true, "animation": false, "xAxis": xAxis, "yAxis": [String: Any](), "series": [bar]
        ])
        let rect = ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(0) as? Rect
        XCTAssertEqual((rect?.shape as? RectShape)?.width, 20)
        ec.dispose()
    }

    /// `null` is falsy, `[]` is truthy, as in JavaScript.
    func testGridShowFollowsJavaScript() {
        for (show, expected) in [
            (NSNull(), 0), (false, 0), (0, 0), ("", 0), (true, 1), (1, 1), ([Any](), 1)
        ] as [(Any, Int)] {
            let ec = ECharts(width: 400, height: 300)
            ec.setOption([
                "animation": false, "grid": ["show": show, "backgroundColor": "#ff0000"] as [String: Any],
                "xAxis": xAxis, "yAxis": [String: Any](), "series": [bar]
            ])
            let count = ec.getStorage().getDisplayList(true).filter { el in
                guard case .string("#ff0000")? = (el as? Path)?.pathStyle.fill else { return false }
                return true
            }.count
            XCTAssertEqual(count, expected, "\(show)")
            ec.dispose()
        }
    }
}
