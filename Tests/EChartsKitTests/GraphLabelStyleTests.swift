// Graph node labels route through the shared label core (labelStyle.setLabelStyle), so the label is
// attached as the node symbol's textContent, its text runs through the series label FORMATTER, and the
// textConfig position reflects the label model. Faithful to Symbol.ts._updateLabel (useNameLabel off →
// getDefaultLabel), which the old hand-rolled ZRText block did NOT do (it ignored the formatter).
import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class GraphLabelStyleTests: XCTestCase {
    private func firstNode(_ el: Element) -> Path? {
        if let p = el as? Path, p.name == "item" { return p }
        if let g = el as? Group { for c in g.children() { if let h = firstNode(c) { return h } } }
        return nil
    }

    private func option(showLabel: Bool, formatter: String?) -> [String: Any] {
        var label: [String: Any] = ["show": showLabel]
        if let f = formatter { label["formatter"] = f }
        return [
            "animation": false,
            "series": [[
                "type": "graph", "layout": "none",
                "label": label,
                "data": [["name": "n1", "x": 100.0, "y": 100.0], ["name": "n2", "x": 200.0, "y": 200.0]],
                "links": [["source": "n1", "target": "n2"]]
            ]]
        ]
    }

    // The label text is produced by the series formatter ('node-{b}' → 'node-<name>'), which only the
    // shared core applies — the old inline block used the raw name and would fail this assertion.
    func test_node_label_uses_formatter_via_setLabelStyle() {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(option(showLabel: true, formatter: "node-{b}"))
        guard let node = firstNode(ec.getRoot()) else { return XCTFail("no graph node (name==\"item\")") }
        guard let label = node.getTextContent() else {
            return XCTFail("node should have an attached label textContent when label.show==true")
        }
        XCTAssertEqual(label.textStyle?.text, "node-n1", "label text should run through the series formatter")
        // No explicit position → createTextConfig defaults the normal-state label position to 'inside'.
        XCTAssertEqual(node.textConfig?.position as? String, "inside",
                       "textConfig.position should reflect the (defaulted) label model position")
    }

    // Default label (no formatter) resolves to the node's name via getDefaultLabel.
    func test_node_label_default_text_is_name() {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(option(showLabel: true, formatter: nil))
        guard let node = firstNode(ec.getRoot()) else { return XCTFail("no graph node") }
        // graph label default formatter is '{b}', so text is the name.
        XCTAssertEqual(node.getTextContent()?.textStyle?.text, "n1")
    }

    // The node symbol path carries z2:100 (Symbol._createSymbol's retrieve2(z2, 100)); its label defaults
    // to z2:0, so WITHOUT the doUpdateZ lift it sorts BEHIND the opaque node and is invisible (the bug).
    // ECharts.updateZ lifts the graph node label to z2 = subtreeMaxZ2 + 2, so it paints over the node
    // — matching real echarts (whose default 'inside' node labels render on top of the node symbol).
    func test_node_label_z2_lifted_above_symbol() {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(option(showLabel: true, formatter: nil))
        guard let node = firstNode(ec.getRoot()) else { return XCTFail("no graph node") }
        XCTAssertEqual(node.z2, 100, "graph node symbol path z2 is retrieve2(z2, 100)")
        guard let label = node.getTextContent() else { return XCTFail("no node label") }
        XCTAssertGreaterThan(label.z2, node.z2,
                             "node label must sort ABOVE its symbol so it is not hidden behind the node")
        XCTAssertEqual(label.z2, node.z2 + 2, "doUpdateZ lifts the label to subtreeMaxZ2 + 2")
    }

    // label.show:false → setLabelStyle hides the label (no visible textContent).
    func test_node_label_hidden_when_show_false() {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(option(showLabel: false, formatter: nil))
        guard let node = firstNode(ec.getRoot()) else { return XCTFail("no graph node") }
        // Either no textContent is created, or it is ignored.
        if let label = node.getTextContent() {
            XCTAssertTrue(label.ignore, "label textContent should be ignored when label.show==false")
        }
    }

    // The values are those of echarts.js.
    func test_edge_label_fades_in_the_blur_state() {
        let cases: [([String: Any], [String: Double], [String: Double])] = [
            ([:], ["b": 1, "c": 0.1, "d": 0.1, "a > b": 0.5, "c > d": 0.05, "a": 1], ["a > b": 0.5, "c > d": 0.5]),
            (["blur": ["edgeLabel": ["opacity": 0.4], "label": ["opacity": 0.7]]],
             ["b": 1, "c": 0.7, "d": 0.7, "a > b": 0.5, "c > d": 0.4, "a": 1], ["a > b": 0.5, "c > d": 0.5]),
            (["edgeLabel": ["show": true, "opacity": 0.8, "formatter": "{b}"] as [String: Any]],
             ["b": 1, "c": 0.1, "d": 0.1, "a > b": 0.8, "c > d": 0.08, "a": 1], ["a > b": 0.8, "c > d": 0.8])
        ]
        for (extra, blurred, normal) in cases {
            let chart = EChartsView(width: 400, height: 300)
            let series: [String: Any] = [
                "type": "graph", "layout": "none", "emphasis": ["focus": "adjacency"],
                "label": ["show": true], "edgeLabel": ["show": true, "formatter": "{b}"] as [String: Any],
                "data": [
                    ["name": "a", "x": 0.0, "y": 0.0], ["name": "b", "x": 100.0, "y": 50.0],
                    ["name": "c", "x": 50.0, "y": 100.0], ["name": "d", "x": 10.0, "y": 100.0]
                ] as [[String: Any]],
                "links": [["source": "a", "target": "b"], ["source": "c", "target": "d"]]
            ]
            chart.setOption([
                "animation": false, "stateAnimation": ["duration": 0.0],
                "series": [series.merging(extra) { $1 }]
            ])
            func opacities() -> [String: Double] {
                var result: [String: Double] = [:]
                for case let text as TSpan in chart.zr.storage.getDisplayList(true) {
                    result[text.tspanStyle.text ?? ""] = text.tspanStyle.opacity ?? 1
                }
                return result
            }
            func dispatch(_ type: String) {
                var payload = Payload(type: type)
                payload.other = ["seriesIndex": 0.0, "dataIndex": 0.0]
                chart.dispatchAction(payload)
            }
            func check(_ expected: [String: Double], _ message: String) {
                let actual = opacities()
                for (text, opacity) in expected {
                    XCTAssertEqual(actual[text] ?? -1, opacity, accuracy: 1e-9, "\(message) \(text) \(extra)")
                }
            }
            check(normal, "at first")
            dispatch("highlight")
            check(blurred, "blurred")
            dispatch("downplay")
            check(normal, "again")
            chart.dispose()
        }
    }

    func test_node_label_enter_fade_uses_its_data_index_delay() {
        let delay: AnimationDelayCallback = { idx, _ in idx * 1_000 }
        let ec = ECharts(width: 400, height: 400)
        ec.setOption([
            "animation": true,
            "animationDuration": 1_000.0,
            "series": [[
                "type": "graph", "layout": "none",
                "animationDelay": delay,
                "label": ["show": true],
                "data": [
                    ["name": "n0", "x": 100.0, "y": 100.0],
                    ["name": "n1", "x": 200.0, "y": 200.0],
                    ["name": "n2", "x": 300.0, "y": 300.0]
                ]
            ]]
        ])

        var labelsByIndex: [Int: ZRText] = [:]
        _ = ec.getRoot().traverse { el in
            if let label = el.getTextContent(), let idx = innerStore.getECData(el).dataIndex {
                labelsByIndex[Int(idx)] = label
            }
            return false
        }
        XCTAssertEqual(Set(labelsByIndex.keys), Set([0, 1, 2]))

        for label in labelsByIndex.values {
            for animator in label.animators {
                _ = animator.getClip()?.sampleForDeterministicRendering(at: 500)
            }
        }

        XCTAssertGreaterThan(labelsByIndex[0]?.textStyle?.opacity ?? 0, 0,
                             "index 0 label should be fading in at 500ms")
        XCTAssertEqual(labelsByIndex[1]?.textStyle?.opacity ?? -1, 0, accuracy: 1e-9,
                       "index 1 label must wait for its 1000ms delay")
        XCTAssertEqual(labelsByIndex[2]?.textStyle?.opacity ?? -1, 0, accuracy: 1e-9,
                       "index 2 label must wait for its 2000ms delay")
    }
}
