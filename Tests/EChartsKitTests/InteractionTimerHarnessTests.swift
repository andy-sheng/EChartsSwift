import XCTest
import EChartsDemoCore

final class InteractionTimerHarnessTests: XCTestCase {
    /// The page contains echarts.js, which a fresh clone does not have yet.
    override func setUpWithError() throws {
        try XCTSkipUnless(FileManager.default.fileExists(atPath: Upstream.echartsDistJS.path),
                          "no upstream/echarts: run scripts/sync-upstream.sh")
    }

    func testSnapshotCanCaptureDemoIntervalsForExplicitLogicalTicks() throws {
        let demo = try XCTUnwrap(EChartsDemoRegistry.byName("official-scatter-symbol-morph"))
        let page = try XCTUnwrap(
            echartsHTMLPage(demo, snapshot: true, captureIntervals: true)
        )

        XCTAssertTrue(page.contains("var __captureIntervals = true;"))
        XCTAssertTrue(page.contains("window.__capturedIntervals.push(body);"))
        XCTAssertTrue(page.contains("setInterval(function ()"), "official timer body stays in page")
    }

    func testOrdinarySnapshotDoesNotEnableIntervalCapture() throws {
        let demo = try XCTUnwrap(EChartsDemoRegistry.byName("official-scatter-symbol-morph"))
        let page = try XCTUnwrap(echartsHTMLPage(demo, snapshot: true))

        XCTAssertTrue(page.contains("var __captureIntervals = false;"))
    }
}
