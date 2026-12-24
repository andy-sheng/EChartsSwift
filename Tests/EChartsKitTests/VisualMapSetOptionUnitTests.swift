// Ported from echarts/test/ut/spec/component/visualMap/setOption.test.ts — keep in sync with upstream

import XCTest
@testable import EChartsKit

final class VisualMapSetOptionUnitTests: XCTestCase {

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

    private func setOption(visualMap: Any) {
        chart.setOption([
            "xAxis": Option(),
            "yAxis": Option(),
            "series": [["type": "scatter", "data": [[12, 223]]] as Option],
            "visualMap": visualMap
        ])
    }

    /// The only visualMap of `chart.getOption()`.
    private func visualMapOptionGotten(file: StaticString = #filePath, line: UInt = #line) throws -> Option {
        let all = try XCTUnwrap(chart.getOption()?["visualMap"] as? [Any], file: file, line: line)
        XCTAssertEqual(all.count, 1, file: file, line: line)
        return try XCTUnwrap(all.first as? Option, file: file, line: line)
    }

    private func bag(_ option: Option, _ path: String...) -> Option {
        return path.reduce(option) { ($0[$1] as? Option) ?? [:] }
    }

    private func assertColors(
        _ option: Option, _ expected: [String], file: StaticString = #filePath, line: UInt = #line
    ) {
        XCTAssertEqual(bag(option, "target", "inRange")["color"] as? [String], expected, file: file, line: line)
        XCTAssertEqual(bag(option, "controller", "inRange")["color"] as? [String], expected, file: file, line: line)
    }

    func test_defaultTargetController() throws {
        setOption(visualMap: ["inRange": ["color": ["red", "blue", "yellow"]]])

        let option = try visualMapOptionGotten()
        XCTAssertEqual(bag(option, "inRange")["color"] as? [String], ["red", "blue", "yellow"])
        assertColors(option, ["red", "blue", "yellow"])
    }

    func test_ec2ColorCompatiable() throws {
        setOption(visualMap: ["color": ["yellow", "blue", "red"]])

        let option = try visualMapOptionGotten()
        XCTAssertEqual(option["color"] as? [String], ["yellow", "blue", "red"])
        assertColors(option, ["red", "blue", "yellow"])
    }

    func test_remainVisualProp() throws {
        func expectTheSame(line: UInt = #line) throws {
            let option = try visualMapOptionGotten(line: line)
            XCTAssertEqual(bag(option, "inRange")["color"] as? [String], ["red", "blue", "yellow"], line: line)
            assertColors(option, ["red", "blue", "yellow"], line: line)
        }

        setOption(visualMap: ["inRange": ["color": ["red", "blue", "yellow"]]])

        chart.setOption(["visualMap": Option()])
        try expectTheSame()

        chart.setOption(["series": [["data": [[44, 55]]] as Option]]) // visualMap depends series
        try expectTheSame()
    }

    func test_eraseAllVisualProps_notRelative() throws {
        setOption(visualMap: ["inRange": ["color": ["red", "blue", "yellow"], "symbolSize": [0.3, 0.5]] as Option])

        chart.setOption(["visualMap": ["inRange": ["symbolSize": [0.4, 0.6]]]])

        let option = try visualMapOptionGotten()
        XCTAssertNil(bag(option, "inRange")["color"])
        XCTAssertNil(bag(option, "target", "inRange")["color"])
        XCTAssertNil(bag(option, "controller", "inRange")["color"])
        XCTAssertEqual(bag(option, "inRange")["symbolSize"] as? [Double], [0.4, 0.6])
        XCTAssertEqual(bag(option, "target", "inRange")["symbolSize"] as? [Double], [0.4, 0.6])
        // Do not compare controller.inRange.symbolSize, which will be amplified to controller size.
    }

    func test_eraseAllVisualProps_reletive() throws {
        setOption(visualMap: ["inRange": ["color": ["red", "blue", "yellow"], "colorAlpha": [0.3, 0.5]] as Option])

        chart.setOption(["visualMap": ["inRange": ["colorAlpha": [0.4, 0.6]]]])

        var option = try visualMapOptionGotten()
        XCTAssertNil(bag(option, "inRange")["color"])
        XCTAssertNil(bag(option, "target", "inRange")["color"])
        XCTAssertNil(bag(option, "controller", "inRange")["color"])
        XCTAssertEqual(bag(option, "inRange")["colorAlpha"] as? [Double], [0.4, 0.6])
        XCTAssertEqual(bag(option, "target", "inRange")["colorAlpha"] as? [Double], [0.4, 0.6])
        XCTAssertEqual(bag(option, "controller", "inRange")["colorAlpha"] as? [Double], [0.4, 0.6])

        chart.setOption(["visualMap": ["color": ["red", "blue", "green"]]])

        option = try visualMapOptionGotten()
        XCTAssertNil(bag(option, "target", "inRange")["colorAlpha"])
        XCTAssertNil(bag(option, "controller", "inRange")["colorAlpha"])
        assertColors(option, ["green", "blue", "red"])

        chart.setOption(["visualMap": ["controller": ["outOfRange": ["symbol": ["diamond"]]]]])

        option = try visualMapOptionGotten()
        let inRange = bag(option, "target", "inRange")
        XCTAssertEqual(Array(inRange.keys), ["color"])
        XCTAssertEqual(inRange["color"] as? [String], globalDefault.option["gradientColor"] as? [String])
        XCTAssertEqual(bag(option, "controller", "outOfRange")["symbol"] as? [String], ["diamond"])
    }

    func test_setOpacityWhenUseColor() throws {
        setOption(visualMap: ["inRange": ["color": ["red", "blue", "yellow"]]])

        XCTAssertNotNil(bag(try visualMapOptionGotten(), "target", "outOfRange")["opacity"])
    }

    func test_normalizeVisualRange() throws {
        setOption(visualMap: [
            ["type": "continuous", "inRange": ["color": "red"]] as Option,
            ["type": "continuous", "inRange": ["opacity": 0.4]] as Option,
            ["type": "piecewise", "inRange": ["color": "red"]] as Option,
            ["type": "piecewise", "inRange": ["opacity": 0.4]] as Option,
            ["type": "piecewise", "inRange": ["symbol": "diamond"]] as Option,
            ["type": "piecewise", "inRange": ["color": "red"], "categories": ["a", "b"]] as Option,
            ["type": "piecewise", "inRange": ["color": ["a": "red"]], "categories": ["a", "b"]] as Option,
            ["type": "piecewise", "inRange": ["opacity": 0.4], "categories": ["a", "b"]] as Option
        ])

        func mapping(_ idx: Double, _ visualType: String) throws -> VisualMappingInnerOption {
            let model = try XCTUnwrap(getECModel(chart).getComponent("visualMap", idx) as? VisualMapModel)
            let inRange = try XCTUnwrap(model.targetVisuals["inRange"] as? [String: VisualMapping])
            return try XCTUnwrap(inRange[visualType]).option
        }
        func values(_ option: VisualMappingInnerOption) -> [AnyHashable?] {
            return ((option.visual as? [Any?]) ?? []).map { $0 as? AnyHashable }
        }

        XCTAssertEqual(values(try mapping(0, "color")), ["red"])
        XCTAssertEqual(values(try mapping(1, "opacity")), [0.4, 0.4])
        XCTAssertEqual(values(try mapping(2, "color")), ["red"])
        XCTAssertEqual(values(try mapping(3, "opacity")), [0.4, 0.4])
        XCTAssertEqual(values(try mapping(4, "symbol")), ["diamond"])

        // upstream keeps the default visual of a category mapping at the index -1 of the array.
        let colorDefault = try mapping(5, "color")
        XCTAssertEqual(values(colorDefault), [])
        XCTAssertEqual(colorDefault.categoryDefaultVisual as? String, "red")
        let colorOfA = try mapping(6, "color")
        XCTAssertEqual(values(colorOfA), ["red"])
        XCTAssertNil(colorOfA.categoryDefaultVisual)
        let opacityDefault = try mapping(7, "opacity")
        XCTAssertEqual(values(opacityDefault), [])
        XCTAssertEqual(opacityDefault.categoryDefaultVisual as? Double, 0.4)
    }
}
