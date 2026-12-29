// The values that a colour and a dash in the option may have, and what reaches the painted element.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class ItemStyleValueTests: XCTestCase {

    override func setUp() {
        super.setUp()
        installTestPlatform()
    }

    private typealias Option = [String: Any]

    private func chart(_ series: Option, _ more: Option = [:]) throws -> Path {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "animation": false, "xAxis": ["type": "category", "data": ["a", "b"]], "yAxis": Option(), "series": [series]
        ].merging(more) { $1 })
        let data = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)).getData()
        var el = data.getItemGraphicEl(0)
        while let group = el as? Group { el = group.childAt(0) }
        return try XCTUnwrap(el as? Path)
    }

    private func color(_ fill: ZRenderKit.ZRColor?) -> String? {
        guard case .string(let color) = fill else { return nil }
        return color
    }

    func testAColorMayBeAGradientObject() throws {
        let stops = [GradientColorStop(offset: 0, color: "#f00"), GradientColorStop(offset: 1, color: "#00f")]
        let linear = LinearGradient(0, 0, 0, 1, stops)
        for color in [linear, RadialGradient(0.5, 0.5, 0.5, stops), ZRenderKit.ZRColor.linearGradient(linear)] as [Any] {
            for type in ["bar", "pictorialBar", "scatter"] {
                let path = try chart(["type": type, "symbol": "rect", "data": [1.0, 2.0], "itemStyle": ["color": color]])
                let painted: Gradient
                switch path.pathStyle.fill {
                case .linearGradient(let gradient): painted = gradient
                case .radialGradient(let gradient): painted = gradient
                default:
                    XCTFail("\(type) \(String(describing: path.pathStyle.fill))")
                    continue
                }
                XCTAssertEqual(painted.colorStops.map { $0.color }, ["#f00", "#00f"], type)
            }
        }
    }

    func testANullInTheStyleCountsAsNotGiven() throws {
        for type in ["bar", "pictorialBar", "scatter", "funnel"] {
            let item: Option = ["value": 1.0, "itemStyle": ["color": NSNull(), "opacity": NSNull()] as Option]
            let path = try chart([
                "type": type, "symbol": "rect", "data": [item, 2.0], "itemStyle": ["color": "#123456", "opacity": 0.4] as Option
            ])
            XCTAssertEqual(color(path.pathStyle.fill), "#123456", type)
            XCTAssertEqual(path.pathStyle.opacity ?? .nan, 0.4, type)
        }
    }

    func testAValueWithoutAColorInTheVisualMapIsNotFilledWithBlack() throws {
        for type in ["bar", "scatter", "pie", "funnel"] {
            let path = try chart(["type": type, "symbol": "rect", "data": [1.0, 2.0]], [
                "visualMap": ["show": false, "min": 0.0, "max": 10.0, "dimension": 7.0, "inRange": ["color": ["#f00", "#00f"]]] as Option
            ])
            XCTAssertFalse(path.hasFill(), "\(type) \(String(describing: path.pathStyle.fill))")
        }
    }

    func testCustomSeriesTakesEveryDash() throws {
        for (dash, expected) in [("dashed", LineDash.dashed), ([4.0, 2.0], .values([4, 2])), ([4, 2], .values([4, 2]))] as [(Any, LineDash)] {
            let path = try chart([
                "type": "custom", "data": [1.0],
                "renderItem": { _, _ in
                    ["type": "rect", "shape": ["x": 0.0, "y": 0.0, "width": 9.0, "height": 9.0, "r": [Double]()] as Option,
                     "style": ["stroke": "#123", "lineDash": dash, "strokeNoScale": true] as Option] as Option
                } as CustomSeriesRenderItem
            ])
            XCTAssertEqual("\(path.pathStyle.lineDash as Any)", "\(Optional(expected) as Any)")
            XCTAssertEqual(path.pathStyle.strokeNoScale, true)
        }
    }

    #if canImport(CoreGraphics)
    func testThePictureOfAPatternMayBeAnImage() throws {
        let context = try XCTUnwrap(CGContext(
            data: nil, width: 2, height: 2, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        let image = try XCTUnwrap(context.makeImage())
        for value in [image, ImageSource.image(image)] as [Any] {
            let path = try chart(["type": "bar", "data": [1.0, 2.0], "itemStyle": [
                "color": ["image": value, "repeat": "repeat-x"] as Option
            ] as Option])
            guard case .pattern(let pattern) = path.pathStyle.fill, case .image(let painted) = pattern.image else {
                XCTFail("\(String(describing: path.pathStyle.fill))")
                continue
            }
            XCTAssertTrue(painted as AnyObject === image)
            XCTAssertEqual(pattern.repeat, .repeatX)
        }
    }
    #endif
}
