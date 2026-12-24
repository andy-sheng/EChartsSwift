// The end symbols and the label of a line (lines series, graph edges): they follow the line in every frame of an
// update, and a graph edge has the same parts as every other line.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class LineElementTests: XCTestCase {

    private typealias Option = [String: Any]

    private func sample(_ el: Element, at time: Double) {
        for clip in el.animators.compactMap({ $0.getClip() }) {
            clip.resetForDeterministicSampling()
            _ = clip.sampleForDeterministicRendering(at: 0)
            _ = clip.sampleForDeterministicRendering(at: time)
        }
    }

    private func chart(_ option: Option) -> ECharts {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(option)
        return ec
    }

    func testEndSymbolsAndLabelFollowTheLineDuringAnUpdate() throws {
        func option(_ y: Double) -> Option {
            let series: Option = [
                "type": "lines", "coordinateSystem": "cartesian2d", "symbol": ["circle", "arrow"], "symbolSize": 10.0,
                "label": ["show": true, "position": "middle", "distance": 0.0], "data": [["coords": [[0.0, 0.0], [10.0, y]]]]
            ]
            let axis: Option = ["type": "value", "min": 0.0, "max": 10.0]
            return ["animationDuration": 0.0, "animationDurationUpdate": 1000.0, "animationEasingUpdate": "linear",
                    "xAxis": axis, "yAxis": axis, "series": [series]]
        }
        let ec = chart(option(0))
        ec.setOption(option(10))
        let group = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(0) as? ECLine)
        let line = try XCTUnwrap(group.getLinePath() as? Line)
        let to = try XCTUnwrap(group.childOfName("to"))
        let label = try XCTUnwrap(group.getTextContent())
        for time in [250.0, 500, 1000] {
            sample(line, at: time)
            _ = ec.storage.getDisplayList(true)
            let end = line.pointAt(1), middle = line.pointAt(0.5)
            XCTAssertEqual(to.y, end[1], accuracy: 1e-6, "\(time)")
            XCTAssertEqual(label.y, middle[1], accuracy: 1e-6, "\(time)")
            XCTAssertEqual(to.rotation, -Double.pi / 2 - atan2(end[1] - line.pointAt(0)[1], end[0] - line.pointAt(0)[0]), accuracy: 1e-6)
        }
    }

    func testGraphEdgesAreLines() throws {
        let series: Option = [
            "type": "graph", "layout": "none", "animation": false, "edgeSymbol": ["none", "arrow"], "edgeSymbolSize": 10.0,
            "edgeLabel": ["show": true, "position": "end"],
            "lineStyle": ["color": "#123456", "opacity": 0.5], "emphasis": ["lineStyle": ["color": "#ff0000"]],
            "data": [["name": "a", "x": 0.0, "y": 0.0, "value": 3.0], ["name": "b", "x": 100.0, "y": 100.0]],
            "links": [["source": "a", "target": "b"], ["source": "b", "target": "a", "lineStyle": ["curveness": 0.3]]]
        ]
        let ec = chart(["series": [series]])
        let edges = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0) as? GraphSeriesModel).getEdgeData()
        let edge = try XCTUnwrap(edges.getItemGraphicEl(0) as? ECLine)
        let line = try XCTUnwrap(edge.getLinePath() as? Line)
        XCTAssertTrue((edges.getItemGraphicEl(1) as? ECLine)?.getLinePath() is BezierCurve)

        let arrow = try XCTUnwrap(edge.childOfName("to") as? Path)
        XCTAssertNil(edge.childOfName("from"))
        XCTAssertEqual(arrow.z2, line.z2)
        guard case .string("#123456")? = arrow.pathStyle.fill else { return XCTFail("\(String(describing: arrow.pathStyle.fill))") }
        XCTAssertEqual(arrow.pathStyle.opacity, 0.5)

        // An edge takes its label from the node with the same index, or from its own name if that has no value.
        XCTAssertEqual(edge.getTextContent()?.textStyle.text, "3")
        XCTAssertEqual(edges.getItemGraphicEl(1)?.getTextContent()?.textStyle.text, "b > a")
        let end = line.pointAt(1), label = try XCTUnwrap(edge.getTextContent())
        XCTAssertEqual(label.x, end[0] + 5 * (end[0] - line.pointAt(0)[0]) / hypot(end[0] - line.pointAt(0)[0], end[1] - line.pointAt(0)[1]), accuracy: 1e-6)

        // The arrow is highlighted together with the line. The type is a name, as in the documentation.
        var payload = Payload(type: "highlight")
        payload.other = ["seriesIndex": 0.0, "dataType": "edge", "dataIndex": 0.0]
        ec.dispatchAction(payload)
        XCTAssertTrue(line.currentStates.contains("emphasis"))
        XCTAssertTrue(arrow.currentStates.contains("emphasis"))
        XCTAssertTrue(jsLooseEquals(SeriesDataType.edge, "edge"))
        XCTAssertFalse(jsLooseEquals("node", SeriesDataType.edge))
    }
}
