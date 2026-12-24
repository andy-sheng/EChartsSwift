import XCTest
@testable import ZRenderKit
@testable import EChartsKit

/// The icons that work as buttons are thin outlines. As upstream (`createIcon`: `rectHover: true`), the whole
/// area of an icon reacts, not only its lines.
final class IconHitAreaTests: XCTestCase {

    /// Every icon in the view of `component` that a pointer finds at its corners, against all of them.
    private func hits(_ option: [String: Any], _ component: String) throws -> (found: Int, all: Int) {
        let view = EChartsView(width: 600, height: 400, useCoarsePointer: false)
        view.setOption(option.merging(["animation": false]) { $1 })
        let model = try XCTUnwrap(view.ec.getModel()?.getComponent(component))
        let group = try XCTUnwrap(view.ec.api.getViewOfComponentModel(model)).group
        var found = 0, all = 0
        for case let icon as SVGPath in view.zr.storage.getDisplayList(true) where !icon.silent {
            var parent: Transformable? = icon.parent
            while let p = parent, p !== group { parent = p.parent }
            guard parent != nil, let rect = icon.getBoundingRect() else { continue }
            all += 1
            let inset = 1.0
            let corners = [(rect.x + inset, rect.y + inset), (rect.x + rect.width - inset, rect.y + inset),
                           (rect.x + inset, rect.y + rect.height - inset)]
            if corners.allSatisfy({ x, y in
                let p = icon.transformCoordToGlobal(x, y)
                return view.zr.handler.findHover(p[0], p[1], nil).target === icon
            }) { found += 1 }
        }
        return (found, all)
    }

    func testToolbox() throws {
        let (found, all) = try hits(["toolbox": ["itemSize": 30, "itemGap": 20, "feature": [
            "saveAsImage": [String: Any](), "restore": [String: Any](), "dataView": [String: Any]()
        ]]], "toolbox")
        XCTAssertEqual(all, 3)
        XCTAssertEqual(found, all)
    }

    func testLegendPager() throws {
        let names = (0..<40).map { "a long series name \($0)" }
        let (found, all) = try hits([
            "legend": ["type": "scroll", "pageIconSize": 25],
            "series": names.map { ["type": "pie", "name": $0, "data": [["name": $0, "value": 1]]] }
        ], "legend")
        XCTAssertEqual(all, 2)
        XCTAssertEqual(found, all)
    }

    func testTimeline() throws {
        let (found, all) = try hits([
            "baseOption": ["timeline": [
                "axisType": "category", "data": ["a", "b", "c"],
                "controlStyle": ["itemSize": 30, "itemGap": 20]
            ], "series": [["type": "pie"]]],
            "options": [[String: Any](), [String: Any](), [String: Any]()]
        ], "timeline")
        XCTAssertEqual(all, 3, "play, previous, next")
        XCTAssertEqual(found, all)
    }
}
