// The elements of a chart while states and updates come in the middle of its animations. The expected
// values are those of echarts.js 6.1.0 for the same option and the same calls.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class ChartElementStateTests: XCTestCase {

    private var time = 1000.0

    /// Runs every animation of the chart for `delta` ms, those of labels, leader lines and clips too.
    private func step(_ ec: ECharts, _ delta: Double) {
        time += delta
        _ = ec.getRoot().traverse { (el: Element) -> Void in
            for element in [el, el.getTextContent(), el.getTextGuideLine(), el.getClipPath()] {
                for animator in element?.animators ?? [] {
                    if let clip = animator.getClip(), clip.step(self.time, delta) { clip.ondestroy() }
                }
            }
        }
    }

    private func finish(_ ec: ECharts) {
        for _ in 0..<5 { step(ec, 500) }
    }

    private func chart(_ option: [String: Any]) -> ECharts {
        let ec = ECharts(width: 600, height: 400)
        ec.setOption(option)
        return ec
    }

    private func dispatch(_ ec: ECharts, _ type: String, _ dataIndex: Int) {
        var payload = Payload(type: type)
        payload.other = ["seriesIndex": 0, "dataIndex": dataIndex]
        ec.dispatchAction(payload)
        ec.applyChangedStates()
    }

    private func color(_ paint: ZRenderKit.ZRColor?) -> String? {
        if case .string(let value)? = paint { return value }
        return nil
    }

    private func element(_ ec: ECharts, _ dataIndex: Int) throws -> Element {
        return try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(dataIndex))
    }

    /// The item is selected while its label fades in. The normal state must not keep the first frame.
    func testLabelOfAnItemThatWasSelectedFromTheStart() throws {
        for type in ["pie", "funnel"] {
            let ec = chart(["series": [[
                "type": type, "selectedMode": "single",
                "data": [
                    ["name": "a", "value": 1, "selected": true] as [String: Any],
                    ["name": "b", "value": 2], ["name": "c", "value": 3]
                ]
            ] as [String: Any]]])
            finish(ec)
            dispatch(ec, "unselect", 0)
            finish(ec)

            let el = try element(ec, 0)
            XCTAssertEqual(el.currentStates, [])
            XCTAssertEqual(el.getTextContent()?.textStyle.opacity ?? 1, 1, type)
            let line = try XCTUnwrap(el.getTextGuideLine())
            XCTAssertEqual(line.pathStyle.strokePercent ?? 1, 1, type)
            XCTAssertEqual(line.pathStyle.opacity ?? 1, 1, type)
        }
    }

    /// New data arrives while the item is highlighted. The leader line keeps its new end.
    func testLeaderLineOfAHighlightedItemAfterAnUpdate() throws {
        func option(_ values: [Double]) -> [String: Any] {
            return ["series": [["type": "pie", "data": values.map { ["value": $0] }] as [String: Any]]]
        }
        let ec = chart(option([1, 2, 3]))
        finish(ec)
        dispatch(ec, "highlight", 1)
        finish(ec)
        ec.setOption(option([3, 1, 2]))
        finish(ec)
        dispatch(ec, "downplay", 1)
        finish(ec)

        let fresh = chart(option([3, 1, 2]))
        finish(fresh)
        for i in 0..<3 {
            let points = try (XCTUnwrap(element(ec, i).getTextGuideLine()).shape as! PolylineShape).points ?? []
            let expected = try (XCTUnwrap(element(fresh, i).getTextGuideLine()).shape as! PolylineShape).points ?? []
            XCTAssertEqual(points.count, expected.count)
            for (a, b) in zip(points, expected) {
                XCTAssertEqual(a.x, b.x, accuracy: 1e-6)
                XCTAssertEqual(a.y, b.y, accuracy: 1e-6)
            }
        }
    }

    /// The leader line of a series without own leader line code has the colour of the item.
    func testLeaderLineHasTheColourOfTheItem() throws {
        let ec = chart([
            "xAxis": ["type": "category", "data": ["a", "b", "c"]] as [String: Any], "yAxis": [:] as [String: Any],
            "series": [[
                "type": "bar", "label": ["show": true, "position": "top"] as [String: Any],
                "labelLine": ["show": true],
                "data": [1, ["value": 2, "itemStyle": ["color": "#ff0000"]] as [String: Any],
                         ["value": 3, "labelLine": ["lineStyle": ["color": "#00ff00"]]] as [String: Any]] as [Any]
            ] as [String: Any]]
        ])
        let strokes = try (0..<3).map { try color(element(ec, $0).getTextGuideLine()?.pathStyle.stroke) }
        XCTAssertEqual(strokes, ["#5070dd", "#ff0000", "#00ff00"])
    }

    func testLeaderLineOfHiddenLabelLineStaysHidden() throws {
        let ec = chart([
            "xAxis": ["type": "category", "data": ["a"]] as [String: Any], "yAxis": [:] as [String: Any],
            "series": [[
                "type": "bar", "data": [1], "label": ["show": true, "position": "top"] as [String: Any],
                "labelLine": ["show": false], "emphasis": ["labelLine": ["show": true]]
            ] as [String: Any]]
        ])
        XCTAssertNotEqual(try element(ec, 0).getTextGuideLine()?.ignore, false)
    }

    /// The symbols of a radar go to their new places together with the outline.
    func testRadarSymbolsMoveWithTheOutline() throws {
        func option(_ value: [Double]) -> [String: Any] {
            return [
                "animationDuration": 60, "animationDurationUpdate": 60,
                "radar": ["indicator": ["x", "y", "z"].map { ["name": $0, "max": 5] as [String: Any] }],
                "series": [["type": "radar", "data": [value]] as [String: Any]]
            ]
        }
        let ec = chart(option([1, 2, 3]))
        finish(ec)
        func symbols() throws -> [Element] {
            return try XCTUnwrap((element(ec, 0) as? Group)?.childAt(2) as? Group).children()
        }
        ec.setOption(option([3, 1, 2]))
        step(ec, 0)
        XCTAssertEqual(try XCTUnwrap(symbols().first).y, 180, accuracy: 0.001)
        step(ec, 12)
        XCTAssertEqual(try XCTUnwrap(symbols().first).y, 178.72, accuracy: 0.001)
        finish(ec)
        XCTAssertEqual(try XCTUnwrap(symbols().first).y, 140, accuracy: 0.001)
    }

    /// `blur.itemStyle.borderColor` is not set, so a blurred tile has no border.
    func testBorderOfABlurredTreemapTile() throws {
        let ec = chart(["series": [[
            "type": "treemap", "emphasis": ["focus": "self"],
            "data": [["name": "A", "value": 3] as [String: Any], ["name": "B", "value": 2]]
        ] as [String: Any]]])
        finish(ec)
        var backgrounds: [Rect] = []
        _ = ec.getRoot().traverse { (el: Element) -> Void in
            if let rect = el as? Rect, color(rect.pathStyle.fill) == "#fff" { backgrounds.append(rect) }
        }
        XCTAssertGreaterThan(backgrounds.count, 1)
        dispatch(ec, "highlight", 1)
        finish(ec)
        let blurred = backgrounds.filter { $0.currentStates == ["blur"] }
        XCTAssertFalse(blurred.isEmpty)
        XCTAssertTrue(blurred.allSatisfy { $0.pathStyle.fill == nil })
        dispatch(ec, "downplay", 1)
        finish(ec)
        XCTAssertTrue(backgrounds.allSatisfy {
            color($0.pathStyle.fill).flatMap { ZRenderKit.color.parse($0) } == [255, 255, 255, 1]
        })
    }

    /// The state of the model must not collect the values of the default state.
    func testDefaultStatesLeaveTheStateItselfAlone() throws {
        let el = Rect(["style": ["fill": "#5070dd"]])
        for name in ["emphasis", "blur", "select"] {
            el.ensureState(name).style = ["lineWidth": 2.0]
        }
        states.setDefaultStateProxy(el)
        for name in ["emphasis", "blur", "select"] {
            let resolved = try XCTUnwrap(el.stateProxy?(name, [name]))
            XCTAssertFalse(resolved === el.states[name], name)
            XCTAssertEqual(el.states[name]?.style?.count, 1, name)
        }
    }

    /// The first main type gets the highlight, so the order must not depend on the dictionary.
    func testOrderOfTheMainTypesOfAFinder() {
        let keys = ["seriesIndex", "targetNodeId", "geoIndex", "xAxisIndex", "legendName", "tooltipId"]
        for count in 1...keys.count {
            var finder: [String: Any] = [:]
            for key in keys.prefix(count) { finder[key] = 0 }
            let types = Array(model.preParseFinder(finder).queryOptionMap.keys())
            XCTAssertEqual(types, types.sorted())
            XCTAssertEqual(types.count, count)
        }
    }
}
