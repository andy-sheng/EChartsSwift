// Style transitions of a custom series: every key of a path or text style takes part, not only the keys that all
// elements share.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class CustomStyleTransitionTests: XCTestCase {

    private typealias Option = [String: Any]

    private func render(_ ec: ECharts, _ element: @escaping (Double) -> Option, _ value: Double) throws -> Displayable {
        let renderItem: CustomSeriesRenderItem = { _, api in element((api.value(0.0, nil) as? Double) ?? 0) }
        ec.setOption([
            "animationDuration": 0.0, "animationDurationUpdate": 1000.0, "animationEasingUpdate": "linear",
            "xAxis": Option(), "yAxis": Option(), "series": [["type": "custom", "renderItem": renderItem, "data": [value]] as Option]
        ])
        return try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(0) as? Displayable)
    }

    private func sample(_ el: Displayable, at time: Double) {
        for clip in el.animators.compactMap({ $0.getClip() }) {
            clip.resetForDeterministicSampling()
            _ = clip.sampleForDeterministicRendering(at: 0)
            _ = clip.sampleForDeterministicRendering(at: time)
        }
    }

    private func rect(_ value: Double, _ transition: Option, during: Any? = nil) -> Option {
        var style: Option = ["fill": value == 1 ? "rgb(0,0,0)" : "rgb(200,100,0)", "stroke": "#000", "lineWidth": value * 2, "opacity": value / 3]
        style["transition"] = transition["style"]
        var option: Option = ["type": "rect", "shape": ["width": 9.0, "height": 9.0], "style": style, "transition": transition["root"] ?? "all"]
        option["during"] = during
        return option
    }

    func testEveryStyleKeyOfAPathTakesPart() throws {
        for transition in [["root": "all"], ["root": "style"], ["style": "all"], ["style": ["fill", "lineWidth", "opacity"]]] as [Option] {
            let ec = ECharts(width: 400, height: 300)
            _ = try render(ec, { self.rect($0, transition) }, 1)
            let path = try XCTUnwrap(render(ec, { self.rect($0, transition) }, 3) as? Path)
            sample(path, at: 500)
            XCTAssertEqual(try XCTUnwrap(path.pathStyle.lineWidth), 4, accuracy: 1e-6, "\(transition)")
            XCTAssertEqual(try XCTUnwrap(path.pathStyle.opacity), 2.0 / 3, accuracy: 1e-6, "\(transition)")
            guard case .string(let color)? = path.pathStyle.fill else { return XCTFail("\(transition)") }
            XCTAssertEqual(color, "rgba(100,50,0,1)", "\(transition)")
            sample(path, at: 1000)
            XCTAssertEqual(try XCTUnwrap(path.pathStyle.lineWidth), 6, accuracy: 1e-6, "\(transition)")
        }
    }

    func testDuringReadsAndWritesEveryStyleKey() throws {
        var read: [Double?] = []
        let during: (TransitionDuringAPI) -> Void = { api in
            read.append(api.getStyle("lineWidth") as? Double)
            _ = api.setStyle("lineDashOffset", 7.0)
        }
        let ec = ECharts(width: 400, height: 300)
        _ = try render(ec, { self.rect($0, ["root": "all"], during: during) }, 1)
        let path = try XCTUnwrap(render(ec, { self.rect($0, ["root": "all"], during: during) }, 3) as? Path)
        read = []
        sample(path, at: 500)
        XCTAssertEqual(try XCTUnwrap(XCTUnwrap(read.last)), 4, accuracy: 1e-6)
        XCTAssertEqual(path.pathStyle.lineDashOffset, 7)
    }

    /// The style of the last update is replaced, not merged.
    func testAStyleThatIsNoLongerGivenIsGone() throws {
        let element: (Double) -> Option = { value in
            let full: Option = ["fill": "#111", "stroke": "#222", "lineDash": [4.0], "opacity": 0.5]
            let style: Option = value == 1 ? full : ["fill": "#333"]
            return ["type": "rect", "shape": ["width": 9.0, "height": 9.0], "style": style]
        }
        let ec = ECharts(width: 400, height: 300)
        _ = try render(ec, element, 1)
        let style = try XCTUnwrap(render(ec, element, 3) as? Path).pathStyle!
        XCTAssertNil(style.stroke)
        XCTAssertNil(style.lineDash)
        XCTAssertEqual(style.opacity, 1)
    }
}
