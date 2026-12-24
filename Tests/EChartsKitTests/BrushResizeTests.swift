import XCTest
@testable import ZRenderKit
@testable import EChartsKit

/// Dragging the edges and corners of a brush selection. The expected ranges are those of echarts.js.
final class BrushResizeTests: XCTestCase {

    /// Select from (100, 100) to (220, 220), then drag along `points`. Returns the range of the last `brush` event.
    private func range(_ type: String, _ points: [[Double]]) -> [Double] {
        let chart = jsonChart("""
        {"animation":false,"grid":{"left":50,"right":50,"top":50,"bottom":50},
         "xAxis":{"min":0,"max":500},"yAxis":{"min":0,"max":300},
         "brush":{"xAxisIndex":0,"brushType":"\(type)","transformable":true},
         "series":[{"type":"scatter","data":[[100,100],[200,200]]}]}
        """)
        defer { chart.dispose() }
        var cursor = Payload(type: "takeGlobalCursor")
        cursor.other["key"] = "brush"
        cursor.other["brushOption"] = ["brushType": type, "brushMode": "single"]
        chart.dispatchAction(cursor)

        var range: Any?
        chart.on("brush") { params in
            range = ((params as? ECActionEvent)?.eventData["areas"] as? [[String: Any]])?.first?["range"]
        }
        func drag(_ points: [[Double]]) {
            for (type, point) in [("mousemove", points[0]), ("mousedown", points[0])]
                + points.dropFirst().map({ ("mousemove", $0) }) + [("mouseup", points.last!)] {
                chart._injectPointerForTest(type: type, zrX: point[0], zrY: point[1])
                chart.zr.animation.update()
            }
        }
        drag([[100, 100], [130, 130], [220, 220]])
        XCTAssertEqual(flat(range), type == "rect" ? [100, 220, 100, 220] : [100, 220])
        drag(points)
        return flat(range)
    }

    private func flat(_ range: Any?) -> [Double] {
        return (range as? [[Double]])?.flatMap { $0 } ?? (range as? [Double]) ?? []
    }

    func testEdges() {
        XCTAssertEqual(range("rect", [[219, 150], [230, 150], [250, 150]]), [100, 251, 100, 220], "right")
        XCTAssertEqual(range("rect", [[101, 150], [90, 150], [80, 150]]), [79, 220, 100, 220], "left")
        XCTAssertEqual(range("rect", [[150, 101], [150, 90], [150, 80]]), [100, 220, 79, 220], "top")
        XCTAssertEqual(range("rect", [[150, 219], [150, 230], [150, 250]]), [100, 220, 100, 251], "bottom")
    }

    func testCorners() {
        XCTAssertEqual(range("rect", [[101, 101], [90, 90], [80, 80]]), [79, 220, 79, 220], "top left")
        XCTAssertEqual(range("rect", [[219, 219], [230, 230], [250, 240]]), [100, 251, 100, 241], "bottom right")
    }

    func testBands() {
        XCTAssertEqual(range("lineX", [[219, 150], [230, 150], [250, 150]]), [100, 251], "lineX")
        XCTAssertEqual(range("lineX", [[101, 150], [90, 150], [80, 150]]), [79, 220], "lineX")
        XCTAssertEqual(range("lineY", [[150, 219], [150, 230], [150, 250]]), [100, 251], "lineY")
    }

    func testTheMiddleMovesTheSelection() {
        XCTAssertEqual(range("rect", [[160, 160], [170, 160], [180, 160]]), [120, 240, 100, 220])
    }
}
