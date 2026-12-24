// Bars on a polar system: the background of every bar, and bars that are longer than the axis.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class BarPolarBackgroundTests: XCTestCase {

    private typealias Option = [String: Any]

    private func option(_ data: [Any?], radial: Bool, extra: Option = [:]) -> Option {
        var series: Option = ["type": "bar", "coordinateSystem": "polar", "data": data.map { $0 ?? NSNull() as Any }]
        series.merge(extra) { $1 }
        let category: Option = ["type": "category", "data": ["a", "b", "c"]]
        let value: Option = ["min": 0.0, "max": 10.0]
        return ["animation": false, "polar": ["radius": [20.0, 100.0]] as Option,
                "angleAxis": radial ? category : value, "radiusAxis": radial ? value : category, "series": [series]]
    }

    private func sectors(_ ec: ECharts) -> (backgrounds: [Sector], bars: [Sector]) {
        let all = ec.storage.getDisplayList(true, true).compactMap { $0 as? Sector }
        return (all.filter { $0.silent && $0.name != "item" }, all.filter { $0.name == "item" })
    }

    func testBackgroundCoversTheWholeAxis() throws {
        let background: Option = ["showBackground": true, "backgroundStyle": ["color": "#abcdef", "borderRadius": 3.0]]
        for radial in [true, false] {
            let ec = ECharts(width: 400, height: 300)
            // The bar without a value has a background as well.
            ec.setOption(option([5.0, nil, 10.0], radial: radial, extra: background))
            var (backgrounds, bars) = sectors(ec)
            XCTAssertEqual(backgrounds.count, 3)
            XCTAssertEqual(bars.count, 2)
            for (i, el) in backgrounds.enumerated() {
                let shape = try XCTUnwrap(el.shape as? SectorShape), style = try XCTUnwrap(el.pathStyle)
                guard case .string("#abcdef")? = style.fill, case .number(3) = shape.cornerRadius else { return XCTFail("\(style)") }
                if radial {
                    XCTAssertEqual([shape.r0, shape.r], [20, 100])
                } else {
                    XCTAssertEqual([shape.startAngle, shape.endAngle], [0, Double.pi * 2])
                }
                guard i != 1 else { continue }
                let bar = try XCTUnwrap(bars[i == 0 ? 0 : 1].shape as? SectorShape)
                if radial {
                    XCTAssertEqual([shape.startAngle, shape.endAngle], [bar.startAngle, bar.endAngle])
                } else {
                    XCTAssertEqual([shape.r0, shape.r], [bar.r0, bar.r])
                }
            }

            // An update keeps the elements, and without the option they go.
            ec.setOption(option([7.0, 8.0, 9.0], radial: radial, extra: background))
            let updated = sectors(ec)
            XCTAssertEqual(updated.backgrounds.map(ObjectIdentifier.init), backgrounds.map(ObjectIdentifier.init))
            XCTAssertEqual(updated.bars.count, 3)
            ec.setOption(option([7.0, 8.0, 9.0], radial: radial, extra: ["showBackground": false]))
            (backgrounds, bars) = sectors(ec)
            XCTAssertEqual([backgrounds.count, bars.count], [0, 3])
        }
    }

    func testBarLongerThanTheAxisIsClipped() throws {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(option([5.0, 15.0, -5.0], radial: true))
        let bars = sectors(ec).bars.compactMap { $0.shape as? SectorShape }
        XCTAssertEqual(bars.map(\.r), [60, 100, 20])

        ec.setOption(option([5.0, 15.0, -5.0], radial: true, extra: ["clip": false]), notMerge: true)
        XCTAssertEqual(sectors(ec).bars.compactMap { ($0.shape as? SectorShape)?.r }, [60, 140, -20])
    }
}
