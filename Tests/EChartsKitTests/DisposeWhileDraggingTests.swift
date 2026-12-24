import XCTest
@testable import ZRenderKit
@testable import EChartsKit

/// Dragging a handle of a component sends an event, and the app may dispose the chart in its handler. After that
/// zrender still looks for the element under the pointer.
final class DisposeWhileDraggingTests: XCTestCase {

    private func drag(
        _ chart: EChartsView, _ event: String, _ points: [[Double]], file: StaticString = #filePath, line: UInt = #line
    ) {
        var disposed = 0
        chart.on(event) { [weak chart] _ in
            disposed += 1
            chart?.dispose()
        }
        chart._injectPointerForTest(type: "mousemove", zrX: points[0][0], zrY: points[0][1])
        chart._injectPointerForTest(type: "mousedown", zrX: points[0][0], zrY: points[0][1])
        for point in points.dropFirst() where disposed == 0 {
            chart._injectPointerForTest(type: "mousemove", zrX: point[0], zrY: point[1])
        }
        XCTAssertEqual(disposed, 1, "the drag has to reach the handler", file: file, line: line)
        XCTAssertTrue(chart.isDisposed(), file: file, line: line)
    }

    func testSliderDataZoom() {
        for points in [[[153.0, 368.0], [175, 368], [200, 368]], [[300, 351], [320, 351], [340, 351]]] {
            let chart = jsonChart("""
            {"animation":false,"grid":{"left":50,"right":50,"top":50,"bottom":50},
             "xAxis":{"type":"category","data":["a","b","c","d"]},"yAxis":{},
             "dataZoom":[{"type":"slider","start":20,"end":80,"realtime":true,"throttle":0}],
             "series":[{"type":"line","data":[1,2,3,4]}]}
            """)
            drag(chart, "datazoom", points)
        }
    }

    func testCalculableVisualMap() {
        for points in [[[38.0, 122.0], [38, 140], [38, 160]], [[38, 190], [38, 200], [38, 210]]] {
            let chart = jsonChart("""
            {"animation":false,"xAxis":{},"yAxis":{},
             "visualMap":{"min":0,"max":10,"calculable":true,"left":10,"top":100},
             "series":[{"type":"scatter","data":[[1,1],[5,5],[9,9]]}]}
            """)
            drag(chart, "datarangeselected", points)
        }
    }
}
