// Phase 49 regression test — the toolbox ACTION core: `changeMagicType` (line ↔ bar swap via
// ecModel.mergeOption) and `restore` (reset to the original option via ecModel.resetOption('recreate')).
// These are the option-expressible toolbox features; the on-canvas icon view is deferred.
import XCTest
import ZRenderKit
@testable import EChartsKit

final class ZZToolboxTests: XCTestCase {

    private func makeChart() -> EChartsView {
        let view = EChartsView(width: 460, height: 300)
        view.setOption([
            "grid": ["left": 50.0, "top": 20.0, "width": 380.0, "height": 240.0] as [String: Any],
            "toolbox": ["feature": ["magicType": ["type": ["line", "bar"]] as [String: Any],
                                    "restore": [String: Any]()] as [String: Any]] as [String: Any],
            "xAxis": ["type": "category", "data": ["A","B","C","D","E"]] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "series": [["name": "s", "type": "line", "data": [5.0, 9, 7, 12, 6]] as [String: Any]]
        ])
        return view
    }

    private func seriesType(_ view: EChartsView) -> String? {
        var t: String?
        view.ec.getModel()?.eachSeries { s, _ in if t == nil { t = s.subType } }
        return t
    }

    // ---- (1) a toolbox is a valid component; the magicType action swaps line → bar ----
    func testMagicTypeSwapsLineToBar() {
        let view = makeChart()
        XCTAssertNotNil(view.ec.getModel()?.getComponent("toolbox"), "toolbox component must exist")
        XCTAssertEqual(seriesType(view), "line", "chart starts as a line series")

        // Compute the magicType 'bar' merge option (what the toolbox icon onclick would build) and dispatch.
        let newOption = computeMagicTypeOption(view.ec.getModel()!, "bar")
        var p = Payload(type: "changeMagicType")
        p.other["newOption"] = newOption
        view.ec.dispatchAction(p)

        XCTAssertEqual(seriesType(view), "bar", "changeMagicType('bar') must merge the series to type:'bar'")
    }

    // ---- (1b) magicType 'stack' sets each series' stack, and clears it the second time ----
    func testMagicTypeStackAndTiled() {
        let view = makeChart()
        func stackOf(_ v: EChartsView) -> String? {
            var s: String?
            v.ec.getModel()?.eachSeries { m, _ in if s == nil { s = m.get("stack") as? String } }
            return s
        }
        XCTAssertNil(stackOf(view), "no stack initially")

        var stackP = Payload(type: "changeMagicType")
        stackP.other["newOption"] = computeMagicTypeOption(view.ec.getModel()!, "stack")
        view.ec.dispatchAction(stackP)
        XCTAssertEqual(stackOf(view), TOOLBOX_MAGIC_STACK_KEYWORD, "magicType('stack') sets the shared stack key")

        var tiledP = Payload(type: "changeMagicType")
        tiledP.other["newOption"] = computeMagicTypeOption(view.ec.getModel()!, "stack")
        view.ec.dispatchAction(tiledP)
        XCTAssertEqual(stackOf(view), "", "magicType('stack') of stacked series clears the stack")
    }

    private func toolboxView(_ view: EChartsView) throws -> ToolboxView {
        try XCTUnwrap(view.ec._componentsViews.lazy.compactMap { $0 as? ToolboxView }.first)
    }

    private func icon(_ view: EChartsView, _ feature: String, _ name: String) throws -> Displayable {
        let model = try XCTUnwrap(toolboxView(view)._features[feature]?.model)
        return try XCTUnwrap(toolboxIconPathsInner(model).paths[name])
    }

    /// Moves the pointer onto an icon, clicks and moves it away. Returns the event of the click.
    @discardableResult
    private func click(_ view: EChartsView, _ feature: String, _ name: String) throws -> ElementEvent {
        let event = ElementEvent()
        _ = try icon(view, feature, name).trigger("mouseover", event)
        _ = try icon(view, feature, name).trigger("click", event)
        _ = try icon(view, feature, name).trigger("mouseout", event)
        view.ec.applyChangedStates()
        return event
    }

    // What echarts.js passes to `chart.on('magictypechanged')`.
    func testMagicTypeChangedEvent() throws {
        let view = EChartsView(width: 600, height: 400)
        defer { view.dispose() }
        let category: [String: Any] = ["type": "category", "data": ["a", "b"]]
        view.setOption([
            "toolbox": ["feature": ["magicType": [
                "type": ["line", "bar", "stack"], "seriesIndex": ["line": 1],
                "title": ["stack": "S", "tiled": "T"]
            ] as [String: Any]]],
            "xAxis": [category, category],
            "yAxis": [String: Any](),
            "series": [["type": "bar", "data": [1, 2]] as [String: Any],
                       ["type": "bar", "data": [3, 4], "xAxisIndex": 1] as [String: Any]]
        ])
        var events: [[String: Any]] = []
        view.ec.on("magictypechanged") { params in
            events.append((params as? ECActionEvent)?.eventData ?? [:])
        }

        try click(view, "magicType", "line")
        try click(view, "magicType", "bar")
        try click(view, "magicType", "stack")
        try click(view, "magicType", "stack")

        XCTAssertEqual(events.map { $0["currentType"] as? String }, ["line", "bar", "stack", "tiled"])
        XCTAssertEqual(events.map { $0["featureName"] as? String }, Array(repeating: "magicType", count: 4))
        let titles = events.map { $0["newTitle"] as? [String: Any] }
        XCTAssertEqual(titles.map { $0?["stack"] as? String }, [nil, nil, "T", "S"])
        XCTAssertEqual(titles.map { $0?["tiled"] as? String }, [nil, nil, "S", "T"])

        let options = events.map { $0["newOption"] as? [String: Any] ?? [:] }
        let series = options.map { $0["series"] as? [[String: Any]] ?? [] }
        // `seriesIndex` applies to "line" only, and "bar" finds one line.
        XCTAssertEqual(series.map(\.count), [1, 1, 2, 2])
        XCTAssertEqual(series[0].first?["type"] as? String, "line")
        XCTAssertEqual(series[0].first?["xAxisIndex"] as? Double, 1)
        XCTAssertEqual(series[2].map { $0["stack"] as? String },
                       [TOOLBOX_MAGIC_STACK_KEYWORD, TOOLBOX_MAGIC_STACK_KEYWORD])
        XCTAssertEqual(series[3].map { $0["stack"] as? String }, ["", ""])
        // A hole for the axis in front.
        let lineAxes = try XCTUnwrap(options[0]["xAxis"] as? [Any])
        XCTAssertEqual(lineAxes.count, 2)
        XCTAssertTrue(lineAxes[0] is NSNull)
        XCTAssertEqual((lineAxes[1] as? [String: Any])?["boundaryGap"] as? Bool, false)
        XCTAssertNil(options[2]["xAxis"])
        XCTAssertNil(options[0]["yAxis"])
    }

    // ---- a feature of the app: its name starts with `my` ----
    func testUserDefinedFeature() throws {
        let view = EChartsView(width: 600, height: 400)
        defer { view.dispose() }
        var calls: [(feature: UserDefinedToolboxFeature, ecModel: GlobalModel, icon: String, event: ElementEvent)] = []
        let onclick: UserDefinedToolboxFeatureOnclick = { feature, ecModel, api, icon, event in
            XCTAssertEqual(api.getWidth(), 600)
            calls.append((feature, ecModel, icon, event))
            let isActive = (feature.model.get(["iconStatus", icon]) as? String) == "emphasis"
            toolboxSetIconStatus(feature.model, icon, isActive ? "normal" : "emphasis")
        }
        var plainCalls = 0
        view.setOption(["toolbox": ["feature": [
            "myTool": ["icon": "path://M0 0L10 0L10 10Z", "title": "Tool", "onclick": onclick] as [String: Any],
            "myTools": [
                "icon": ["a": "path://M0 0L10 0L10 10Z", "b": "image://b.png"], "title": ["b": "B"],
                "onclick": { plainCalls += 1 }
            ] as [String: Any],
            "myHidden": ["show": false, "icon": "path://M0 0L10 0L10 10Z", "onclick": onclick] as [String: Any],
            "unknown": ["icon": "path://M0 0L10 0L10 10Z"]
        ] as [String: Any]]])

        XCTAssertEqual(Set(try toolboxView(view)._features.keys), ["myTool", "myTools"])
        XCTAssertEqual(try icon(view, "myTool", "myTool").getTextContent()?.textStyle?.text, "Tool")
        XCTAssertEqual(try icon(view, "myTools", "b").getTextContent()?.textStyle?.text, "B")
        let image = try XCTUnwrap(icon(view, "myTools", "b") as? ZRImage)
        XCTAssertEqual(image.imageStyle.animationGet("image") as? String, "b.png")
        XCTAssertEqual([image.imageStyle.x, image.imageStyle.y, image.imageStyle.width, image.imageStyle.height],
                       [-7.5, -7.5, 15, 15])

        let event = try click(view, "myTool", "myTool")
        XCTAssertEqual(calls.map(\.icon), ["myTool"])
        XCTAssertTrue(calls.first?.event === event)
        XCTAssertTrue(calls.first?.ecModel === view.ec.getModel())
        XCTAssertEqual(calls.first?.feature.featureName, "myTool")
        XCTAssertEqual(try icon(view, "myTool", "myTool").currentStates, ["emphasis"])
        // The status outlives an update, and so does the first `onclick`, as in echarts.js.
        view.setOption(["toolbox": ["feature": ["myTool": ["onclick": { plainCalls += 10 }]]]])
        XCTAssertEqual(try icon(view, "myTool", "myTool").currentStates, ["emphasis"])
        try click(view, "myTool", "myTool")
        XCTAssertEqual(calls.map(\.icon), ["myTool", "myTool"])
        XCTAssertEqual(try icon(view, "myTool", "myTool").currentStates, [])

        try click(view, "myTools", "a")
        try click(view, "myTools", "b")
        XCTAssertEqual(plainCalls, 2)
    }

    // echarts.js throws an error here.
    func testUserDefinedFeatureWithoutOnclick() throws {
        for onclick in [nil, NSNull(), "f"] as [Any?] {
            let view = EChartsView(width: 600, height: 400)
            defer { view.dispose() }
            var feature: [String: Any] = ["icon": "path://M0 0L10 0L10 10Z"]
            feature["onclick"] = onclick
            view.setOption(["toolbox": ["feature": ["myTool": feature]]])
            try click(view, "myTool", "myTool")
            XCTAssertEqual(try toolboxView(view).group.children().filter { $0 is SVGPath }.count, 1)
        }
    }

    // ---- (1c) the toolbox VIEW renders one icon path per enabled feature icon ----
    //   magicType(type:[line,bar]) → 2 icons (line + bar), restore → 1 icon ⇒ 3 SVGPath icons.
    func testToolboxViewRendersFeatureIcons() {
        let view = makeChart()

        // The restore + magicType features must be registered so the model merges their default
        //   `icon`/`title` into the feature option (and the view can build the icon paths).
        XCTAssertNotNil(getFeature("restore"), "restore feature must be registered")
        XCTAssertNotNil(getFeature("magicType"), "magicType feature must be registered")
        XCTAssertNotNil(getFeature("saveAsImage"), "saveAsImage feature must be registered")
        XCTAssertNotNil(getFeature("dataZoom"), "dataZoom feature must be registered")
        XCTAssertNotNil(getFeature("dataView"), "dataView feature must be registered so its canvas icon renders")

        // Count the makePath icon paths (SVGPath) in the rendered display list. Icons are the only
        //   SVGPath elements in a plain bar/line + toolbox chart (axes emit Line/Rect, the toolbox
        //   background is a Rect); each enabled feature icon is exactly one SVGPath.
        var iconCount = 0
        _ = view.ec.getRoot().traverse { el in
            if el is SVGPath { iconCount += 1 }
            return false
        }
        XCTAssertEqual(iconCount, 3,
                       "toolbox should render 3 feature icons (magicType line+bar, restore), got \(iconCount)")
    }

    func testDataViewFeatureRendersItsDocumentIcon() {
        let view = EChartsView(width: 460, height: 300)
        view.setOption([
            "toolbox": ["feature": ["dataView": ["show": true] as [String: Any]] as [String: Any]] as [String: Any]
        ])
        guard let toolbox = view.ec._componentsViews.compactMap({ $0 as? ToolboxView }).first else {
            return XCTFail("expected toolbox view")
        }
        XCTAssertNotNil(toolbox._features["dataView"] as? ToolboxDataViewFeature)
        XCTAssertEqual(toolbox.group.children().filter { $0 is SVGPath }.count, 1,
                       "dataView contributes its document icon even when the native DOM editor is unavailable")
    }

    func testExplicitRightClearsDefaultLeftAndKeepsHorizontalLayout() {
        let view = EChartsView(width: 460, height: 300)
        view.setOption([
            "toolbox": [
                "right": 10.0,
                "feature": [
                    "restore": [String: Any](),
                    "saveAsImage": [String: Any]()
                ] as [String: Any]
            ] as [String: Any]
        ])

        guard let toolbox = view.ec._componentsViews.compactMap({ $0 as? ToolboxView }).first else {
            return XCTFail("expected toolbox view")
        }
        let icons = toolbox.group.children().compactMap { $0 as? SVGPath }
        XCTAssertEqual(icons.count, 2)
        XCTAssertGreaterThan(toolbox.group.x, view.ec.getWidth() / 2,
                             "right:10 must position the toolbox on the right")
        XCTAssertEqual(icons[0].y, icons[1].y, accuracy: 1e-9,
                       "the default horizontal toolbox must keep icons on one row")
        XCTAssertNotEqual(icons[0].x, icons[1].x,
                          "horizontal toolbox icons must advance along x")
    }

    func testBuiltInFeatureAndGroupedIconOrderIsStable() {
        let view = EChartsView(width: 460, height: 300)
        view.setOption([
            "toolbox": [
                "feature": [
                    "saveAsImage": [String: Any](),
                    "restore": [String: Any](),
                    "dataZoom": ["yAxisIndex": "none"] as [String: Any]
                ] as [String: Any]
            ] as [String: Any]
        ])
        guard let toolbox = view.ec._componentsViews.compactMap({ $0 as? ToolboxView }).first,
              let dzTitle = toolbox._features["dataZoom"]?.model.get("title") as? [String: Any],
              let zoomTitle = dzTitle["zoom"] as? String,
              let backTitle = dzTitle["back"] as? String,
              let restoreTitle = toolbox._features["restore"]?.model.get("title") as? String,
              let saveTitle = toolbox._features["saveAsImage"]?.model.get("title") as? String else {
            return XCTFail("expected built-in toolbox feature titles")
        }
        let renderedTitles = toolbox.group.children().compactMap { child -> String? in
            guard child is SVGPath else { return nil }
            return child.getTextContent()?.textStyle?.text
        }
        XCTAssertEqual(renderedTitles, [zoomTitle, backTitle, restoreTitle, saveTitle],
                       "Dictionary iteration must not scramble official toolbox icon order")
    }

    func testExplicitFeatureOrderPreservesSourceObjectOrder() {
        let view = EChartsView(width: 460, height: 300)
        view.setOption([
            "toolbox": [
                "_featureOrder": ["magicType", "dataView"],
                "feature": [
                    "dataView": [String: Any](),
                    "magicType": ["type": ["stack"]] as [String: Any]
                ] as [String: Any]
            ] as [String: Any]
        ])
        guard let toolbox = view.ec._componentsViews.compactMap({ $0 as? ToolboxView }).first else {
            return XCTFail("expected toolbox view")
        }
        let titles = toolbox.group.children().compactMap { child -> String? in
            guard child is SVGPath else { return nil }
            return child.getTextContent()?.textStyle?.text
        }
        XCTAssertEqual(titles.count, 2)
        XCTAssertEqual(titles.first, (toolbox._features["magicType"]?.model.get("title") as? [String: Any])?["stack"] as? String)
        XCTAssertEqual(titles.last, toolbox._features["dataView"]?.model.get("title") as? String)
    }

    // ---- (1d) each icon carries a hidden title text content (revealed on hover) ----
    func testToolboxIconsCarryTitleTextContent() {
        let view = makeChart()
        var iconsWithText = 0
        _ = view.ec.getRoot().traverse { el in
            if let p = el as? SVGPath, p.getTextContent() != nil { iconsWithText += 1 }
            return false
        }
        XCTAssertEqual(iconsWithText, 3, "every toolbox icon should carry a title textContent")
    }

    // ---- (1e) pointer hover reveals the title, while a persisted active emphasis does not ----
    func testIconTitleVisibilityTracksPointerRatherThanActiveEmphasis() {
        let view = makeChart()

        // Grab the first toolbox icon path (the only SVGPaths that carry a title textContent).
        var icon: SVGPath?
        _ = view.ec.getRoot().traverse { el in
            if icon == nil, let p = el as? SVGPath, p.getTextContent() != nil { icon = p }
            return false
        }
        guard let path = icon, let title = path.getTextContent() else {
            return XCTFail("expected a toolbox icon with a title textContent")
        }

        // Normal state: the title is hidden.
        XCTAssertTrue(title.ignore, "title text is hidden before hover")
        XCTAssertFalse(path.currentStates.contains("emphasis"), "icon is not emphasized initially")

        // A persisted active-tool emphasis recolours the icon but must not reveal the hover title.
        view.ec.api.enterEmphasis(path)
        view.ec.applyChangedStates()
        XCTAssertTrue(path.currentStates.contains("emphasis"), "icon enters its active emphasis")
        XCTAssertTrue(title.ignore, "active icon status alone must not reveal the hover title")

        // The actual element pointer handlers own title visibility independently.
        let over = ElementEvent()
        over.type = .mouseover
        over.target = path
        _ = path.trigger("mouseover", over)
        XCTAssertFalse(title.ignore, "pointer hover reveals the title")
        let out = ElementEvent()
        out.type = .mouseout
        out.target = path
        _ = path.trigger("mouseout", out)
        XCTAssertTrue(title.ignore, "pointer exit hides the title even while the icon is active")

        view.ec.api.leaveEmphasis(path)
        view.ec.applyChangedStates()
        XCTAssertFalse(path.currentStates.contains("emphasis"), "icon leaves emphasis on downplay")
        XCTAssertTrue(title.ignore, "title remains hidden after downplay")
    }

    // ---- (2) restore resets a magicType swap back to the original option ----
    func testRestoreResetsMagicType() {
        let view = makeChart()
        XCTAssertEqual(seriesType(view), "line")

        // Swap to bar…
        var p = Payload(type: "changeMagicType")
        p.other["newOption"] = computeMagicTypeOption(view.ec.getModel()!, "bar")
        view.ec.dispatchAction(p)
        XCTAssertEqual(seriesType(view), "bar", "swapped to bar")

        // …then restore → back to the original line series.
        view.ec.dispatchAction(Payload(type: "restore"))
        XCTAssertEqual(seriesType(view), "line", "restore must reset the series back to type:'line'")
    }

    func testRestorePreservesInitialDataZoomWindow() {
        let view = EChartsView(width: 460, height: 300)
        view.setOption([
            "toolbox": ["feature": ["restore": [String: Any]()]] as [String: Any],
            "dataZoom": [["type": "inside", "start": 30.0, "end": 70.0] as [String: Any]],
            "xAxis": ["type": "category", "data": ["A", "B", "C", "D", "E"]] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "series": [["type": "line", "data": [5.0, 9, 7, 12, 6]] as [String: Any]]
        ])

        func range() -> [Double]? {
            (view.ec.getModel()?.getComponent("dataZoom") as? DataZoomModel)?.getPercentRange()
        }
        XCTAssertEqual(range() ?? [], [30, 70])

        var zoom = Payload(type: "dataZoom")
        zoom.other["dataZoomIndex"] = 0.0
        zoom.other["start"] = 10.0
        zoom.other["end"] = 90.0
        view.ec.dispatchAction(zoom)
        XCTAssertEqual(range() ?? [], [10, 90])

        view.ec.dispatchAction(Payload(type: "restore"))
        XCTAssertNotNil(view.ec.getModel()?.getComponent("dataZoom"),
                        "restore recreated option keys: \(String(describing: view.ec.getModel()?.option))")
        XCTAssertEqual(range() ?? [], [30, 70],
                       "restore must recreate the option's initial window, not default to [0,100]")
    }
}
