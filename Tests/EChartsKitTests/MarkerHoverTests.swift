import XCTest
@testable import EChartsKit
@testable import ZRenderKit

// Regression: markLine / markArea had NO hover effect — upstream wires emphasis on the marker
// elements (Line.ts:243-336 for the markLine group; MarkAreaView.ts:388-392 for the area polygon).
// both are now wired (MarkLineView.swift:698 / MarkAreaView.swift:479-481) as highDown
// dispatchers carrying emphasis states; this test guards that.
final class MarkerHoverTests: XCTestCase {
    private func strokeString(_ el: Path?) -> String? {
        if case let .string(s)? = el?.pathStyle?.stroke { return s }
        return nil
    }
    private func fillString(_ el: Path?) -> String? {
        if case let .string(s)? = el?.pathStyle?.fill { return s }
        return nil
    }

    func testMarkLineHoverLiftsAndRestores() {
        let v = EChartsView(width: 480, height: 360)
        v.setOption(["animation": false,
                     "xAxis": ["type": "category", "data": ["a", "b", "c"]] as [String: Any],
                     "yAxis": ["type": "value"],
                     "series": [["type": "bar", "data": [10, 20, 30],
                                 "markLine": ["data": [["type": "average", "name": "avg"] as [String: Any]]]
                                     as [String: Any]] as [String: Any]]])
        _ = v.zr.storage.getDisplayList(true)

        var lineEl: Line?
        _ = v.ec.getRoot().traverse { el in
            if lineEl == nil, el.name == "line", let p = el as? Line { lineEl = p }
            return false
        }
        guard let line = lineEl, let shape = line.shape as? LineShape else {
            XCTFail("markLine must render a Line"); return
        }

        let normalStroke = strokeString(line)
        XCTAssertNotNil(normalStroke, "markLine line has a stroke")

        // Hover the segment midpoint (global coords — LineDraw group is untransformed).
        let mid = line.transformCoordToGlobal((shape.x1 + shape.x2) / 2, (shape.y1 + shape.y2) / 2)
        v._injectPointerForTest(type: "mousemove", zrX: mid[0], zrY: mid[1])

        XCTAssertTrue(line.currentStates.contains("emphasis"),
                      "hovering the markLine must enter emphasis (states=\(line.currentStates))")
        XCTAssertNotEqual(strokeString(line), normalStroke,
                          "default emphasis must LIFT the line stroke — normal=\(normalStroke ?? "nil")")

        v._injectPointerForTest(type: "mousemove", zrX: 2, zrY: 2)
        XCTAssertFalse(line.currentStates.contains("emphasis"), "mouseout restores")
        XCTAssertEqual(strokeString(line), normalStroke, "stroke restored after mouseout")
    }

    func testMarkAreaHoverLiftsAndRestores() {
        let v = EChartsView(width: 480, height: 360)
        v.setOption(["animation": false,
                     "xAxis": ["type": "category", "data": ["a", "b", "c"]] as [String: Any],
                     "yAxis": ["type": "value"],
                     "series": [["type": "bar", "data": [10, 20, 30],
                                 "markArea": ["data": [[["xAxis": "a"] as [String: Any],
                                                        ["xAxis": "b"] as [String: Any]]]]
                                     as [String: Any]] as [String: Any]]])
        _ = v.zr.storage.getDisplayList(true)

        var areaEl: ZRenderKit.Polygon?
        _ = v.ec.getRoot().traverse { el in
            if areaEl == nil, let p = el as? ZRenderKit.Polygon { areaEl = p }
            return false
        }
        guard let area = areaEl, let rect = area.getBoundingRect() else {
            XCTFail("markArea must render a polygon"); return
        }

        let normalFill = fillString(area)
        XCTAssertNotNil(normalFill, "markArea polygon has a fill")

        let c = area.transformCoordToGlobal(rect.x + rect.width / 2, rect.y + rect.height / 2)
        v._injectPointerForTest(type: "mousemove", zrX: c[0], zrY: c[1])

        XCTAssertTrue(area.currentStates.contains("emphasis"),
                      "hovering the markArea must enter emphasis (states=\(area.currentStates))")
        XCTAssertNotEqual(fillString(area), normalFill,
                          "default emphasis must LIFT the area fill — normal=\(normalFill ?? "nil")")

        v._injectPointerForTest(type: "mousemove", zrX: 2, zrY: 2)
        XCTAssertFalse(area.currentStates.contains("emphasis"), "mouseout restores")
        XCTAssertEqual(fillString(area), normalFill, "fill restored after mouseout")
    }

    private func markedChart() -> EChartsView {
        let v = EChartsView(width: 400, height: 300)
        v.setOption([
            "animation": false,
            "grid": ["left": 50.0, "right": 50.0, "top": 50.0, "bottom": 50.0] as [String: Any],
            "xAxis": ["type": "category", "data": (0..<10).map { "c\($0)" }] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "series": [[
                "type": "line", "data": [3.0, 5, 2, 8, 6, 9, 1, 4, 7, 10],
                "markArea": ["data": [
                    [["xAxis": "c1", "name": "zone"], ["xAxis": "c3"]],
                    [["xAxis": "c5", "itemStyle": ["color": "#0f0"]] as [String: Any], ["xAxis": "c6"]]
                ] as [Any]] as [String: Any],
                "markLine": ["data": [["type": "average", "name": "avg"]]] as [String: Any],
                "markPoint": ["data": [["type": "max", "name": "mx"]]] as [String: Any]
            ] as [String: Any]] as [Any]
        ])
        _ = v.zr.storage.getDisplayList(true)
        return v
    }

    /// The color of the series comes from the palette. An area without a color of its own gets it with alpha 0.4.
    func testMarkAreaOfPaletteColorIsTranslucent() {
        let v = markedChart()
        let fills = v.zr.storage.getDisplayList(true).compactMap { fillString($0 as? ZRenderKit.Polygon) }
        XCTAssertEqual(fills, ["rgba(80,112,221,0.4)", "#0f0"])
        v.dispose()
    }

    /// The events of a marker tell the marker component and the series that it belongs to.
    func testMouseEventsOfMarkers() {
        let v = markedChart()
        var events: [String] = []
        for type in ["mouseover", "click"] {
            v.on(type) { e in
                events.append("\(type) \(e.componentType ?? "nil") \(e.componentIndex ?? -1) \(e.seriesIndex ?? -1) "
                    + "\(e.dataIndex ?? -1) \(e.name ?? "nil")")
            }
        }
        for (x, y) in [(130.0, 100.0), (200.0, 140.0), (335.0, 40.0)] {
            for type in ["mousemove", "mousedown", "mouseup", "click"] {
                v._injectPointerForTest(type: type, zrX: x, zrY: y)
            }
        }
        XCTAssertEqual(events, [
            "mouseover markArea 0.0 0.0 0.0 zone", "click markArea 0.0 0.0 0.0 zone",
            "mouseover markLine 0.0 0.0 0.0 avg", "click markLine 0.0 0.0 0.0 avg",
            "mouseover markPoint 0.0 0.0 0.0 mx", "click markPoint 0.0 0.0 0.0 mx"
        ])
        v.dispose()
    }
}
