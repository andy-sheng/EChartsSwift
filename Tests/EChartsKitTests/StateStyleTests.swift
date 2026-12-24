// The default emphasis and blur styles are derived from the style the element is painted with.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class StateStyleTests: XCTestCase {

    func testFunnelBlurDimsThePaintedOpacity() {
        for itemOpacity in [1.0, 0.8] {
            let ec = ECharts(width: 400, height: 300)
            ec.setOption([
                "animation": false,
                "series": [[
                    "type": "funnel",
                    "data": [["name": "a", "value": 60], ["name": "b", "value": 40]],
                    "itemStyle": ["opacity": itemOpacity],
                    "emphasis": ["focus": "self"]
                ] as [String: Any]]
            ])
            let pieces = paths(ec, Polygon.self)
            XCTAssertEqual(pieces.count, 2)
            for piece in pieces {
                XCTAssertEqual(piece.pathStyle.opacity, itemOpacity)
                piece.useState("blur", false, true)
                XCTAssertEqual(piece.pathStyle.opacity ?? -1, itemOpacity * 0.1, accuracy: 1e-12)
                piece.clearStates(true)
                XCTAssertEqual(piece.pathStyle.opacity, itemOpacity)
            }
        }
    }

    func testEmphasisLiftsAGradientWithoutChangingTheNormalOne() throws {
        let gradient: [String: Any] = [
            "type": "linear", "x": 0, "y": 0, "x2": 0, "y2": 1,
            "colorStops": [["offset": 0, "color": "#804020"], ["offset": 1, "color": "#204080"]]
        ]
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "animation": false,
            "xAxis": ["type": "category", "data": ["a", "b"]],
            "yAxis": ["type": "value"],
            "series": [["type": "bar", "data": [1.0, 2.0], "itemStyle": ["color": gradient]] as [String: Any]]
        ])
        let bars = paths(ec, Rect.self).filter { gradientColors($0) != nil }
        XCTAssertEqual(bars.count, 2)
        let bar = try XCTUnwrap(bars.first)
        // The values upstream's `liftColor` gives for these stops.
        let lifted = ["rgba(140,70,35,1)", "rgba(35,70,140,1)"]
        for _ in 0..<2 {
            bar.useState("emphasis", false, true)
            XCTAssertEqual(gradientColors(bar), lifted)
            bar.clearStates(true)
            XCTAssertEqual(gradientColors(bar), ["#804020", "#204080"])
        }
    }

    func testRadialGradientLiftKeepsTheGeometry() throws {
        let gradient = RadialGradient(0.1, 0.2, 0.3, [GradientColorStop(offset: 0.5, color: "#804020")], true)
        guard case .radialGradient(let lifted)? = states.liftZRColor(.radialGradient(gradient)) else {
            return XCTFail("a gradient stays a gradient")
        }
        XCTAssertEqual(gradient.colorStops.map { $0.color }, ["#804020"], "the source is not changed")
        XCTAssertEqual([lifted.x, lifted.y, lifted.r], [0.1, 0.2, 0.3])
        XCTAssertTrue(lifted.global)
        XCTAssertEqual(lifted.colorStops.map { $0.offset }, [0.5])
        XCTAssertEqual(lifted.colorStops.map { $0.color }, ["rgba(140,70,35,1)"])
    }

    private func paths<T: Path>(_ ec: ECharts, _ type: T.Type) -> [T] {
        var found: [T] = []
        _ = ec.getRoot().traverse { el in
            if let path = el as? T { found.append(path) }
            return false
        }
        return found
    }

    private func gradientColors(_ path: Path) -> [String]? {
        guard case .linearGradient(let g)? = path.pathStyle.fill else { return nil }
        return g.colorStops.map { $0.color }
    }
}
