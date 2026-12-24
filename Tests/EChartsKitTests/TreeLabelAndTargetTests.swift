// The default place of tree labels, and which tree an action without a series id is for.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class TreeLabelAndTargetTests: XCTestCase {

    private typealias Option = [String: Any]

    private func trees(_ series: Option...) -> ECharts {
        let ec = ECharts(width: 400, height: 300)
        let data: [Option] = [["name": "root", "children": [["name": "A", "children": [["name": "A1"]]], ["name": "B"]] as [Option]]]
        ec.setOption(["animation": false, "series": series.map {
            ["type": "tree", "data": data].merging($0) { $1 } as Option
        }])
        return ec
    }

    private func labelPositions(_ ec: ECharts) throws -> [Any?] {
        let data = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)).getData()
        // Item 0 is the virtual root, which is not drawn.
        return try (1..<data.count()).map { i in
            try XCTUnwrap(data.getItemGraphicEl(i) as? EChartsKit.Symbol).getSymbolPath()?.textConfig?.position
        }
    }

    /// Upstream only chooses a side for the radial layout.
    func testLabelOfAnOrthogonalTree() throws {
        for orient in ["LR", "RL", "TB", "BT"] {
            let positions = try labelPositions(trees(["orient": orient])).compactMap { $0 as? String }
            XCTAssertTrue(positions.allSatisfy { $0 == "inside" }, "\(orient) \(positions)")
        }
        let given = try labelPositions(trees(["label": ["position": "left"], "leaves": ["label": ["position": "right"]]]))
        XCTAssertEqual(given.map { $0 as? String }, ["left", "left", "right", "right"])
        let radial = try labelPositions(trees(["layout": "radial"])).compactMap { $0 as? String }
        XCTAssertTrue(radial.count == 4 && radial.allSatisfy { $0 == "left" || $0 == "right" }, "\(radial)")
    }

    /// Upstream collapses it, and fails in the layout.
    func testTheVirtualRootCanNotBeCollapsed() throws {
        let ec = trees([:])
        var payload = Payload(type: "treeExpandAndCollapse")
        payload.other = ["seriesIndex": 0.0, "dataIndex": 0.0]
        ec.dispatchAction(payload)
        XCTAssertEqual(try labelPositions(ec).count, 4)
    }

    func testExpandAndCollapseFindsItsSeries() throws {
        let queries: [(Option, [Int])] = [
            (["seriesIndex": 0.0], [3, 4]), (["seriesIndex": 1.0], [4, 3]), (["seriesName": "second"], [4, 3]),
            (["seriesId": "first"], [3, 4]), ([:], [3, 3]), (["seriesIndex": 7.0], [4, 4])
        ]
        for (query, expected) in queries {
            let ec = trees(["id": "first"], ["name": "second"])
            var payload = Payload(type: "treeExpandAndCollapse")
            payload.other = query.merging(["dataIndex": 2.0]) { $1 }
            ec.dispatchAction(payload)
            let shown = try [0.0, 1.0].map { index -> Int in
                let data = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(index)).getData()
                return (0..<data.count()).filter { data.getItemGraphicEl($0) != nil }.count
            }
            // Collapsing `A` hides one of the four nodes.
            XCTAssertEqual(shown, expected, "\(query)")
        }
    }
}
