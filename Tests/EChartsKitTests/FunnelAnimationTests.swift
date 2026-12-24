// A funnel with animation, which is the default: where its labels end up after an update, and what the other
// pieces look like while one of them is highlighted.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class FunnelAnimationTests: XCTestCase {

    private typealias Option = [String: Any]

    private func option(_ values: [(String, Double)], _ series: Option = [:], animation: Bool = true) -> Option {
        let base: Option = ["type": "funnel", "data": values.map { ["name": $0.0, "value": $0.1] as Option }]
        return ["animation": animation, "series": [base.merging(series) { $1 }]]
    }

    /// Runs every animation to its end.
    private func settle(_ ec: ECharts) {
        var clips: [Clip] = []
        ec.getRoot().traverse { (element: Element) -> Void in
            clips += element.animators.compactMap { $0.getClip() }
            clips += element.getTextContent()?.animators.compactMap { $0.getClip() } ?? []
        }
        for clip in clips {
            clip.resetForDeterministicSampling()
            if clip.sampleForDeterministicRendering(at: 1e9) { clip.ondestroy() }
        }
    }

    private func pieces(_ ec: ECharts) throws -> [String: Path] {
        let data = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)).getData()
        return try (0..<data.count()).reduce(into: [:]) { $0[data.getName($1)] = try XCTUnwrap(data.getItemGraphicEl($1) as? Path) }
    }

    func testLabelsMoveWithTheirPieces() throws {
        let first = [("a", 60.0), ("b", 40.0), ("c", 20.0)], second = [("c", 50.0), ("k", 20.0)]
        let animated = ECharts(width: 600, height: 400), expected = ECharts(width: 600, height: 400)
        animated.setOption(option(first))
        settle(animated)
        animated.setOption(option(second))
        settle(animated)
        expected.setOption(option(second, animation: false))
        for (name, piece) in try pieces(expected) {
            let label = try XCTUnwrap(piece.getTextContent()?.textStyle)
            let moved = try XCTUnwrap(pieces(animated)[name]?.getTextContent()?.textStyle)
            XCTAssertEqual(try XCTUnwrap(moved.x), try XCTUnwrap(label.x), accuracy: 1e-6, name)
            XCTAssertEqual(try XCTUnwrap(moved.y), try XCTUnwrap(label.y), accuracy: 1e-6, name)
        }
    }

    func testTheOtherPiecesAreFadedAndNotHidden() throws {
        for opacity in [1, 0.5] {
            let ec = ECharts(width: 600, height: 400)
            ec.setOption(option([("a", 60), ("b", 40), ("c", 20)], ["emphasis": ["focus": "self"], "itemStyle": ["opacity": opacity]]))
            settle(ec)
            var payload = Payload(type: "highlight")
            payload.other = ["seriesIndex": 0.0, "dataIndex": 0.0]
            ec.dispatchAction(payload)
            settle(ec)
            let shown = try pieces(ec).mapValues { $0.pathStyle.opacity ?? 1 }
            XCTAssertEqual(try XCTUnwrap(shown["a"]), opacity, accuracy: 1e-6)
            XCTAssertEqual(try XCTUnwrap(shown["b"]), opacity * 0.1, accuracy: 1e-6)
            XCTAssertEqual(try XCTUnwrap(shown["c"]), opacity * 0.1, accuracy: 1e-6)
        }
    }
}
