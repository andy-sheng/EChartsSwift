import XCTest
import ZRenderKit
@testable import EChartsKit

final class CandlestickLargeBoxTests: XCTestCase {
    private func boxes(_ itemStyle: [String: Any]) -> [LargeBoxPath] {
        let chart = ECharts(width: 400, height: 300)
        chart.setOption([
            "animation": false,
            "xAxis": ["type": "category", "data": ["a", "b", "c", "d"]] as [String: Any],
            "yAxis": [String: Any](),
            "series": [[
                "type": "candlestick", "large": true, "largeThreshold": 1.0, "itemStyle": itemStyle,
                "data": [[10.0, 12, 8, 15], [11.0, 11, 8, 15], [12.0, 10, 8, 15], [13.0, 9, 8, 15]]
            ] as [String: Any]]
        ])
        return chart.getStorage().getDisplayList(true).compactMap { $0 as? LargeBoxPath }
    }

    /// The painter fills one rect for each line that upstream strokes.
    func testLinesAreAsWideAsTheBorder() {
        for (itemStyle, width) in [([:], 1), (["borderWidth": 3.0], 3)] as [([String: Any], Double)] {
            // Rising, falling and doji candles. There are no doji ones.
            let rects = boxes(itemStyle).map { $0.largeSymbolBoostRects() ?? [] }
            XCTAssertEqual(rects.map { $0.isEmpty }, [false, false, true])
            for rects in rects {
                for i in stride(from: 0, to: rects.count, by: 4) {
                    XCTAssertTrue(rects[i + 2] == width || rects[i + 3] == width)
                }
            }
        }
    }

    func testNoBorderDrawsNothing() {
        for box in boxes(["borderWidth": 0.0]) {
            XCTAssertEqual(box.largeSymbolBoostRects()?.count, 0)
        }
    }

    func testShadowOfTheItemStyle() {
        for box in boxes(["shadowBlur": 5.0, "shadowColor": "#123", "shadowOffsetX": 2.0, "opacity": 0.5]) {
            XCTAssertEqual(box.pathStyle.shadowBlur, 5)
            XCTAssertEqual(box.pathStyle.shadowColor, "#123")
            XCTAssertEqual(box.pathStyle.shadowOffsetX, 2)
            XCTAssertEqual(box.pathStyle.opacity, 0.5)
        }
    }
}
