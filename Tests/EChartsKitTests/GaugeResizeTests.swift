// A gauge keeps its pointer and progress arc from one update to the next. They must still follow the size
// of the container, the options and the order of the values, as the new elements of upstream do.
import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class GaugeResizeTests: XCTestCase {

    private func option(_ series: [String: Any] = [:], values: [Double] = [40]) -> [String: Any] {
        let base: [String: Any] = [
            "type": "gauge", "progress": ["show": true], "anchor": ["show": true],
            "data": values.map { ["value": $0] }
        ]
        return ["animation": false, "series": [base.merging(series) { $1 }]]
    }

    private func gauge(_ ec: ECharts) throws -> (pointer: Path, progress: [Path], anchor: Path?) {
        let data = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)).getData()
        let pointer = try XCTUnwrap(data.getItemGraphicEl(0) as? Path)
        let group = try XCTUnwrap(pointer.parent as? Group)
        let paths = group.children().compactMap { $0 as? Path }
        return (pointer, paths.filter { $0.shape is SectorShape || $0.shape is SausageShape }, paths.first { $0 is SymbolPath })
    }

    /// The transformed rectangles of everything that is painted, in paint order.
    private func scene(_ view: EChartsView) -> [String] {
        view.zr.storage.getDisplayList(true).map { el in
            let rect = el.getBoundingRect()!.clone()
            if let m = el.getComputedTransform() { rect.applyTransform(m) }
            return "\(type(of: el)) " + [rect.x, rect.y, rect.width, rect.height].map { String(format: "%.2f", $0) }.joined(separator: " ")
        }
    }

    private func chart(_ width: Double, _ height: Double) -> EChartsView { EChartsView(width: width, height: height) }

    func testAResizedGaugeEqualsAGaugeCreatedAtThatSize() {
        for series in [[:], ["pointer": ["icon": "path://M0 0L10 0L5 40Z"], "progress": ["show": true, "roundCap": true]]] as [[String: Any]] {
            let created = chart(400, 300), resized = chart(900, 500)
            created.setOption(option(series, values: [40, 70]))
            resized.setOption(option(series, values: [40, 70]))
            resized.resize(width: 400, height: 300)
            XCTAssertEqual(scene(resized), scene(created))
        }
    }

    func testANewValueKeepsTheElementsAndANewOptionReplacesThem() throws {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(option())
        let first = try gauge(ec)
        ec.setOption(option(values: [80]))
        let second = try gauge(ec)
        XCTAssertTrue(second.pointer === first.pointer)
        XCTAssertTrue(second.progress.first === first.progress.first)

        ec.setOption(option(["pointer": ["length": "20%"], "radius": "50%"], values: [80]))
        let third = try gauge(ec)
        XCTAssertEqual((third.pointer.shape as? PointerShape)?.r ?? 0, 15, accuracy: 1e-9)
        XCTAssertEqual((third.progress.first?.shape as? SectorShape)?.r ?? 0, 75, accuracy: 1e-9)
        XCTAssertEqual(third.pointer.rotation, second.pointer.rotation, accuracy: 1e-9)
        XCTAssertEqual(third.progress.count, 1)
    }

    func testTheArcOfTheSmallerValueStaysOnTop() throws {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(option(values: [20, 80]))
        var arcs = try gauge(ec).progress
        XCTAssertGreaterThan(arcs[0].z2, arcs[1].z2)
        ec.setOption(option(values: [90, 30]))
        arcs = try gauge(ec).progress
        XCTAssertLessThan(arcs[0].z2, arcs[1].z2)
    }
}
