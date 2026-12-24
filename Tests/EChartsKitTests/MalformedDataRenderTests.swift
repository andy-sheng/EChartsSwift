// Missing data and malformed paths or colours leave a chart incomplete, as on the web, but never stop the app.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

#if canImport(QuartzCore) && canImport(CoreGraphics)
import NativePainter
import CoreGraphics

final class MalformedDataRenderTests: XCTestCase {

    func testAreaLineWithOnlyMissingValuesIsPainted() {
        for step in [false, true] {
            let ec = render([
                "xAxis": ["type": "category", "data": ["a", "b"]],
                "yAxis": ["type": "value"],
                "series": [[
                    "type": "line", "data": [nil, nil] as [Double?], "areaStyle": [String: Any](), "step": step
                ] as [String: Any]]
            ])
            let areas = paths(ec, ECPolygon.self)
            XCTAssertEqual(areas.count, 1)
            // The pointer asks for the outline of the area too.
            for area in areas { XCTAssertFalse(area.contain(100, 100)) }
        }
    }

    func testMinifiedPathSymbolIsPainted() throws {
        // The arc flags are written without separators, as SVG minifiers do.
        let ec = render(scatter(symbol: "path://M0 16a16 16 0 0132 0 16 16 0 01-32 0z", color: "#5470c6"))
        let symbol = try XCTUnwrap(paths(ec, SVGPath.self).first)
        let rect = try XCTUnwrap(symbol.getBoundingRect())
        XCTAssertEqual(rect.width / rect.height, 1, accuracy: 1e-6)
        XCTAssertTrue(symbol.contain(200, 150))
    }

    func testTruncatedPathSymbolIsSkipped() {
        for path in ["M10,20 L30", "z", "M0 0 C1 2 3", "M0 0 A1"] {
            _ = render(scatter(symbol: "path://" + path, color: "#5470c6"))
        }
    }

    func testHoverOverAnItemWhoseColourIsNotANumber() throws {
        let ec = render(scatter(symbol: "circle", color: "rgba(a,b,c,1)"))
        let symbol = try XCTUnwrap(paths(ec, Path.self).first { $0.contain(200, 150) })
        symbol.useState("emphasis", false, true)
        XCTAssertNotNil(image(ec))
        symbol.clearStates(true)
        XCTAssertNotNil(image(ec))
    }

    private func scatter(symbol: String, color: String) -> [String: Any] {
        [
            "grid": ["left": 0.0, "top": 0.0, "right": 0.0, "bottom": 0.0],
            "xAxis": ["type": "value", "min": 0.0, "max": 2.0, "show": false],
            "yAxis": ["type": "value", "min": 0.0, "max": 2.0, "show": false],
            "series": [[
                "type": "scatter", "data": [[1.0, 1.0]], "symbol": symbol, "symbolSize": 40.0,
                "itemStyle": ["color": color]
            ] as [String: Any]]
        ]
    }

    private func render(_ option: [String: Any]) -> ECharts {
        let ec = ECharts(width: 400, height: 300)
        var option = option
        option["animation"] = false
        ec.setOption(option)
        XCTAssertNotNil(image(ec))
        return ec
    }

    private func image(_ ec: ECharts) -> CGImage? {
        renderToImage(group: ec.getRoot(), size: CGSize(width: 400, height: 300))
    }

    private func paths<T: Path>(_ ec: ECharts, _ type: T.Type) -> [T] {
        var found: [T] = []
        _ = ec.getRoot().traverse { el in
            if let path = el as? T { found.append(path) }
            return false
        }
        return found
    }
}
#endif
