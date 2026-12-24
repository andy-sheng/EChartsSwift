// `GlobalModel.option` is one live object upstream: components see the global settings that are merged
// before them, and `getOption()` returns what interactions changed since the last setOption.

import XCTest
@testable import EChartsKit
import ZRenderKit

final class GlobalOptionLiveTests: XCTestCase {

    private func makeChart() -> ECharts {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "animation": true,
            "legend": [String: Any](),
            "xAxis": ["type": "category", "data": ["a", "b", "c", "d"]] as [String: Any],
            "yAxis": [String: Any](),
            "dataZoom": [["type": "slider"]],
            "series": [
                ["type": "bar", "name": "A", "data": [1.0, 2, 3, 4]] as [String: Any],
                ["type": "bar", "name": "B", "data": [4.0, 3, 2, 1]] as [String: Any],
            ],
        ])
        return ec
    }

    func testGetOptionReflectsInteractions() throws {
        let ec = makeChart()
        var zoom = Payload(type: "dataZoom")
        zoom.other = ["dataZoomIndex": 0.0, "start": 25.0, "end": 75.0]
        ec.dispatchAction(zoom)
        var legend = Payload(type: "legendUnSelect")
        legend.other = ["name": "A"]
        ec.dispatchAction(legend)

        let option = try XCTUnwrap(ec.getOption())
        let dataZoom = try XCTUnwrap((option["dataZoom"] as? [Any])?.first as? [String: Any])
        XCTAssertEqual(dataZoom["start"] as? Double, 25)
        XCTAssertEqual(dataZoom["end"] as? Double, 75)
        let legendOption = try XCTUnwrap((option["legend"] as? [Any])?.first as? [String: Any])
        XCTAssertEqual((legendOption["selected"] as? [String: Any])?["A"] as? Bool, false)
        ec.dispose()
    }

    /// The returned option is a copy: changing the chart later does not change it.
    func testGetOptionReturnsSnapshot() throws {
        let ec = makeChart()
        let before = try XCTUnwrap(ec.getOption())
        var zoom = Payload(type: "dataZoom")
        zoom.other = ["dataZoomIndex": 0.0, "start": 25.0, "end": 75.0]
        ec.dispatchAction(zoom)
        let dataZoom = try XCTUnwrap((before["dataZoom"] as? [Any])?.first as? [String: Any])
        XCTAssertEqual(dataZoom["start"] as? Double, 0)
        ec.dispose()
    }

    /// DataZoomModel derives its throttle from the global animation options while it is created.
    func testComponentsSeeGlobalOptionWhileCreated() {
        let ec = makeChart()
        XCTAssertEqual(ec.getModel()?.getComponent("dataZoom")?.get("throttle") as? Double, 100)
        ec.dispose()

        let still = ECharts(width: 400, height: 300)
        still.setOption(["animation": false, "dataZoom": [["type": "slider"]],
                         "xAxis": ["data": ["a"]], "yAxis": [String: Any](), "series": [Any]()])
        XCTAssertEqual(still.getModel()?.getComponent("dataZoom")?.get("throttle") as? Double, 20)
        still.dispose()
    }
}
