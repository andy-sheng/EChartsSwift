// Elements of a custom series: clipping, children that are matched by name, `during`, changes of the type,
// the text of echarts 4 and `api.style()`. The expected values are those of echarts.js 6.1.0 for the same option.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class CustomElementUpdateTests: XCTestCase {

    private typealias Option = [String: Any]

    private func render(_ ec: ECharts, clip: Bool = false, duration: Double = 0,
                        _ element: @escaping (Int) -> Option) throws -> [Element] {
        let renderItem: CustomSeriesRenderItem = { params, _ in element(Int(params.dataIndex)) }
        ec.setOption([
            "animationDuration": 0.0, "animationDurationUpdate": duration,
            "xAxis": ["type": "value", "max": 10.0] as Option, "yAxis": ["type": "value", "max": 10.0] as Option,
            "series": [["type": "custom", "clip": clip, "renderItem": renderItem, "data": [[2.0, 3.0], [5.0, 6.0]]] as Option]
        ])
        let data = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)).getData()
        return try (0..<2).map { try XCTUnwrap(data.getItemGraphicEl($0)) }
    }

    func testClip() throws {
        let circle: (Int) -> Option = { _ in ["type": "circle", "shape": ["cx": 200.0, "cy": 200.0, "r": 200.0]] }
        for clip in [true, false] {
            let ec = ECharts(width: 600, height: 400)
            let element = try render(ec, clip: clip, circle)[0]
            var clips: [RectShape] = []
            var parent: Element? = element
            while let el = parent {
                if let shape = (el.getClipPath() as? Rect)?.shape as? RectShape { clips.append(shape) }
                parent = el.parent as? Element
            }
            XCTAssertEqual(clips.map { [$0.x, $0.y, $0.width, $0.height] }, clip ? [[90, 65, 450, 255]] : [])
        }
    }

    func testChildrenAreMatchedByName() throws {
        func group(_ names: [String]) -> (Int) -> Option {
            return { _ in
                let children: [Option] = names.enumerated().map { index, name in
                    ["type": "rect", "name": name, "shape": ["x": 0.0, "y": 0.0, "width": 10.0 + Double(index), "height": 10.0]]
                }
                return ["type": "group", "$mergeChildren": "byName", "children": children]
            }
        }
        func children(_ element: Element) throws -> [Path] {
            try XCTUnwrap(element as? Group).childrenRef().compactMap { $0 as? Path }
        }
        let ec = ECharts(width: 600, height: 400)
        let before = try children(render(ec, group(["a", "b", "c"]))[0])
        XCTAssertEqual(before.map(\.name), ["a", "b", "c"])
        let after = try children(render(ec, group(["c", "a", "d"]))[0])
        XCTAssertEqual(after.map(\.name), ["a", "c", "d"])
        XCTAssertTrue(after[0] === before[0])
        XCTAssertTrue(after[1] === before[2])
        XCTAssertEqual(after.map { ($0.shape as? RectShape)?.width }, [11, 10, 12])
    }

    /// The transition of the shape goes on when the next render only changes the style. Its `during` is the
    /// one of the last render from then on.
    func testDuringOfAnEarlierRender() throws {
        var calls: Set<String> = []
        func rect(_ tag: String?, _ transition: String, x: Double, opacity: Double) -> (Int) -> Option {
            return { _ in
                var option: Option = [
                    "type": "rect", "transition": transition, "style": ["opacity": opacity],
                    "shape": ["x": x, "y": 0.0, "width": 10.0, "height": 10.0]
                ]
                if let tag = tag { option["during"] = { (_: TransitionDuringAPI) in calls.insert(tag) } as (TransitionDuringAPI) -> Void }
                return option
            }
        }
        var time = 1000.0
        func run(_ el: Element) -> Set<String> {
            calls = []
            for _ in 0..<3 {
                for clip in el.animators.compactMap({ $0.getClip() }) { _ = clip.step(time, 100) }
                time += 100
            }
            return calls
        }
        let ec = ECharts(width: 600, height: 400)
        _ = try render(ec, rect("A", "shape", x: 0, opacity: 1))
        XCTAssertEqual(run(try render(ec, duration: 1000, rect("B", "shape", x: 100, opacity: 1))[0]), ["B"])
        let el = try render(ec, duration: 1000, rect("C", "style", x: 100, opacity: 0.5))[0]
        XCTAssertEqual(el.animators.count, 2)
        XCTAssertEqual(run(el), ["C"])
        XCTAssertEqual(run(try render(ec, duration: 1000, rect(nil, "style", x: 100, opacity: 0.2))[0]), [])
    }

    /// `style.text` of an element that is not a text is the label of echarts 4, unless `legacy: false`.
    func testTextOfEcharts4() throws {
        for legacy in [nil, true, false] as [Bool?] {
            let ec = ECharts(width: 600, height: 400)
            let rect = try render(ec) { index in
                var style: Option = ["text": "T\(index)", "textFill": "#ff0000", "textPosition": "top", "fill": "#00ff00"]
                style["legacy"] = legacy
                return ["type": "rect", "shape": ["x": 100.0, "y": 50.0, "width": 40.0, "height": 20.0], "style": style]
            }[1]
            let text = rect.getTextContent()
            XCTAssertEqual(text?.textStyle.text, legacy == false ? nil : "T1")
            XCTAssertEqual(text?.textStyle.fill, legacy == false ? nil : "#ff0000")
        }
    }

    func testShapePropertiesThatAreNotNumbers() throws {
        let points = [[0.0, 0.0], [50.0, 80.0], [100.0, 0.0]], box = [[0.0, 0.0], [50.0, 10.0]]
        let curve: Option = ["points": points, "smooth": 0.5, "smoothConstraint": box]
        let sector: Option = ["cx": 50.0, "cy": 50.0, "r": 40.0, "cornerRadius": 8.0]
        for (name, option) in [("polygon", curve), ("polyline", curve), ("sector", sector)] {
            let el = try render(ECharts(width: 600, height: 400)) { _ in ["type": name, "shape": option] }[0]
            switch (el as? Path)?.shape {
            case let shape as PolygonShape: XCTAssertEqual(shape.smoothConstraint?.map { [$0.x, $0.y] }, box)
            case let shape as PolylineShape: XCTAssertEqual(shape.smoothConstraint?.map { [$0.x, $0.y] }, box)
            case let shape as SectorShape: XCTAssertEqual(shape.cornerRadius, .number(8))
            default: XCTFail(name)
            }
        }
    }

    /// One element that is rendered again and again, with the options of the series in `series`.
    private func update(_ ec: ECharts, series: Option = [:], _ element: @escaping (CustomSeriesRenderItemAPI) -> Option) throws -> Element {
        let renderItem: CustomSeriesRenderItem = { _, api in element(api) }
        ec.setOption([
            "animation": false,
            "xAxis": ["type": "value", "max": 10.0] as Option, "yAxis": ["type": "value", "max": 10.0] as Option,
            "series": [series.merging(["type": "custom", "renderItem": renderItem, "data": [[2.0, 3.0]]]) { $1 }]
        ])
        return try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(0))
    }

    /// A shape names only what changes, also after the element had another type in between.
    func testTypeSwitchesAndPartialShapes() throws {
        let ec = ECharts(width: 600, height: 400)
        let steps: [(Option, [Double])] = [
            (["type": "circle", "shape": ["cx": 10.0, "cy": 20.0, "r": 30.0]], [10, 20, 30]),
            (["type": "circle", "shape": ["r": 40.0]], [10, 20, 40]),
            (["type": "rect", "shape": ["x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0]], [1, 2, 3, 4]),
            (["shape": ["height": 7.0]], [1, 2, 3, 7]),
            (["type": "compoundPath", "shape": ["paths": [["type": "rect", "shape": ["width": 5.0, "height": 6.0]] as Option]]], [0, 0, 5, 6]),
            (["type": "rect", "shape": ["x": 1.0, "y": 2.0, "width": 8.0, "height": 9.0]], [1, 2, 8, 9]),
            (["type": "text", "style": ["text": "a"]], []),
            (["type": "circle", "shape": ["r": 3.0]], [0, 0, 3])
        ]
        for (index, (option, expected)) in steps.enumerated() {
            var element = try update(ec) { _ in option }
            if let compound = (element as? CompoundPath)?.shape as? CompoundPathShape { element = try XCTUnwrap(compound.paths.first) }
            switch (element as? Path)?.shape {
            case let shape as CircleShape: XCTAssertEqual([shape.cx, shape.cy, shape.r], expected, "\(index)")
            case let shape as RectShape: XCTAssertEqual([shape.x, shape.y, shape.width, shape.height], expected, "\(index)")
            default: XCTAssertTrue(element is ZRText && expected.isEmpty, "\(index)")
            }
        }
    }

    private func name(_ color: ZRenderKit.ZRColor?) -> String? {
        guard case .string(let string)? = color else { return nil }
        return string
    }

    /// The style replaces the previous one. A line that names no `fill` gets the default of a path, `null` is none.
    func testStyleIsReplaced() throws {
        let ec = ECharts(width: 600, height: 400)
        let shape: Option = ["points": [[0.0, 0.0], [50.0, 80.0], [100.0, 0.0]]]
        for (style, fill, stroke) in [
            (["stroke": "#aaaaaa"], "#000", "#aaaaaa"), (["stroke": "#bbbbbb", "fill": NSNull()], nil, "#bbbbbb"), (["fill": "#cccccc"], "#cccccc", nil)
        ] as [(Option, String?, String?)] {
            let line = try XCTUnwrap(update(ec) { _ in ["type": "polyline", "shape": shape, "style": style] } as? Path)
            XCTAssertEqual([name(line.pathStyle.fill), name(line.pathStyle.stroke)], [fill, stroke])
        }
    }

    func testTextThatIsNotAString() throws {
        let ec = ECharts(width: 600, height: 400)
        for (value, expected) in [(12.0, "12"), (NSNull(), nil), (1.5, "1.5")] as [(Any, String?)] {
            XCTAssertEqual((try update(ec) { _ in ["type": "text", "style": ["text": value]] } as? ZRText)?.textStyle.text, expected)
        }
    }

    /// Names of echarts 4 (`textAlign`, `textPadding`, …) in the normal style, in `rich` and in `emphasis`.
    func testStyleNamesOfEcharts4() throws {
        let text = try XCTUnwrap(update(ECharts(width: 600, height: 400)) { _ in
            ["type": "text", "style": [
                "text": "abc", "textAlign": "center", "textVerticalAlign": "middle", "textPadding": [1.0, 2.0, 3.0, 4.0],
                "textBackgroundColor": "#ff0000", "textStroke": "#00ff00", "textStrokeWidth": 3.0, "textFill": "#0000ff", "textFont": "20px Arial"
            ] as Option]
        } as? ZRText).textStyle!
        XCTAssertEqual([text.fill, text.stroke, text.font], ["#0000ff", "#00ff00", "20px Arial"])
        XCTAssertEqual(text.lineWidth, 3)
        XCTAssertEqual(text.align, .center)
        XCTAssertEqual(text.verticalAlign, .middle)
        XCTAssertEqual("\(text.padding!)", "array([1.0, 2.0, 3.0, 4.0])")

        let rect = try update(ECharts(width: 600, height: 400)) { _ in
            [
                "type": "rect", "shape": ["width": 30.0, "height": 40.0],
                "style": [
                    "fill": "#aabbcc", "text": "{a|n}", "textPosition": "left", "textDistance": 9.0,
                    "rich": ["a": ["fill": "#ff0000", "textPadding": 3.0, "textAlign": "center"] as Option]
                ] as Option,
                "emphasis": ["style": ["fill": "#ff0000", "text": "e", "textFill": "#00ff00", "textPosition": "top"]]
            ]
        }
        let label = try XCTUnwrap(rect.getTextContent()), rich = try XCTUnwrap(label.textStyle.rich?["a"])
        XCTAssertEqual(label.textStyle.text, "{a|n}")
        XCTAssertEqual(rich.fill, "#ff0000")
        XCTAssertEqual(rich.align, .center)
        XCTAssertEqual("\(rich.padding!)", "number(3.0)")
        XCTAssertEqual(rect.textConfig?.position as? String, "left")
        XCTAssertEqual(rect.textConfig?.distance, 9)
        let emphasis = try XCTUnwrap(rect.states["emphasis"]), labelEmphasis = try XCTUnwrap(label.states["emphasis"])
        XCTAssertEqual(emphasis.style?["fill"] as? String, "#ff0000")
        XCTAssertEqual(emphasis.textConfig?.position as? String, "top")
        XCTAssertEqual(labelEmphasis.style?["text"] as? String, "e")
        XCTAssertEqual(labelEmphasis.style?["fill"] as? String, "#00ff00")
    }

    /// `api.style()` is the style of the item together with the one of its label.
    func testAPIStyle() throws {
        func rect(_ style: Option, _ series: Option) throws -> (Path, TextStyleProps, ElementTextConfig) {
            let el = try update(ECharts(width: 600, height: 400), series: series) { api in
                ["type": "rect", "shape": ["width": 30.0, "height": 40.0], "style": api.style(style, nil)]
            }
            return try (XCTUnwrap(el as? Path), XCTUnwrap(el.getTextContent()).textStyle!, XCTUnwrap(el.textConfig))
        }
        var (el, text, config) = try rect([:], ["label": ["show": true]])
        XCTAssertEqual(name(el.pathStyle.fill), "#5070dd")
        XCTAssertEqual([text.text, text.fill, text.stroke], ["3", "#fff", "#5070dd"])
        XCTAssertEqual(text.lineWidth, 2)
        XCTAssertEqual(config.position as? String, "inside")

        (el, text, config) = try rect(["fill": "#ff0000"], ["label": ["show": true, "position": "top", "distance": 3.0, "offset": [1.0, 2.0], "rotate": 90.0] as Option])
        XCTAssertEqual(name(el.pathStyle.fill), "#ff0000")
        XCTAssertEqual([text.text, text.fill, text.stroke], ["3", "#5070dd", nil])
        XCTAssertEqual(config.position as? String, "top")
        XCTAssertEqual(config.offset ?? [], [1, 2])
        XCTAssertEqual([config.distance, config.rotation], [3, .pi / 2])

        (el, text, config) = try rect(["textPosition": "right", "stroke": "#00ff00"], [
            "itemStyle": ["color": "#123456", "opacity": 0.4, "borderWidth": 3.0] as Option,
            "label": ["show": true, "color": "#ff00ff", "fontSize": 20.0, "padding": 3.0, "formatter": "{c}!", "align": "left"] as Option
        ])
        XCTAssertEqual(name(el.pathStyle.fill), "#123456")
        XCTAssertEqual(name(el.pathStyle.stroke), "#00ff00")
        XCTAssertEqual([el.pathStyle.lineWidth, el.pathStyle.opacity], [3, 0.4])
        XCTAssertEqual([text.text, text.fill], ["2,3!", "#ff00ff"])
        XCTAssertEqual(text.align, .left)
        XCTAssertEqual(config.position as? String, "right")

        (el, text, config) = try rect(["text": "own", "textFill": "#ff0000"], ["label": ["show": true]])
        XCTAssertEqual([text.text, text.fill, text.stroke], ["own", "#ff0000", nil])
    }

    /// `api.style()` of a series without labels makes no text, but clears one that was there.
    func testAPIStyleWithoutLabel() throws {
        let ec = ECharts(width: 600, height: 400)
        for (index, (show, text)) in [(false, nil), (true, "3"), (false, nil)].enumerated() as EnumeratedSequence<[(Bool, String?)]> {
            let el = try update(ec, series: ["label": ["show": show]]) { api in
                ["type": "rect", "shape": ["width": 30.0, "height": 40.0], "style": api.style(nil, nil)]
            }
            XCTAssertEqual(el.getTextContent()?.textStyle.text, text)
            XCTAssertEqual(el.getTextContent() == nil, index == 0)
        }
    }

    func testNamesThatAreNumbers() throws {
        let ec = ECharts(width: 600, height: 400)
        func names(_ children: [Option]) throws -> [String] {
            let group = try update(ec) { _ in ["type": "group", "$mergeChildren": "byName", "children": children] }
            return try XCTUnwrap(group as? Group).childrenRef().map(\.name)
        }
        XCTAssertEqual(try names([["type": "rect", "name": 1.0], ["type": "rect", "name": 2.0]]), ["1", "2"])
        XCTAssertEqual(try names([["type": "rect", "name": 2.0], ["type": "rect", "name": 3.0]]), ["2", "3"])
    }

    /// The same names in the graphic component, where the second option names only what changes.
    func testStyleNamesOfEcharts4InGraphic() throws {
        let ec = ECharts(width: 600, height: 400)
        func elements(_ options: [Option]) throws -> [Displayable] {
            ec.setOption(["graphic": ["elements": options]])
            let view = try XCTUnwrap(ec._componentsViews.first { $0 is GraphicComponentView })
            return view.group.childrenRef().compactMap { $0 as? Displayable }
        }
        let created = try elements([
            ["id": "t", "type": "text", "style": ["text": "abc", "textAlign": "center", "textFont": "20px Arial", "fill": "#0000ff"]],
            ["id": "r", "type": "rect", "shape": ["width": 80.0, "height": 20.0], "style": [
                "fill": "#00ff00", "text": "in", "textFill": "#ff00ff", "textPosition": "right", "textPadding": [1.0, 2.0]
            ] as Option]
        ])
        var (text, rect) = (created[0] as! ZRText, created[1] as! Rect)
        XCTAssertEqual(text.textStyle.align, .center)
        XCTAssertEqual(text.textStyle.font, "20px Arial")
        XCTAssertEqual(rect.textConfig?.position as? String, "right")
        var label = try XCTUnwrap(rect.getTextContent())
        XCTAssertEqual([label.textStyle.text, label.textStyle.fill], ["in", "#ff00ff"])
        XCTAssertTrue(label.silent)

        let updated = try elements([["id": "t", "style": ["textAlign": "right"]], ["id": "r", "style": ["text": "new"]]])
        (text, rect) = (updated[0] as! ZRText, updated[1] as! Rect)
        XCTAssertEqual(text.textStyle.align, .right)
        XCTAssertEqual(text.textStyle.text, "abc")
        XCTAssertEqual(rect.textConfig?.position as? String, "inside")
        label = try XCTUnwrap(rect.getTextContent())
        XCTAssertEqual([label.textStyle.text, label.textStyle.fill], ["new", "#ff00ff"])
    }

    /// `during` belongs to the first animation, so the order of them has to be fixed.
    func testOrderOfTheAnimations() throws {
        func rect(_ value: Double) -> (Int) -> Option {
            return { _ in
                [
                    "type": "rect", "transition": ["style", "extra", "shape", "x"], "x": value, "extra": ["q": value],
                    "shape": ["x": value, "width": 10.0, "height": 10.0], "style": ["opacity": value / 100],
                    "during": { _ in } as (TransitionDuringAPI) -> Void
                ]
            }
        }
        let ec = ECharts(width: 600, height: 400)
        _ = try render(ec, rect(10))
        let el = try render(ec, duration: 1000, rect(20))[0]
        XCTAssertEqual(el.animators.map(\.targetName), ["shape", "extra", "style", ""])
    }

    /// The labels lie above all elements of the series, whatever z2 these have.
    func testZ2OfLabels() throws {
        let group = try render(ECharts(width: 600, height: 400)) { _ in
            let children: [Option] = [5.0, 1.0].map { z2 in
                ["type": "rect", "z2": z2, "shape": ["width": 10.0, "height": 10.0], "textContent": ["type": "text", "style": ["text": "a"]] as Option]
            }
            return ["type": "group", "children": children]
        }[0]
        let children = try XCTUnwrap(group as? Group).childrenRef()
        XCTAssertEqual(children.map { ($0 as? Displayable)?.z2 }, [5, 1])
        XCTAssertEqual(children.map { $0.getTextContent()?.z2 }, [7, 7])
    }

    func testActionType() throws {
        var types: [String?] = []
        let renderItem: CustomSeriesRenderItem = { params, _ in
            types.append(params.actionType)
            return ["type": "rect", "shape": ["width": 10.0, "height": 10.0]]
        }
        let ec = ECharts(width: 600, height: 400)
        ec.setOption([
            "xAxis": ["type": "value", "max": 10.0] as Option, "yAxis": ["type": "value", "max": 10.0] as Option,
            "series": [["type": "custom", "renderItem": renderItem, "data": [[2.0, 3.0]]] as Option]
        ])
        var payload = Payload(type: "dataZoom")
        payload.other = ["start": 0.0, "end": 90.0]
        ec.dispatchAction(payload)
        XCTAssertEqual(types, [nil, "dataZoom"])
    }

    func testRegisteredShape() throws {
        final class Cross: Path {
            override func getDefaultShape() -> PathShape { RectShape() }
        }
        registerShape("customElementUpdateCross") { Cross($0) }
        let el = try render(ECharts(width: 600, height: 400)) { _ in
            ["type": "customElementUpdateCross", "shape": ["x": 3.0, "width": 10.0]]
        }[0]
        XCTAssertEqual(((el as? Cross)?.shape as? RectShape).map { [$0.x, $0.width] }, [3, 10])
    }

    func testBlendModeAndSilent() throws {
        let ec = ECharts(width: 600, height: 400)
        for (blendMode, silent) in [("lighter", true), (nil, false)] as [(String?, Bool)] {
            ec.setOption([
                "animation": false, "xAxis": ["data": ["a", "b"]], "yAxis": [:] as Option,
                "series": [["type": "bar", "silent": silent, "blendMode": blendMode ?? NSNull(), "data": [1.0, 2.0]] as Option]
            ])
            let series = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0))
            let bars = (0..<2).map { series.getData().getItemGraphicEl($0) as? Displayable }
            XCTAssertEqual(bars.map { $0?.styleBlend }, [blendMode, blendMode])
            XCTAssertEqual(ec.testChartViews.first?.group.silent, silent)
        }
    }
}
