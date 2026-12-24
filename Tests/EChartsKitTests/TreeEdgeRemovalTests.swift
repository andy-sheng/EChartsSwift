import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// The edges of a tree leave the canvas together with their nodes, with and without animation.
final class TreeEdgeRemovalTests: XCTestCase {
    private func option(_ names: [String], edgeShape: String = "curve") -> [String: Any] {
        let children = names.map { name in
            ["name": name, "children": [["name": "x" + name], ["name": "y" + name]]] as [String: Any]
        }
        return ["animation": false, "series": [[
            "type": "tree", "id": "t", "edgeShape": edgeShape, "initialTreeDepth": -1,
            "data": [["name": "root", "children": children] as [String: Any]]
        ] as [String: Any]]]
    }

    private func edges(_ ec: ECharts) -> (curves: Int, forks: Int) {
        let list = ec.getStorage().getDisplayList(true).filter { !$0.ignore && !$0.invisible }
        return (list.filter { $0 is BezierCurve }.count, list.filter { $0 is TreePath }.count)
    }

    func testCollapseAndExpandWithoutAnimation() {
        for edgeShape in ["curve", "polyline"] {
            let ec = ECharts(width: 500, height: 320)
            ec.setOption(option(["A", "B", "C"], edgeShape: edgeShape))
            let data = ec.getModel()!.getSeriesByIndex(0)!.getData()
            let expanded = edges(ec)
            XCTAssertEqual(expanded.curves + expanded.forks, edgeShape == "curve" ? 9 : 4)
            var payload = Payload(type: "treeExpandAndCollapse")
            payload.other = ["seriesId": "t", "dataIndex": (0..<data.count()).first { data.getName($0) == "A" }!]
            for _ in 0..<3 {
                ec.dispatchAction(payload)
                let collapsed = edges(ec)
                XCTAssertEqual(collapsed.curves + collapsed.forks, edgeShape == "curve" ? 7 : 3, edgeShape)
                ec.dispatchAction(payload)
                XCTAssertTrue(edges(ec) == expanded, edgeShape)
            }
            ec.dispose()
        }
    }

    func testRemovedNodesTakeTheirEdgesWithThem() {
        let ec = ECharts(width: 500, height: 320)
        ec.setOption(option(["A", "B", "C"]))
        ec.setOption(option(["A", "B"]))
        XCTAssertEqual(edges(ec).curves, 6)
        ec.dispose()
    }

    func testChangeOfTheEdgeShape() {
        let ec = ECharts(width: 500, height: 320)
        ec.setOption(option(["A", "B", "C"]))
        ec.setOption(option(["A", "B", "C"], edgeShape: "polyline"))
        XCTAssertTrue(edges(ec) == (0, 4))
        ec.setOption(option(["A", "B", "C"]))
        XCTAssertTrue(edges(ec) == (9, 0))
        ec.dispose()
    }
}
