import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// A view or a brush controller listens on the zr while it is in use. An update can dispose of it or enable it again,
/// and then the former listeners have to go.
final class ListenersAfterUpdateTests: XCTestCase {
    private func listenerCounts(_ chart: EChartsView) -> [Int] {
        func child(_ value: Any?, _ label: String) -> Any? {
            return value.flatMap { Mirror(reflecting: $0).children.first { $0.label == label }?.value }
        }
        let handlers = child(child(chart.zr.handler, "_eventful"), "_$handlers") as? [String: [Any]]
        XCTAssertNotNil(handlers)
        return ["mousedown", "mousemove", "mouseup"].map { handlers?[$0]?.count ?? 0 }
    }

    private func countsAfterUpdates(
        _ option: [String: Any], notMerge: Bool, _ action: Payload? = nil
    ) -> (first: [Int], last: [Int], cleared: [Int]) {
        let chart = EChartsView(width: 400, height: 300)
        var first: [Int] = []
        for i in 0..<10 {
            chart.setOption(option, notMerge: notMerge)
            if let action = action { chart.dispatchAction(action) }
            if i == 0 { first = listenerCounts(chart) }
        }
        let last = listenerCounts(chart)
        chart.setOption([:], notMerge: true)
        defer { chart.dispose() }
        return (first, last, listenerCounts(chart))
    }

    func testParallel() {
        let option: [String: Any] = [
            "animation": false, "parallel": [:] as [String: Any],
            "parallelAxis": [["dim": 0.0], ["dim": 1.0]],
            "series": [["type": "parallel", "data": [[1.0, 2.0], [3.0, 4.0]]] as [String: Any]]
        ]
        for notMerge in [true, false] {
            let counts = countsAfterUpdates(option, notMerge: notMerge)
            XCTAssertEqual(counts.last, counts.first)
            XCTAssertEqual(counts.cleared, zip(counts.last, [1, 1, 1]).map { $0 - $1 })
        }
    }

    func testBrushEnabledAgainAfterEachUpdate() {
        var arm = Payload(type: "takeGlobalCursor")
        arm.other["key"] = "brush"
        arm.other["brushOption"] = ["brushType": "rect"]
        let option: [String: Any] = [
            "animation": false, "brush": ["toolbox": ["rect"], "xAxisIndex": 0.0] as [String: Any],
            "xAxis": [:] as [String: Any], "yAxis": [:] as [String: Any],
            "series": [["type": "scatter", "data": [[1.0, 2.0], [3.0, 4.0]]] as [String: Any]]
        ]
        for notMerge in [true, false] {
            let counts = countsAfterUpdates(option, notMerge: notMerge, arm)
            XCTAssertEqual(counts.last, counts.first)
            XCTAssertEqual(counts.cleared, zip(counts.last, [1, 1, 1]).map { $0 - $1 })
        }
    }
}
