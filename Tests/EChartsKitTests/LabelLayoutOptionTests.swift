import XCTest
import ZRenderKit
@testable import EChartsKit

/// The `labelLayout` option on whole charts. The expected values are those of echarts.js 6.1.0.
final class LabelLayoutOptionTests: XCTestCase {

    /// The place of each label of the data in the chart.
    private func places(_ chart: EChartsView) -> [[Double]] {
        let data = chart.ec.getModel()!.getSeriesByIndex(0)!.getData()
        return labels(chart, data).map { label in
            let m = label.getComputedTransform() ?? [1, 0, 0, 1, 0, 0]
            return [m[4], m[5]].map { ($0 * 10).rounded() / 10 }
        }
    }

    private func labels(_ chart: EChartsView, _ data: SeriesData) -> [ZRText] {
        return (0..<data.count()).compactMap { i in
            var label = data.getItemGraphicEl(i)?.getTextContent()
            _ = (data.getItemGraphicEl(i) as? Group)?.traverse { child in
                if let text = child.getTextContent() { label = text }
                return false
            }
            return label
        }
    }

    private func chart(_ type: String, _ labelLayout: Any, animation: Bool = false) -> EChartsView {
        let chart = EChartsView(width: 600, height: 400)
        chart.setOption([
            "animation": animation,
            "xAxis": ["type": "category", "data": ["a", "b"]] as [String: Any], "yAxis": [String: Any](),
            "series": [[
                "type": type, "data": [3.0, 5.0], "label": ["show": true], "labelLayout": labelLayout
            ] as [String: Any]]
        ])
        return chart
    }

    func testOneCoordinateKeepsTheOther() {
        for (option, expected) in [
            (["x": 100.0], [[100, 243.5], [100, 192.5]]),
            (["y": 50.0], [[202.5, 50], [427.5, 50]]),
            (["x": "50%", "y": "25%"], [[300, 100], [300, 100]])
        ] as [([String: Any], [[Double]])] {
            let bars = chart("bar", option)
            XCTAssertEqual(places(bars), expected, "\(option)")
            bars.dispose()
        }
    }

    func testAlignmentByName() {
        let bars = chart("bar", ["align": "right", "verticalAlign": "top"])
        let style = labels(bars, bars.ec.getModel()!.getSeriesByIndex(0)!.getData())[0].textStyle
        XCTAssertEqual(style?.align, .right)
        XCTAssertEqual(style?.verticalAlign, .top)
        bars.dispose()
    }

    /// What the last update has set does not stay when the next one leaves it out.
    func testDefaultsComeBack() {
        let bars = chart("bar", ["x": 100.0, "rotate": 30.0, "fontSize": 20.0] as [String: Any])
        bars.setOption(["series": [["labelLayout": ["x": NSNull(), "rotate": NSNull(), "fontSize": NSNull()]]]])
        XCTAssertEqual(places(bars), [[202.5, 243.5], [427.5, 192.5]])
        let data = bars.ec.getModel()!.getSeriesByIndex(0)!.getData()
        for label in labels(bars, data) {
            guard case .number(12)? = label.textStyle?.fontSize else { return XCTFail("the font size stays") }
        }
        bars.dispose()
    }

    /// The leader lines of a pie follow the labels that the option moves.
    func testLeaderLinesFollow() {
        let pie = EChartsView(width: 600, height: 400)
        pie.setOption([
            "animation": false,
            "series": [["type": "pie", "data": [["name": "a", "value": 1.0], ["name": "b", "value": 1.0]],
                        "labelLayout": ["y": 30.0]] as [String: Any]]
        ])
        let data = pie.ec.getModel()!.getSeriesByIndex(0)!.getData()
        for i in 0..<2 {
            let line = data.getItemGraphicEl(i)?.getTextGuideLine()?.shape as? PolylineShape
            XCTAssertEqual(line?.points?.last?.y ?? .nan, 30, accuracy: 6)
        }
        pie.dispose()
    }

    func testDraggedLabelTakesItsLeaderLineAlong() throws {
        let pie = EChartsView(width: 600, height: 400)
        pie.setOption([
            "animation": false,
            "series": [["type": "pie", "data": [["name": "a", "value": 1.0], ["name": "b", "value": 1.0]],
                        "labelLayout": ["draggable": true]] as [String: Any]]
        ])
        let sector = try XCTUnwrap(pie.ec.getModel()!.getSeriesByIndex(0)!.getData().getItemGraphicEl(0))
        let label = try XCTUnwrap(sector.getTextContent())
        XCTAssertEqual(label.draggable, .true)
        XCTAssertEqual(label.cursor, "move")
        func end() -> VectorArray? { return (sector.getTextGuideLine()?.shape as? PolylineShape)?.points?.last }
        XCTAssertEqual(end().map { [$0.x.rounded(), $0.y.rounded()] }, [445, 200])
        label.x += 40
        label.y -= 60
        label.trigger("drag")
        XCTAssertEqual(end().map { [$0.x.rounded(), $0.y.rounded()] }, [490, 140])
        pie.dispose()
    }
}
