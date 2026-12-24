import XCTest
import ZRenderKit
@testable import EChartsKit

/// Roaming updates the series in place (`updateTransform`). `labelLayout` has to be applied after it as
/// it is after a full update.
final class LabelLayoutAfterRoamTests: XCTestCase {
    private func labels(_ chart: EChartsView) -> [ZRText] {
        let data = chart.ec.getModel()!.getSeriesByIndex(0)!.getData()
        return (0..<data.count()).compactMap { i in
            var label = data.getItemGraphicEl(i)?.getTextContent()
            _ = (data.getItemGraphicEl(i) as? Group)?.traverse { child in
                if let text = child.getTextContent() { label = text }
                return false
            }
            return label
        }
    }

    private func roam(_ chart: EChartsView, zoom: Double) {
        var payload = Payload(type: "geoRoam")
        payload.other["componentType"] = "geo"
        payload.other["zoom"] = zoom
        payload.other["originX"] = 260.0
        payload.other["originY"] = 160.0
        chart.ec.dispatchAction(payload)
        _ = chart.zr.storage.getDisplayList(true)
    }

    private func chart(_ labelLayout: [String: Any]) -> EChartsView {
        let square: [[Double]] = [[0, 0], [30, 0], [30, 10], [0, 10], [0, 0]]
        ECharts.registerMap("label-layout-roam", [
            "type": "FeatureCollection",
            "features": [[
                "type": "Feature", "properties": ["name": "Land"] as [String: Any],
                "geometry": ["type": "Polygon", "coordinates": [square]] as [String: Any]
            ] as [String: Any]] as [Any]
        ] as [String: Any])
        let chart = EChartsView(width: 520, height: 320)
        chart.setOption([
            "animation": false,
            "geo": ["map": "label-layout-roam", "roam": true] as [String: Any],
            "series": [[
                "type": "scatter", "coordinateSystem": "geo", "symbolSize": 10.0, "labelLayout": labelLayout,
                "label": ["show": true, "formatter": "LABELTEXT", "position": "right"] as [String: Any],
                "data": [[15.0, 5.0, 1.0], [15.5, 5.1, 1.0]]
            ] as [String: Any]] as [Any]
        ])
        _ = chart.zr.storage.getDisplayList(true)
        return chart
    }

    func testHiddenLabelsComeBackWhenThereIsRoom() {
        let chart = chart(["hideOverlap": true])
        XCTAssertEqual(labels(chart).filter { $0.ignore }.count, 1)
        roam(chart, zoom: 20)
        XCTAssertEqual(labels(chart).filter { $0.ignore }.count, 0)
        roam(chart, zoom: 1 / 20)
        XCTAssertEqual(labels(chart).filter { $0.ignore }.count, 1)
        chart.dispose()
    }

    func testFixedPositionStays() {
        let chart = chart(["x": 100.0, "y": 20.0])
        func position() -> [Double] {
            let label = labels(chart)[0]
            label.updateTransform()
            return label.transform.map { [$0[4], $0[5]] } ?? []
        }
        let before = position()
        XCTAssertEqual(before, [100, 20])
        roam(chart, zoom: 3)
        XCTAssertEqual(position(), before)
        chart.dispose()
    }
}
