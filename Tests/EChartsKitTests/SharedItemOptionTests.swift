// A series without options on its items reads the options once for all items. The elements must be the same as those
// of a series that reads them for every item, which `{value: …}` items force.
import XCTest
@testable import ZRenderKit
@testable import EChartsKit

final class SharedItemOptionTests: XCTestCase {

    private func describe(_ value: Any?) -> String {
        guard let value = value else { return "nil" }
        if let dict = value as? [String: Any] {
            return "{" + dict.keys.sorted().map { "\($0):\(describe(dict[$0]))" }.joined(separator: ",") + "}"
        }
        if let gradient = value as? Gradient {
            return "gradient" + gradient.colorStops.map { "\($0.offset) \($0.color)" }.joined(separator: ",")
        }
        return "\(value)"
    }

    private func describe(_ el: Element) -> String {
        var parts = ["\(Swift.type(of: el))", "ignore=\(el.ignore)", "x=\(el.x) y=\(el.y)"]
        if let path = el as? Path {
            parts.append("shape=\(path.shape!)")
            for key in ["fill", "stroke", "lineWidth", "opacity", "shadowBlur", "shadowColor"] {
                parts.append("\(key)=\(describe(path.pathStyle.animationGet(key)))")
            }
            parts.append("z2=\(path.z2) cursor=\(path.cursor)")
        }
        for name in ["emphasis", "blur", "select"] {
            parts.append("\(name)=\(describe(el.states[name]?.style))")
        }
        let ecData = innerStore.getECData(el)
        parts.append("focus=\(describe(ecData.focus)) blurScope=\(describe(ecData.blurScope))")
        parts.append("dispatcher=\(states.isHighDownDispatcher(el))")
        if let label = el.getTextContent() as? ZRText {
            parts.append("label=\(describe(label.textStyle.text)) ignore=\(label.ignore)")
            for name in ["emphasis", "blur", "select"] {
                parts.append("\(name)Label=\(describe(label.states[name]?.textStyle?.text))"
                    + " ignore=\(describe(label.states[name]?.props["ignore"]))")
            }
        }
        return parts.joined(separator: "\n  ")
    }

    private func items(_ ec: ECharts) throws -> [String] {
        let data = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)).getData()
        return (0..<data.count()).map { data.getItemGraphicEl($0).map { describe($0) } ?? "none" }
    }

    private func chart(_ option: [String: Any], _ series: [String: Any], _ data: [Any]) -> ECharts {
        let ec = ECharts(width: 480, height: 320)
        var option = option
        option["animation"] = false
        option["series"] = [series.merging(["data": data]) { $1 }]
        ec.setOption(option)
        return ec
    }

    private let gradient: [String: Any] = [
        "type": "linear", "x": 0.0, "y": 0.0, "x2": 0.0, "y2": 1.0,
        "colorStops": [["offset": 0.0, "color": "#f00"], ["offset": 1.0, "color": "#00f"]] as [[String: Any]]
    ]

    private func check(
        _ option: [String: Any], _ series: [String: Any], _ data: [Any], ownOption: [String: Any],
        file: StaticString = #filePath, line: UInt = #line
    ) throws {
        let wrapped = data.map { ["value": $0] as [String: Any] }
        let shared = chart(option, series, data)
        let expected = try items(chart(option, series, wrapped))
        XCTAssertEqual(try items(shared), expected, file: file, line: line)
        XCTAssertFalse(expected.contains("none"), file: file, line: line)

        // An item with an option of its own.
        var mixed: [Any] = data
        mixed[1] = ownOption.merging(["value": data[1]]) { $1 }
        var allWrapped = wrapped
        allWrapped[1] = mixed[1] as! [String: Any]
        let expectedMixed = try items(chart(option, series, allWrapped))
        XCTAssertNotEqual(expectedMixed[1], expected[1], file: file, line: line)
        XCTAssertEqual(try items(chart(option, series, mixed)), expectedMixed, file: file, line: line)

        // An update keeps the elements, and something of what they had.
        let own = chart(option, series, wrapped)
        for (sharedData, ownData) in [(mixed, allWrapped), (data, wrapped), (data.reversed(), wrapped.reversed())] {
            shared.setOption(["series": [["data": sharedData]]])
            own.setOption(["series": [["data": ownData]]])
            XCTAssertEqual(try items(shared), try items(own), file: file, line: line)
        }
    }

    private var interaction: [String: Any] {
        return ["focus": "series", "blurScope": "global"]
    }

    func testBars() throws {
        let axes: [String: Any] = [
            "xAxis": ["type": "category", "data": ["a", "b", "c", "d"]] as [String: Any],
            "yAxis": ["type": "value"]
        ]
        let polar: [String: Any] = [
            "polar": [String: Any](), "radiusAxis": [String: Any](),
            "angleAxis": ["type": "category", "data": ["a", "b", "c", "d"]] as [String: Any]
        ]
        let ownOption: [String: Any] = [
            "itemStyle": ["borderColor": "#0f0", "borderWidth": 6.0] as [String: Any],
            "emphasis": ["itemStyle": ["color": "#abc"], "disabled": true] as [String: Any],
            "label": ["show": true, "formatter": "own"] as [String: Any]
        ]
        let data: [Any] = [10.0, 20.0, 5.5, 12.25]
        for (option, coordinateSystem) in [(axes, "cartesian2d"), (polar, "polar")] {
            for show in [false, true] {
                try check(option, [
                    "type": "bar", "coordinateSystem": coordinateSystem, "cursor": "move",
                    "itemStyle": ["borderColor": "#333", "borderWidth": 2.0, "borderRadius": 4.0] as [String: Any],
                    "label": ["show": show],
                    "emphasis": interaction.merging([
                        "itemStyle": ["color": gradient, "shadowBlur": 4.0] as [String: Any], "label": ["show": true]
                    ]) { $1 },
                    "blur": ["itemStyle": ["opacity": 0.2]],
                    "select": ["itemStyle": ["borderColor": "#f0f"]]
                ], data, ownOption: ownOption)
            }
            try check(option, [
                "type": "bar", "coordinateSystem": coordinateSystem, "emphasis": ["disabled": true]
            ], data, ownOption: ownOption)
        }
    }

    func testParallelLines() throws {
        let option: [String: Any] = [
            "parallelAxis": (0..<3).map { ["dim": Double($0)] as [String: Any] }, "parallel": [String: Any]()
        ]
        try check(option, [
            "type": "parallel", "smooth": true, "lineStyle": ["width": 2.0],
            "emphasis": interaction.merging(["lineStyle": ["width": 5.0, "color": "#f00"] as [String: Any]]) { $1 },
            "blur": ["lineStyle": ["opacity": 0.1]],
            "select": ["lineStyle": ["color": "#0f0"]]
        ], [[1.0, 2.0, 3.0], [3.0, 1.0, 2.0], [2.0, 3.0, 1.0]], ownOption: [
            "lineStyle": ["color": "#123"], "emphasis": ["lineStyle": ["width": 9.0], "focus": "self"] as [String: Any]
        ])
    }

    func testHeatmapCells() throws {
        let option: [String: Any] = [
            "xAxis": ["type": "category", "data": ["a", "b"]] as [String: Any],
            "yAxis": ["type": "category", "data": ["c", "d"]] as [String: Any],
            "visualMap": ["min": 0.0, "max": 10.0]
        ]
        for show in [false, true] {
            try check(option, [
                "type": "heatmap", "label": ["show": show],
                "itemStyle": ["borderRadius": 3.0],
                "emphasis": interaction.merging([
                    "itemStyle": ["borderColor": "#333", "borderWidth": 1.0] as [String: Any], "label": ["show": true]
                ]) { $1 },
                "blur": ["itemStyle": ["opacity": 0.2]],
                "select": ["itemStyle": ["borderColor": "#f0f"]]
            ], [[0.0, 0.0, 1.0], [0.0, 1.0, 9.0], [1.0, 0.0, 4.0], [1.0, 1.0, 6.5]], ownOption: [
                "emphasis": ["itemStyle": ["borderWidth": 7.0], "disabled": true] as [String: Any],
                "label": ["show": true, "formatter": "own"] as [String: Any]
            ])
        }
    }
}
