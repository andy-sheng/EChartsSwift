// The theme settings of the axes (`categoryAxis`, `valueAxis`, ...). Upstream: axisModelCreator.ts,
// `merge(option, themeModel.get(axisType + 'Axis'))`.

import XCTest
@testable import EChartsKit

final class AxisThemeTests: XCTestCase {

    private typealias Option = [String: Any]

    private let theme: Option = [
        "categoryAxis": ["axisLabel": ["color": "#c00001"], "splitLine": ["show": true]],
        "valueAxis": ["axisLabel": ["color": "#c00002"], "splitLine": ["show": false]],
        "timeAxis": ["axisLabel": ["color": "#c00003"]],
        "logAxis": ["axisLabel": ["color": "#c00004"]],
    ]

    /// Every kind of axis, with the option key of its component and an option around it.
    private func option(_ mainType: String, _ axis: Option) -> Option {
        var option: Option = ["animation": false]
        switch mainType {
        case "xAxis": option["yAxis"] = Option()
        case "yAxis": option["xAxis"] = Option()
        case "angleAxis":
            option["polar"] = Option()
            option["radiusAxis"] = Option()
        case "radiusAxis":
            option["polar"] = Option()
            option["angleAxis"] = Option()
        case "parallelAxis": option["parallel"] = Option()
        default: break
        }
        option[mainType] = mainType == "parallelAxis" ? [axis.merging(["dim": 0]) { $1 }] : axis
        return option
    }

    func testThemeOfEveryAxis() throws {
        for mainType in ["xAxis", "yAxis", "angleAxis", "radiusAxis", "singleAxis", "parallelAxis"] {
            for (type, color) in [
                ("category", "#c00001"), ("value", "#c00002"), ("time", "#c00003"), ("log", "#c00004"),
            ] {
                let ec = ECharts(width: 400, height: 300, theme: theme)
                func label() throws -> (color: String?, fontSize: Double?, splitLine: Bool?) {
                    let axis = try XCTUnwrap(ec.getModel()?.getComponent(mainType))
                    return (
                        axis.get(["axisLabel", "color"]) as? String, axis.get(["axisLabel", "fontSize"]) as? Double,
                        axis.get(["splitLine", "show"]) as? Bool
                    )
                }
                let data: [Any] = type == "category" ? ["a", "b"] : []
                ec.setOption(option(mainType, ["type": type, "data": data]))
                XCTAssertEqual(try label().color, color, "\(mainType) \(type)")
                XCTAssertNotNil(try label().fontSize, "\(mainType) \(type), a default that the theme does not have")
                if type == "category" { XCTAssertEqual(try label().splitLine, true, mainType) }
                if type == "value" { XCTAssertEqual(try label().splitLine, false, mainType) }

                ec.setOption(option(mainType, ["type": type, "data": data, "axisLabel": ["color": "#0000ff"]]), notMerge: true)
                XCTAssertEqual(try label().color, "#0000ff", "the option wins, \(mainType) \(type)")
            }
        }
    }

    func testSetThemeRestylesTheAxes() throws {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(["xAxis": ["data": ["a", "b"]], "yAxis": Option(), "series": [["type": "bar", "data": [1, 2]]]])
        func color(_ mainType: String) throws -> String? {
            return try XCTUnwrap(ec.getModel()?.getComponent(mainType)).get(["axisLabel", "color"]) as? String
        }
        let light = try [color("xAxis"), color("yAxis")]
        ec.setTheme("dark")
        let dark = darkTheme.theme
        XCTAssertEqual(
            try color("xAxis"), ((dark["categoryAxis"] as? Option)?["axisLabel"] as? Option)?["color"] as? String)
        XCTAssertEqual(
            try color("yAxis"), ((dark["valueAxis"] as? Option)?["axisLabel"] as? Option)?["color"] as? String)
        XCTAssertNotEqual(try [color("xAxis"), color("yAxis")], light)
        ec.setTheme("default")
        XCTAssertEqual(try [color("xAxis"), color("yAxis")], light)
    }

    /// Upstream has a class for each type of an axis, so the axis starts again with the defaults of its new type.
    func testAxisWhoseTypeChangesIsANewModel() throws {
        for mainType in ["xAxis", "singleAxis"] {
            let ec = ECharts(width: 400, height: 300)
            var other: Option = mainType == "xAxis" ? ["yAxis": Option()] : [:]
            other[mainType] = ["data": ["a", "b"], "name": "n"]
            ec.setOption(other)
            let old = try XCTUnwrap(ec.getModel()?.getComponent(mainType))

            ec.setOption([mainType: ["name": "m"]])
            XCTAssertTrue(ec.getModel()?.getComponent(mainType) === old, "\(mainType), the type stays")
            ec.setOption([mainType: ["type": "category"]])
            XCTAssertTrue(ec.getModel()?.getComponent(mainType) === old, "\(mainType), the same type")

            ec.setOption([mainType: ["type": "value"]])
            let new = try XCTUnwrap(ec.getModel()?.getComponent(mainType))
            XCTAssertFalse(new === old, mainType)
            XCTAssertNil(new.get("data"), mainType)
            XCTAssertEqual(new.get(["splitLine", "show"]) as? Bool, true, mainType)
        }
    }

    /// `merge(option.color, newColor, true)` goes by index: the rest of the palette stays.
    func testPaletteIsMergedByIndex() throws {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(["color": ["#1", "#2", "#3"]])
        ec.setOption(["color": ["#4"]])
        XCTAssertEqual(ec.getModel()?.get("color") as? [String], ["#4", "#2", "#3"])
        ec.setOption(["color": ["#5", "#6", "#7", "#8"]])
        XCTAssertEqual(ec.getModel()?.get("color") as? [String], ["#5", "#6", "#7", "#8"])
    }
}
