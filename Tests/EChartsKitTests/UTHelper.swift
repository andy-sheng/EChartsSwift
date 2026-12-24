// Ported from echarts/test/ut/core/utHelper.ts — keep in sync with upstream
//
// The helpers of the ported upstream unit tests. Only the ones that a Swift test uses.
//
// `createChart` of a browser needs a DOM element that is 500 x 400; here the size is an argument
//   of `ECharts` itself.

import XCTest
import Foundation
@testable import EChartsKit

func createChart(width: Double = 500, height: Double = 400, theme: Any? = nil) -> ECharts {
    return ECharts(width: width, height: height, theme: theme)
}

func getECModel(_ chart: ECharts) -> GlobalModel! {
    return chart.getModel()
}

/// Upstream reads `chart._chartsMap[series.__viewId]`.
func getChartView(_ chart: ECharts, _ series: SeriesModel?) -> ChartView? {
    guard let viewId = series?.__viewId else { return nil }
    return chart.testChartViews.first { $0.__id == viewId }
}

/// What `body` prints. `log.warn` / `log.error` (upstream: `console.warn` / `console.error`) print to the
/// standard output.
func captureStandardOutput(_ body: () -> Void) -> String {
    let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: file) }
    fflush(stdout)
    let saved = dup(STDOUT_FILENO)
    let target = open(file.path, O_CREAT | O_WRONLY | O_TRUNC, 0o600)
    dup2(target, STDOUT_FILENO)
    body()
    fflush(stdout)
    dup2(saved, STDOUT_FILENO)
    close(saved)
    close(target)
    return (try? String(contentsOf: file, encoding: .utf8)) ?? ""
}

/// upstream specs: `pointEquals(p1, p2)` with DELTA = 1E-3.
func assertPointEquals(
    _ actual: Any?, _ expected: [Double], file: StaticString = #filePath, line: UInt = #line
) {
    let point = (actual as? [Double]) ?? (actual as? Double).map { [$0] } ?? []
    guard point.count == expected.count else {
        XCTFail("\(String(describing: actual)) is not \(expected)", file: file, line: line)
        return
    }
    for (a, b) in zip(point, expected) {
        XCTAssertEqual(a, b, accuracy: 1e-3, file: file, line: line)
    }
}
