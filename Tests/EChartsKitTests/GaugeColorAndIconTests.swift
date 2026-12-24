// The parts of a gauge follow the option also on an update, and its colour list and icons take every form that the
// option allows.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class GaugeColorAndIconTests: XCTestCase {

    private typealias Option = [String: Any]

    private func gauge(_ option: Option) -> Option {
        return ["animation": false, "series": [option.merging(["type": "gauge"]) { $1 }]]
    }

    private func render(_ option: Option) -> ECharts {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(gauge(option))
        return ec
    }

    private func all<T: Displayable>(_ ec: ECharts, _ type: T.Type) -> [T] {
        return ec.getStorage().getDisplayList(true).compactMap { $0 as? T }
    }

    private func colors(_ list: [[Any]]) -> Option {
        return ["data": [30.0], "axisLine": ["lineStyle": ["color": list]]]
    }

    func testEmptyColourList() {
        let ec = render(colors([]).merging(["pointer": ["itemStyle": ["color": "auto"]]]) { $1 })
        XCTAssertEqual(all(ec, Sector.self).count, 0)
        XCTAssertEqual(all(ec, PointerPath.self).count, 1)
    }

    func testGradientInTheColourList() throws {
        let gradient = ZRenderKit.LinearGradient(0, 0, 1, 0, [
            GradientColorStop(offset: 0, color: "red"), GradientColorStop(offset: 1, color: "blue")
        ])
        let plain: Option = ["type": "linear", "x": 0.0, "y": 0.0, "x2": 1.0, "y2": 0.0, "colorStops": [
            ["offset": 0.0, "color": "red"], ["offset": 1.0, "color": "blue"]
        ]]
        for color in [gradient, plain] as [Any] {
            let sector = try XCTUnwrap(all(render(colors([[1.0, color]])), Sector.self).first)
            guard case let .linearGradient(fill)? = sector.pathStyle.fill else { return XCTFail("\(color)") }
            XCTAssertEqual(fill.colorStops.map { $0.color }, ["red", "blue"])
        }
    }

    /// The picture is not a `Path`.
    func testImageIcons() {
        let image = "image://data:image/png;base64,iVBORw0KGgo="
        let ec = render([
            "data": [30.0], "pointer": ["icon": image, "itemStyle": ["opacity": 0.5]], "anchor": ["show": true, "icon": image]
        ])
        let images = all(ec, ZRImage.self)
        XCTAssertEqual(images.count, 2)
        XCTAssertEqual(images.filter { $0.imageStyle.opacity == 0.5 }.count, 1)
        XCTAssertEqual(images.filter { $0.imageStyle.image == nil }.count, 0)
    }

    func testEmptyIconKeepsItsColour() throws {
        let pointer = try XCTUnwrap(all(render(["data": [30.0], "pointer": ["icon": "emptyCircle"]]), SymbolPath.self).first)
        guard case let .string(stroke)? = pointer.pathStyle.stroke else { return XCTFail("no stroke") }
        XCTAssertEqual(stroke, "#5070dd")
    }

    func testNoTicksForAWrongSplitNumber() {
        for splitNumber in [Double.nan, -1, 0.5] {
            let lines = all(render(["data": [30.0], "splitNumber": splitNumber, "axisTick": ["show": false]]), Line.self)
            XCTAssertEqual(lines.count, splitNumber == 0.5 ? 1 : 0, "\(splitNumber)")
        }
    }

    func testPointerAndProgressFollowTheOptionOnAnUpdate() throws {
        let progress: Option = ["show": true, "overlap": true, "width": 10.0]
        let ec = render(["data": [30.0], "progress": progress])
        ec.resize(width: 200, height: 300)
        ec.setOption(gauge([
            "pointer": ["length": "50%", "width": 3.0], "progress": progress.merging(["width": 20.0]) { $1 }
        ]))

        let pointers = all(ec, PointerPath.self)
        XCTAssertEqual(pointers.count, 1)
        let pointer = try XCTUnwrap(pointers.first)
        XCTAssertEqual([pointer.x, pointer.y], [100, 150])
        let shape = try XCTUnwrap(pointer.shape as? PointerShape)
        XCTAssertEqual([shape.r, shape.width], [37.5, 3])

        let arcs = all(ec, Sector.self).compactMap { $0.silent ? nil : $0.shape as? SectorShape }
        XCTAssertEqual(arcs.count, 1)
        XCTAssertEqual(arcs.first.map { [$0.cx, $0.cy, $0.r0, $0.r] }, [100, 150, 55, 75])

        ec.setOption(gauge(["pointer": ["show": false], "progress": ["show": false]]))
        XCTAssertEqual(all(ec, PointerPath.self).count, 0)
        XCTAssertEqual(all(ec, Sector.self).filter { !$0.silent }.count, 0)
    }

    func testAxisLabelFormatterCanBeReplaced() {
        let ec = render(["data": [30.0], "axisLabel": ["formatter": { (_: Double) -> String in "a" }]])
        ec.setOption(gauge(["axisLabel": ["formatter": { (_: Double) -> String in "b" }]]))
        let texts = all(ec, TSpan.self).compactMap { $0.tspanStyle.text }
        XCTAssertFalse(texts.contains("a"))
        XCTAssertTrue(texts.contains("b"))
    }
}
