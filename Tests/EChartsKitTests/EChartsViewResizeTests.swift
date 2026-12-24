// `EChartsView.resize`: the host tells the chart about a new size and the chart is laid out again.
// No upstream counterpart (upstream: `ECharts.resize`, which owns its zr).
import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class EChartsViewResizeTests: XCTestCase {

    private final class RecordingPainter: PainterBase {
        var width = 400.0, height = 300.0, dpr = 1.0
        var resizeCount = 0
        func refresh(_ displayList: [Displayable]) {}
        func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) {
            resizeCount += 1
            self.width = width ?? self.width
            self.height = height ?? self.height
            self.dpr = dpr ?? self.dpr
        }
        func clear() {}
        func getWidth() -> Double { width }
        func getHeight() -> Double { height }
        func dispose() {}
    }

    private func gridRect(_ view: EChartsView) throws -> LayoutRect {
        let grid = try XCTUnwrap(view.ec.getModel()?.getComponent("grid") as? GridModel)
        return try XCTUnwrap(grid.coordinateSystem as? Grid).getRect()
    }

    private let option: [String: Any] = [
        "animation": false,
        "grid": ["left": 50, "right": 50, "top": 40, "bottom": 40],
        "xAxis": ["type": "category", "data": ["a", "b"]],
        "yAxis": [String: Any](),
        "series": [["type": "bar", "data": [1, 2]]]
    ]

    func testResizeLaysOutTheChartAndResizesThePainter() throws {
        let painter = RecordingPainter()
        let view = EChartsView(width: 400, height: 300, painter: painter)
        view.setOption(option)
        XCTAssertEqual(try gridRect(view).width, 300)

        view.resize(width: 800, height: 600, devicePixelRatio: 2)
        XCTAssertEqual(try gridRect(view).width, 700)
        XCTAssertEqual(try gridRect(view).height, 520)
        XCTAssertEqual(painter.width, 800)
        XCTAssertEqual(painter.height, 600)
        XCTAssertEqual(painter.dpr, 2)
        XCTAssertEqual(view.ec.getWidth(), 800)
    }

    func testNilKeepsTheCurrentValue() throws {
        let view = EChartsView(width: 400, height: 300)
        view.setOption(option)
        view.resize(width: nil, height: 500)
        XCTAssertEqual(try gridRect(view).width, 300)
        XCTAssertEqual(try gridRect(view).height, 420)
    }

    func testTheSameSizeAndASizeOfNothingAreIgnored() throws {
        let painter = RecordingPainter()
        let view = EChartsView(width: 400, height: 300, painter: painter)
        view.setOption(option)
        var updates = 0
        view.on("updated") { _ in updates += 1 }

        view.resize(width: 400, height: 300)
        view.resize(width: 0, height: 300)
        view.resize(width: .nan, height: 300)
        view.resize(width: 400, height: .infinity)
        XCTAssertEqual(updates, 0)
        XCTAssertEqual(painter.resizeCount, 0)
        XCTAssertEqual(try gridRect(view).width, 300)

        // Only the scale changed: `sampling` and the decals depend on it.
        view.resize(width: 400, height: 300, devicePixelRatio: 3)
        XCTAssertEqual(updates, 1)
        XCTAssertEqual(painter.dpr, 3)
        XCTAssertEqual(try gridRect(view).width, 300)
    }

    func testTheApiHasTheScaleOfThePainter() {
        let painter = RecordingPainter()
        painter.dpr = 2
        let view = EChartsView(width: 400, height: 300, painter: painter)
        XCTAssertEqual(view.ec.getDevicePixelRatio(), 2)
        XCTAssertEqual(view.ec.api.getDevicePixelRatio(), 2)
        view.resize(width: nil, height: nil, devicePixelRatio: 3)
        XCTAssertEqual(view.ec.api.getDevicePixelRatio(), 3)
        // Without a painter that has a scale.
        XCTAssertEqual(EChartsView(width: 400, height: 300).ec.getDevicePixelRatio(), 1)
        XCTAssertEqual(ECharts(width: 400, height: 300).getDevicePixelRatio(), 1)
    }

    func testResizeBeforeTheFirstOptionAndAfterDispose() throws {
        let view = EChartsView(width: 1, height: 1)
        view.resize(width: 400, height: 300)
        view.setOption(option)
        XCTAssertEqual(try gridRect(view).width, 300)
        view.dispose()
        view.resize(width: 800, height: 600)
        XCTAssertEqual(view.ec.getWidth(), 400)
    }

    func testMediaQueriesAreEvaluatedAgain() throws {
        let view = EChartsView(width: 400, height: 300)
        view.setOption([
            "baseOption": option,
            "media": [["query": ["minWidth": 600], "option": ["grid": ["left": 200]]]]
        ])
        XCTAssertEqual(try gridRect(view).x, 50)
        view.resize(width: 800, height: 300)
        XCTAssertEqual(try gridRect(view).x, 200)
    }
}
