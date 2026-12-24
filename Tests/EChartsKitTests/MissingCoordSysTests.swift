// Upstream throws for a series, axis or type that the option refers to but that does not exist, and the page can
// catch that. The port leaves the broken part out and draws the rest.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class MissingCoordSysTests: XCTestCase {

    private typealias Option = [String: Any]

    private let pie: Option = ["type": "pie", "data": [1.0, 2.0]]

    private func sectorCount(_ ec: ECharts) -> Int {
        return ec.getStorage().getDisplayList(true).filter { $0 is Sector }.count
    }

    /// Every update path has to cope with the series that is left out.
    private func assertOnlyPieIsDrawn(
        _ name: String, _ series: Option, _ others: Option = [:], file: StaticString = #filePath, line: UInt = #line
    ) {
        let ec = ECharts(width: 600, height: 400)
        var option = others
        option["animation"] = false
        option["series"] = [series, pie]

        func check(_ step: String) {
            XCTAssertEqual(
                ec.getModel()!.getCurrentSeriesIndices(), [1], "\(name), \(step)", file: file, line: line)
            XCTAssertEqual(sectorCount(ec), 2, "\(name), \(step)", file: file, line: line)
        }
        ec.setOption(option)
        check("first")
        ec.setOption(option)
        check("merge")
        ec.resize(width: 500, height: 300)
        check("resize")
        ec.updateView()
        ec.updateVisual()
        check("light updates")
    }

    func testCartesianSeriesWithoutAxes() {
        let xAxis: Option = ["type": "category", "data": ["a", "b"]]
        for type in ["bar", "line", "pictorialBar"] {
            assertOnlyPieIsDrawn("\(type) without axes", ["type": type, "data": [1.0, 2.0]])
            assertOnlyPieIsDrawn("\(type) without yAxis", ["type": type, "data": [1.0, 2.0]], ["xAxis": xAxis])
        }
        for type in ["scatter", "effectScatter", "custom"] {
            assertOnlyPieIsDrawn("\(type) without axes", ["type": type, "data": [[1.0, 2.0]]])
        }
        assertOnlyPieIsDrawn("boxplot without axes", ["type": "boxplot", "data": [[1.0, 2.0, 3.0, 4.0, 5.0]]])
        assertOnlyPieIsDrawn("bar with a wrong index", ["type": "bar", "xAxisIndex": 5.0, "data": [1.0]],
                             ["xAxis": xAxis, "yAxis": Option()])
    }

    /// A chart that works is broken by a merge: nothing may use the coordinate system of the update before.
    func testMergeThatBreaksAWorkingChart() {
        // `setOption` has no `replaceMerge`, but a timeline has: see timelineAction.swift.
        var info = ActionInfo(type: "mcsMerge")
        info.update = "prepareAndUpdate"
        registerAction(info) { payload, ecModel, _ in
            ecModel.setOption(
                payload.other["newOption"] as! Option,
                GlobalModelSetOptionOpts(replaceMerge: payload.other["replaceMerge"]), [])
            return nil
        }
        func assertBreaks(
            _ name: String, _ option: Option, _ merged: Option, replaceMerge: [String] = [],
            file: StaticString = #filePath, line: UInt = #line
        ) {
            let ec = ECharts(width: 600, height: 400)
            var option = option
            option["animation"] = false
            option["series"] = [option["series"]!, pie]
            ec.setOption(option)
            XCTAssertEqual(ec.getModel()!.getCurrentSeriesIndices(), [0, 1], name, file: file, line: line)
            var payload = Payload(type: "mcsMerge")
            payload.other = ["newOption": merged, "replaceMerge": replaceMerge]
            ec.dispatchAction(payload)
            XCTAssertEqual(ec.getModel()!.getCurrentSeriesIndices(), [1], name, file: file, line: line)
            XCTAssertEqual(sectorCount(ec), 2, name, file: file, line: line)
            // And it works again.
            ec.setOption(option, notMerge: true)
            XCTAssertEqual(ec.getModel()!.getCurrentSeriesIndices(), [0, 1], name, file: file, line: line)
        }
        let bar: Option = ["type": "bar", "data": [1.0, 2.0]]
        let cartesian: Option = ["xAxis": ["data": ["a", "b"]] as Option, "yAxis": Option(), "series": bar]
        assertBreaks("gridIndex", cartesian.merging(["grid": [Option(), Option()]]) { $1 }, ["yAxis": ["gridIndex": 1]])
        assertBreaks("no xAxis", cartesian, ["xAxis": [Option]()], replaceMerge: ["xAxis"])
        assertBreaks("no yAxis", cartesian, ["yAxis": [Option]()], replaceMerge: ["yAxis"])
        assertBreaks("wrong axis index", cartesian, ["series": [["xAxisIndex": 3]]])
        assertBreaks(
            "no polar",
            [
                "polar": Option(), "angleAxis": ["data": ["a", "b"]] as Option, "radiusAxis": Option(),
                "series": bar.merging(["coordinateSystem": "polar"]) { $1 },
            ],
            ["polar": [Option]()], replaceMerge: ["polar"])
        assertBreaks(
            "no angleAxis",
            [
                "polar": Option(), "angleAxis": ["data": ["a", "b"]] as Option, "radiusAxis": Option(),
                "series": bar.merging(["coordinateSystem": "polar"]) { $1 },
            ],
            ["angleAxis": [Option]()], replaceMerge: ["angleAxis"])
        assertBreaks(
            "no singleAxis",
            [
                "singleAxis": Option(),
                "series": ["type": "scatter", "coordinateSystem": "singleAxis", "data": [[1.0, 2.0]]] as Option,
            ],
            ["singleAxis": [Option]()], replaceMerge: ["singleAxis"])
        assertBreaks(
            "no matrix",
            [
                "matrix": ["x": ["data": ["a"]], "y": ["data": ["b"]]] as Option,
                "series": ["type": "heatmap", "coordinateSystem": "matrix", "data": [["a", "b", 1.0]]] as Option,
                "visualMap": ["show": false, "seriesIndex": 0] as Option,
            ],
            ["matrix": [Option]()], replaceMerge: ["matrix"])
    }

    func testPolarSeriesWithoutPolarOrAxes() {
        let line: Option = ["type": "line", "coordinateSystem": "polar", "data": [1.0, 2.0]]
        assertOnlyPieIsDrawn("no polar", line)
        assertOnlyPieIsDrawn("no axes", line, ["polar": Option()])
        assertOnlyPieIsDrawn("no radiusAxis", line, ["polar": Option(), "angleAxis": Option()])
        assertOnlyPieIsDrawn("no angleAxis", line, ["polar": Option(), "radiusAxis": Option()])
    }

    func testOtherSeriesWithoutTheirCoordinateSystem() {
        for type in ["singleAxis", "calendar", "matrix", "geo"] {
            assertOnlyPieIsDrawn(type, ["type": "scatter", "coordinateSystem": type, "data": [[1.0, 2.0]]])
        }
        assertOnlyPieIsDrawn("radar", ["type": "radar", "data": [["value": [1.0, 2.0]]]])
        assertOnlyPieIsDrawn("themeRiver", ["type": "themeRiver", "data": [["2015/11/08", 10.0, "a"]]])
    }

    /// The other series on the same axes keep their coordinate system.
    func testOnlyTheBrokenSeriesIsLeftOut() {
        let ec = ECharts(width: 600, height: 400)
        ec.setOption([
            "animation": false, "xAxis": Option(), "yAxis": Option(),
            "series": [
                ["type": "scatter", "yAxisIndex": 2.0, "data": [[1.0, 2.0]]],
                ["type": "scatter", "data": [[1.0, 2.0]]]
            ]
        ])
        XCTAssertEqual(ec.getModel()!.getCurrentSeriesIndices(), [1])
        XCTAssertNotNil(ec.getModel()!.getSeriesByIndex(1)?.coordinateSystem as? Cartesian2D)
    }

    func testAxisWithoutItsCounterpart() {
        for mainType in ["xAxis", "yAxis", "radiusAxis", "angleAxis", "parallelAxis"] {
            let ec = ECharts(width: 600, height: 400)
            ec.setOption([mainType: Option(), "tooltip": ["trigger": "axis"], "series": [pie]])
            XCTAssertEqual(sectorCount(ec), 2, mainType)
        }
    }

    /// The components behind an unknown one keep their position in the list, `componentIndex` points to it.
    func testUnknownSeriesType() {
        let ec = ECharts(width: 600, height: 400)
        for _ in 0..<2 {
            ec.setOption(["animation": false, "series": [["type": "nope", "data": [1.0]], pie, ["data": [1.0]], pie]])
            let ecModel = ec.getModel()!
            XCTAssertEqual(ecModel.getSeries().map { $0.componentIndex }, [1, 3])
            XCTAssertEqual(ecModel.getSeriesByIndex(3)?.subType, "pie")
            XCTAssertNil(ecModel.getSeriesByIndex(0))
            XCTAssertEqual(sectorCount(ec), 4)
        }
    }
}
