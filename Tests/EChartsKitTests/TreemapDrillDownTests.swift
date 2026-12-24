import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// A drill down reuses the elements of nodes that change between leaf and parent.
final class TreemapDrillDownTests: XCTestCase {
    private func finishAnimations(_ ec: ECharts) {
        for view in ec.testChartViews {
            var clips: [Clip] = []
            _ = view.group.traverse { element in
                clips += element.animators.compactMap { $0.getClip() }
                return false
            }
            for clip in clips {
                _ = clip.step(0, 0)
                if clip.step(10_000, 10_000) { clip.ondestroy() }
            }
        }
    }

    private func drilledDown() -> (ECharts, TreemapSeriesModel) {
        let ec = ECharts(width: 600, height: 400)
        ec.setOption(["series": [[
            "type": "treemap", "id": "t", "leafDepth": 1, "itemStyle": ["borderRadius": 12],
            "data": [
                ["name": "A", "value": 60, "children": [["name": "A1", "value": 30], ["name": "A2", "value": 30]]] as [String: Any],
                ["name": "B", "value": 40, "children": [["name": "B1", "value": 20], ["name": "B2", "value": 20]]] as [String: Any]
            ]
        ] as [String: Any]]])
        finishAnimations(ec)
        let series = ec.getModel()!.getSeriesByIndex(0) as! TreemapSeriesModel
        var payload = Payload(type: "treemapRootToNode")
        payload.other = ["seriesId": "t", "targetNode": series.getData().tree!.root.children[0]]
        ec.dispatchAction(payload)
        finishAnimations(ec)
        return (ec, series)
    }

    /// The painted tiles by the name of their node.
    private func tiles(_ ec: ECharts, _ series: TreemapSeriesModel) -> [String: [Rect]] {
        var result: [String: [Rect]] = [:]
        for case let rect as Rect in ec.getStorage().getDisplayList(true) where !rect.invisible {
            guard let index = innerStore.getECData(rect).dataIndex else { continue }
            result[series.getData().getName(Int(index)), default: []].append(rect)
        }
        return result
    }

    func testNewTilesKeepTheirBorderRadius() {
        let (ec, series) = drilledDown()
        let tiles = tiles(ec, series)
        for name in ["A1", "A2"] {
            XCTAssertFalse((tiles[name] ?? []).isEmpty, name)
            for tile in tiles[name] ?? [] {
                let shape = tile.shape as! RectShape
                XCTAssertGreaterThan(shape.width, 10, name)
                XCTAssertNotNil(shape.r, name)
            }
        }
        ec.dispose()
    }

    func testHoverHighlightsOnlyOneTile() {
        let (ec, series) = drilledDown()
        let parent = series.getData().tree!.root.children[0]
        // The background is the graphic element of a parent node, its group holds the other tiles.
        let background = series.getData().getItemGraphicEl(parent.dataIndex)
        XCTAssertTrue(states.isHighDownDispatcher(background))
        XCTAssertFalse(states.isHighDownDispatcher(background?.parent as? Element))
        for tile in (tiles(ec, series)["A1"] ?? []) + (tiles(ec, series)["A2"] ?? []) {
            XCTAssertFalse(states.isHighDownDispatcher(tile), "The group of a leaf is the dispatcher, not its rect.")
            XCTAssertTrue(states.isHighDownDispatcher(tile.parent as? Element))
        }
        ec.dispose()
    }
}
