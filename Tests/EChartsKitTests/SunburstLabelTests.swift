// Verifies SunburstPiece routes its sector labels through the shared label core
// (`labelStyle.setLabelStyle`) instead of the former hand-rolled normal-only text style.
//
// After render, each drawn sector's attached label (its ZRText textContent) must carry:
//   - style.text == the node's default label (the datum name — upstream `text || node.name`), and
//   - no forced sector-color fill when label.color is unspecified (upstream attached-text behavior),
//   - the host `textConfig.inside == true` reflecting the default 'inside' label position.
import XCTest
import ZRenderKit
@testable import EChartsKit

final class SunburstLabelTests: XCTestCase {

    private func option() -> [String: Any] {
        [
            "animation": false,
            "series": [["type": "sunburst", "radius": ["0%", "90%"],
                        "data": [
                            ["name": "Grandpa", "children": [
                                ["name": "Uncle Leo", "value": 15.0, "children": [
                                    ["name": "Cousin Jack", "value": 2.0],
                                    ["name": "Cousin Mary", "value": 5.0]
                                ]],
                                ["name": "Father", "value": 10.0, "children": [
                                    ["name": "Me", "value": 5.0],
                                    ["name": "Brother Peter", "value": 1.0]
                                ]]
                            ]],
                            ["name": "Nancy", "children": [
                                ["name": "Uncle Nike", "value": 10.0, "children": [
                                    ["name": "Cousin Betty", "value": 1.0],
                                    ["name": "Cousin Jenny", "value": 2.0]
                                ]]
                            ]]
                        ]] as [String: Any]]
        ]
    }

    func test_sector_labels_go_through_shared_label_core() {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(option())

        var labelTexts: [String] = []
        var piecesWithLabel = 0
        var piecesWithForcedFill = 0
        var piecesInside = 0

        _ = ec.getRoot().traverse { el in
            guard let piece = el as? SunburstPiece, piece.node != nil,
                  let label = piece.getTextContent() else { return false }
            // Only count nodes that actually draw a label (the virtualRoot / value-0 nodes bail).
            guard let text = label.textStyle?.text, !text.isEmpty else { return false }

            piecesWithLabel += 1
            labelTexts.append(text)

            if label.textStyle?.fill != nil { piecesWithForcedFill += 1 }

            // Default sunburst label position is 'inside' → host textConfig.inside == true.
            if piece.textConfig?.inside == true { piecesInside += 1 }
            return false
        }

        XCTAssertGreaterThan(piecesWithLabel, 0, "at least one sunburst sector must carry a label")

        // Text == default label (the node name), for named leaf/branch nodes.
        for expected in ["Uncle Leo", "Father", "Nancy", "Cousin Jack", "Me"] {
            XCTAssertTrue(labelTexts.contains(expected),
                          "expected a sector label with text == \(expected); got \(labelTexts)")
        }

        // Default labels use the global text color. Only an explicit label.color='inherit' should
        // receive the sector fill; forcing it here makes labels blend into their sectors.
        XCTAssertEqual(piecesWithForcedFill, 0,
                       "unspecified sunburst label color must not inherit the sector fill")
        XCTAssertEqual(piecesInside, piecesWithLabel,
                       "every sector's textConfig.inside must reflect the default 'inside' label position")
    }

    /// The labels are fading in when another branch gets the focus. The values are those of echarts.js.
    func test_labels_that_fade_in_end_blurred() {
        let chart = EChartsView(width: 400, height: 400)
        chart.setOption([
            "animationDuration": 1000.0, "stateAnimation": ["duration": 300.0],
            "series": [[
                "type": "sunburst", "emphasis": ["focus": "ancestor"],
                "data": [
                    ["name": "A", "value": 3.0, "children": [["name": "A1", "value": 1.0], ["name": "A2", "value": 2.0]]] as [String: Any],
                    ["name": "B", "value": 2.0, "children": [["name": "B1", "value": 2.0]]] as [String: Any]
                ]
            ] as [String: Any]]
        ])
        func elements() -> [Element] {
            var result: [Element] = []
            for root in chart.zr.storage.getRoots() {
                _ = (root as? Group)?.traverse { child in
                    result.append(child)
                    if let label = child.getTextContent() { result.append(label) }
                    return false
                }
            }
            return result
        }
        let start = getTime()
        func animate(to time: Double) {
            for animator in elements().flatMap({ $0.animators }) {
                if let clip = animator.getClip(), clip.step(start + time, 0) { clip.ondestroy() }
            }
        }
        func opacities() -> [String: Double] {
            var result: [String: Double] = [:]
            for case let label as ZRText in elements() {
                if let text = label.textStyle.text, !text.isEmpty { result[text] = label.textStyle.opacity ?? 1 }
            }
            return result
        }
        animate(to: 0)
        animate(to: 100)
        XCTAssertTrue(opacities().allSatisfy { $0.value < 1 }, "\(opacities())")

        var payload = Payload(type: "sunburstHighlight")
        payload.other = ["seriesIndex": 0.0, "targetNodeId": "A"]
        chart.dispatchAction(payload)
        for time in stride(from: 100.0, through: 2000, by: 100) { animate(to: time) }
        XCTAssertEqual(opacities(), ["A": 1, "A1": 0.1, "A2": 0.1, "B": 0.1, "B1": 0.1])
        chart.dispose()
    }
}
