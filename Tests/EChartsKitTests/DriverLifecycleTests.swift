// The lifecycle rules of core/echarts.ts: `prepare` when the option changed, the main-process and disposed
// guards, the payload and the palette that are reset per update, `resize`, `setTheme` and `updated`.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class DriverLifecycleTests: XCTestCase {

    private typealias Option = [String: Any]

    private func category(_ count: Int) -> Option {
        return ["type": "category", "data": (0..<count).map { "c\($0)" }]
    }
    private func bars(_ names: [String], _ data: [Double] = [1, 2]) -> [Option] {
        return names.map { ["type": "bar", "name": $0, "data": data] }
    }
    private func barOption(_ names: [String]) -> Option {
        return ["animation": false, "xAxis": category(2), "yAxis": Option(), "series": bars(names)]
    }
    private func action(_ type: String, _ other: Option = [:]) -> Payload {
        var payload = Payload(type: type)
        payload.other = other
        return payload
    }

    private func register(_ type: String, update: String? = nil, _ handler: @escaping ActionHandler) {
        var info = ActionInfo(type: type)
        info.update = update
        registerAction(info, handler)
    }

    // MARK: guards

    func testDisposeInsideAnUpdateWaitsForItsEnd() {
        let chart = ECharts(width: 300, height: 200)
        var calls = 0
        let formatter: (CallbackDataParams) -> String = { [weak chart] _ in
            calls += 1
            chart?.dispose()
            return "x"
        }
        chart.setOption([
            "animation": false,
            "xAxis": ["type": "category", "data": ["a", "b", "c"]] as [String: Any],
            "yAxis": [String: Any](),
            "series": [["type": "bar", "data": [1, 2, 3], "label": ["show": true, "formatter": formatter] as [String: Any]] as [String: Any]]
        ])
        XCTAssertGreaterThan(calls, 0)
        XCTAssertTrue(chart.isDisposed())
        XCTAssertNil(chart.getModel())
    }

    /// An action that is dispatched during another one waits in a queue; the event handler of the first one
    /// disposes the chart.
    func testDisposeInEventHandlerDropsPendingActions() {
        register("dltQueueAnother") { _, _, api in
            api.dispatchAction(Payload(type: "dltQueued"))
            return nil
        }
        var queuedRan = false
        register("dltQueued") { _, _, _ in queuedRan = true; return nil }

        let ec = ECharts(width: 400, height: 300)
        ec.setOption(barOption(["A"]))
        var updated = 0
        ec.on("updated") { _ in updated += 1 }
        ec.on("dltqueueanother") { _ in ec.dispose() }
        ec.dispatchAction(Payload(type: "dltQueueAnother"))

        XCTAssertTrue(ec.isDisposed())
        XCTAssertFalse(queuedRan)
        XCTAssertEqual(updated, 0)
    }

    /// A callback that runs in an animation frame disposes the hosted chart, or drops the last reference to it.
    func testDisposeInsideAFrame() throws {
        for ending in ["dispose", "drop"] {
            for event in ["rendered", "finished"] {
                var view: EChartsView? = EChartsView(width: 300, height: 200)
                view!.setOption(barOption(["a"]).merging(["animation": false]) { $1 })
                var calls = 0
                view!.ec.on(event) { _ in
                    calls += 1
                    if ending == "dispose" { view?.dispose() }
                    view = nil
                }
                let zr = view!.zr
                for _ in 0..<3 where !zr.isDisposed { zr.flush() }
                XCTAssertEqual(calls, 1, "\(event) \(ending)")
            }

            // The formatter of a value animation: it runs before the frame is painted.
            var view: EChartsView? = EChartsView(width: 300, height: 200)
            var isArmed = false
            var calls = 0
            let formatter: (CallbackDataParams) -> String = { _ in
                if isArmed {
                    calls += 1
                    if ending == "dispose" { view?.dispose() }
                    view = nil
                }
                return "x"
            }
            func option(_ value: Double) -> Option {
                return [
                    "xAxis": category(1), "yAxis": Option(),
                    "series": [[
                        "type": "bar", "data": [value],
                        "label": ["show": true, "valueAnimation": true, "formatter": formatter] as Option,
                    ] as Option],
                ]
            }
            view!.setOption(option(10))
            let zr = view!.zr
            zr.flush()
            view!.setOption(option(80))
            isArmed = true
            for _ in 0..<5 where !zr.isDisposed && view != nil {
                zr.refresh()
                zr.animation.update()
                Thread.sleep(forTimeInterval: 0.01)
            }
            XCTAssertGreaterThan(calls, 0, ending)
            XCTAssertNil(view, ending)
        }
    }

    func testDisposedChartIgnoresCalls() {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(barOption(["A"]))
        ec.dispose()

        ec.setOption(barOption(["B"]))
        ec.setTheme("dark")
        ec.resize(width: 100, height: 100)
        ec.dispatchAction(Payload(type: "restore"))
        ec.appendData(seriesIndex: 0, data: [1.0])
        ec.clear()
        ec.updateView()
        XCTAssertNil(ec.getModel())
        XCTAssertEqual(ec.getWidth(), 400)
        XCTAssertTrue(ec.getRoot().children().isEmpty)
        XCTAssertNil(ec.convertToPixel("grid", [0.0, 0.0]))
        XCTAssertFalse(ec.containPixel("grid", [200, 150]))

        // A listener of the zr may still use the api, also after the chart itself is gone.
        let api = ec.api
        states.allLeaveBlur(api)
        XCTAssertTrue(api.getModel().getSeries().isEmpty)
    }

    func testApiOutlivesTheChart() {
        var ec: ECharts? = ECharts(width: 400, height: 300)
        let api = ec!.api
        ec = nil
        XCTAssertTrue(api.isDisposed())
        XCTAssertNil(api.getZr())
        api.dispatchAction(Payload(type: "restore"))
        states.allLeaveBlur(api)
    }

    func testSetOptionAndResizeAreIgnoredDuringMainProcess() {
        let ec = ECharts(width: 400, height: 300)
        var called = 0
        register("dltReenter") { _, _, _ in
            called += 1
            ec.setOption(["title": ["text": "inner"]])
            ec.resize(width: 10, height: 10)
            return nil
        }
        ec.setOption(barOption(["A"]))
        ec.dispatchAction(Payload(type: "dltReenter"))
        XCTAssertEqual(called, 1)
        XCTAssertNil(ec.getModel()?.getComponent("title"))
        XCTAssertEqual(ec.getWidth(), 400)
        ec.dispose()
    }

    // MARK: events

    func testUpdatedEventFollowsSetOptionResizeAndSetTheme() {
        let ec = ECharts(width: 400, height: 300)
        var updated = 0
        ec.on("updated") { _ in updated += 1 }
        ec.setOption(barOption(["A"]))
        XCTAssertEqual(updated, 1)
        ec.setOption(barOption(["A"]), notMerge: false, silent: true)
        XCTAssertEqual(updated, 1)
        ec.resize(width: 500, height: 300)
        XCTAssertEqual(updated, 2)
        ec.setTheme("dark")
        XCTAssertEqual(updated, 3)
        ec.setTheme("default", silent: true)
        XCTAssertEqual(updated, 3)
        ec.dispose()
    }

    // MARK: state that is reset per update

    private func fills(_ ec: ECharts) -> [String] {
        var out: [String] = []
        ec.getModel()!.eachSeries { series, _ in
            let style = series.getData().getVisual("style") as? Option
            out.append("\(style?["fill"] ?? "nil")")
        }
        return out
    }

    /// The palette hands out the next colour for every new series name, unless it is cleared per update.
    func testPaletteStartsAgainInEachUpdate() {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(barOption(["A", "B"]))
        let first = fills(ec)
        XCTAssertNotEqual(first[0], first[1])
        ec.setOption(barOption(["C", "D"]))
        XCTAssertEqual(fills(ec), first)
        ec.setOption(barOption(["E", "F"]))
        XCTAssertEqual(fills(ec), first)
        ec.updateVisual()
        XCTAssertEqual(fills(ec), first)
        ec.updateView()
        XCTAssertEqual(fills(ec), first)
        ec.dispose()
    }

    func testActionPayloadDoesNotStayInEffect() {
        let ec = ECharts(width: 400, height: 300)
        var option = barOption(["A"])
        option["animation"] = true
        option["animationDurationUpdate"] = 777
        option["dataZoom"] = [["type": "inside"]]
        ec.setOption(option)
        let series = ec.getModel()!.getSeriesByIndex(0)!
        var payload = action("dataZoom", ["start": 0.0, "end": 100.0])
        payload.animation = PayloadAnimationPart()
        payload.animation?.duration = 100
        ec.dispatchAction(payload)
        XCTAssertEqual(getAnimationConfig(.update, series, 0, nil)?.duration, 100)

        ec.setOption(["series": bars(["A"], [3, 4])])
        XCTAssertNil(ec.getModel()?.getUpdatePayload())
        XCTAssertEqual(getAnimationConfig(.update, series, 0, nil)?.duration, 777)
        ec.dispose()
    }

    /// The axis proxies refer to the dataZoom model they were created for; `prepare` drops them.
    func testDataZoomWorksAfterItsTypeChanged() {
        let ec = ECharts(width: 400, height: 300)
        func categories() -> [Double] {
            let axis = (ec.getModel()!.getComponent("xAxis") as! AxisBaseModel).axis as! Axis
            return axis.scale.getExtent()
        }
        ec.setOption([
            "animation": false, "xAxis": category(11), "yAxis": Option(),
            "dataZoom": [["type": "slider", "start": 0, "end": 50] as Option],
            "series": bars(["A"], (0..<11).map { Double($0) })
        ])
        XCTAssertEqual(categories(), [0, 5])
        ec.setOption(["dataZoom": [["type": "inside", "start": 20, "end": 80] as Option]])
        XCTAssertEqual(categories(), [2, 8])
        ec.dispatchAction(action("dataZoom", ["dataZoomIndex": 0.0, "start": 90.0, "end": 100.0]))
        XCTAssertEqual(categories(), [9, 10])
        ec.dispose()
    }

    // MARK: resize

    func testResizeAppliesMediaAndDoesNotAnimate() {
        let view = EChartsView(width: 400, height: 300)
        let ec = view.ec
        var base = barOption(["A"])
        base["animation"] = true
        base["legend"] = ["left": 1]
        view.setOption([
            "baseOption": base,
            "media": [
                ["query": ["minWidth": 600], "option": ["legend": ["left": 2]]] as Option,
                ["option": ["legend": ["left": 3]]] as Option
            ]
        ])
        func legendLeft() -> Double {
            return number.numericToNumber(ec.getModel()!.getComponent("legend")!.get("left"))
        }
        func bar() -> Element { ec.getModel()!.getSeriesByIndex(0)!.getData().getItemGraphicEl(0)! }
        XCTAssertEqual(legendLeft(), 3)
        // Finish the enter animation.
        bar().stopAnimation(nil, true)

        ec.resize(width: 800, height: 300)
        XCTAssertEqual(legendLeft(), 2)
        XCTAssertTrue(bar().animators.isEmpty)

        var animation = PayloadAnimationPart()
        animation.duration = 300
        ec.resize(width: 400, height: 300, animation: animation)
        XCTAssertEqual(legendLeft(), 3)
        XCTAssertFalse(bar().animators.isEmpty)
        view.dispose()
    }

    // MARK: setTheme

    func testSetThemeRestylesAndKeepsState() {
        let ec = ECharts(width: 400, height: 300)
        ec.setTheme("dark")     // ignored without an option, like upstream
        var option = barOption(["A", "B"])
        option["legend"] = Option()
        ec.setOption(option)
        let light = ec.getModel()?.get("backgroundColor") as? String
        ec.setTheme("dark")
        let dark = ec.getModel()?.get("backgroundColor") as? String
        XCTAssertEqual(dark, darkTheme.theme["backgroundColor"] as? String)
        XCTAssertNotEqual(dark, light)
        XCTAssertEqual(ec.getModel()?.getSeries().map { $0.name }, ["A", "B"])

        ec.setTheme("no such theme")
        XCTAssertEqual(ec.getModel()?.get("backgroundColor") as? String, dark)
        ec.setTheme(["backgroundColor": "#123456"])
        XCTAssertEqual(ec.getModel()?.get("backgroundColor") as? String, "#123456")
        // It is also the theme of the next model.
        ec.setOption(option, notMerge: true)
        XCTAssertEqual(ec.getModel()?.get("backgroundColor") as? String, "#123456")
        ec.dispose()
    }

    func testLabelsKnowTheBackground() throws {
        let view = EChartsView(width: 400, height: 300)
        let zr = view.zr
        /// The colour of the value of the only point.
        func labelFill(_ option: Option) -> String? {
            var option = option
            let series: Option = ["type": "line", "data": [7.0], "label": ["show": true] as Option]
            option["xAxis"] = ["data": ["a"], "show": false] as Option
            option["yAxis"] = ["show": false] as Option
            option["series"] = [series]
            option["animation"] = false
            view.setOption(option, notMerge: true)
            for case let text as TSpan in zr.storage.getDisplayList(true) {
                guard case .string(let fill)? = text.tspanStyle?.fill else { continue }
                return fill
            }
            return nil
        }
        let onWhite = labelFill([:])
        XCTAssertFalse(zr.isDarkMode())
        let onBlack = labelFill(["backgroundColor": "#000"])
        XCTAssertTrue(zr.isDarkMode())
        XCTAssertNotNil(onWhite)
        XCTAssertNotEqual(onWhite, onBlack)
        _ = labelFill(["backgroundColor": [
            "type": "linear", "x": 0.0, "y": 0.0, "x2": 0.0, "y2": 1.0,
            "colorStops": [["offset": 0.0, "color": "#111"] as Option, ["offset": 1.0, "color": "#222"] as Option],
        ] as Option])
        XCTAssertTrue(zr.isDarkMode())
        _ = labelFill(["backgroundColor": "#000", "darkMode": false])
        XCTAssertFalse(zr.isDarkMode())
        view.dispose()
    }

    // MARK: views

    private func barCount(_ ec: ECharts, _ seriesIndex: Int) -> Int {
        return ec.testChartViews[seriesIndex].group.children().count
    }

    /// The views are created before the legend filters, in series order. An action that prepares again while a
    /// series is hidden must keep the hidden view, otherwise the series can not come back.
    func testHiddenSeriesKeepsItsView() {
        register("dltPrepare", update: "prepareAndUpdate") { _, _, _ in nil }

        let ec = ECharts(width: 400, height: 300)
        var option = barOption(["A", "B"])
        option["legend"] = ["selected": ["A": false]]
        ec.setOption(option)
        XCTAssertEqual(ec.testChartViews.map { $0.__model?.name }, ["A", "B"])
        XCTAssertEqual(ec.testChartViews.map { $0.__alive }, [false, true])
        XCTAssertEqual(barCount(ec, 0), 0)
        let views = ec.testChartViews.map { ObjectIdentifier($0) }

        ec.dispatchAction(Payload(type: "dltPrepare"))
        XCTAssertEqual(ec.testChartViews.map { ObjectIdentifier($0) }, views)
        ec.dispatchAction(action("legendSelect", ["name": "A"]))
        XCTAssertEqual(ec.testChartViews.map { $0.__alive }, [true, true])
        XCTAssertGreaterThan(barCount(ec, 0), 0)
        ec.dispatchAction(action("legendUnSelect", ["name": "A"]))
        XCTAssertEqual(barCount(ec, 0), 0)
        ec.dispose()
    }

    /// `remove` is called for a view that was never rendered.
    func testSeriesHiddenFromTheStart() {
        let graphNodes: [Option] = [["name": "n0"], ["name": "n1"]]
        let links: [Option] = [["source": "n0", "target": "n1", "value": 1]]
        let tree: [Option] = [["name": "r", "value": 3, "children": [["name": "k", "value": 1] as Option]]]
        let series: [Option] = [
            ["type": "line", "data": [1, 2]], ["type": "bar", "data": [1, 2]],
            ["type": "scatter", "data": [1, 2]], ["type": "effectScatter", "data": [1, 2]],
            ["type": "pictorialBar", "data": [1, 2]],
            ["type": "candlestick", "data": [[1, 2, 0, 3], [2, 1, 0, 3]]],
            ["type": "boxplot", "data": [[1, 2, 3, 4, 5], [1, 2, 3, 4, 5]]],
            ["type": "heatmap", "data": [[0, 0, 1], [1, 1, 2]]],
            ["type": "lines", "coordinateSystem": "cartesian2d", "data": [["coords": [[0, 1], [1, 2]]] as Option]],
            ["type": "pie", "data": [["name": "p", "value": 1] as Option]],
            ["type": "funnel", "data": [["name": "f", "value": 1] as Option]],
            ["type": "gauge", "data": [["name": "g", "value": 1] as Option]],
            ["type": "radar", "data": [["value": [1, 2, 3]] as Option]],
            ["type": "graph", "layout": "circular", "data": graphNodes, "links": links],
            ["type": "sankey", "data": graphNodes, "links": links],
            ["type": "chord", "data": graphNodes, "links": links],
            ["type": "tree", "data": tree], ["type": "treemap", "data": tree],
            ["type": "sunburst", "data": tree],
            ["type": "parallel", "data": [[1, 2], [2, 1]]],
            ["type": "themeRiver", "data": [["2020/01/01", 1, "x"], ["2020/01/02", 2, "x"]] as [[Any]]],
        ]
        let coordSys: [String: Option] = [
            "heatmap": ["visualMap": ["min": 0, "max": 5, "seriesIndex": 0] as Option, "yAxis": category(2)],
            "radar": ["radar": ["indicator": [["name": "a"], ["name": "b"], ["name": "c"]]] as Option],
            "parallel": ["parallelAxis": [["dim": 0, "name": "d0"] as Option, ["dim": 1, "name": "d1"] as Option]],
            "themeRiver": ["singleAxis": ["type": "time"]],
        ]
        for item in series {
            let type = item["type"] as! String
            var hidden = item
            hidden["name"] = "hidden"
            let ec = ECharts(width: 400, height: 300)
            var option: Option = [
                "animation": false,
                "legend": ["data": ["hidden", "shown"], "selected": ["hidden": false]] as Option,
                "xAxis": category(2), "yAxis": Option(),
                "series": [hidden, ["type": "bar", "name": "shown", "data": [1, 2]] as Option]
            ]
            option.merge(coordSys[type] ?? [:]) { $1 }
            ec.setOption(option)
            XCTAssertEqual(ec.testChartViews.count, 2, type)
            for name in ["legendUnSelect", "legendSelect", "legendUnSelect"] {
                ec.dispatchAction(action(name, ["name": "hidden"]))
            }
            XCTAssertEqual(ec.testChartViews.count, 2, type)
            ec.dispose()
        }
    }

    /// The scheduler runs the processors in list order, upstream sorts them by priority.
    func testDataProcessorsAreInPriorityOrder() {
        ECharts.installOnce()
        let priorities = ECharts.buildDataProcessorHandlers().map { $0.__prio }
        XCTAssertEqual(priorities, priorities.sorted())
        XCTAssertEqual(priorities.first, 800)
        XCTAssertEqual(priorities.last, 5000)
    }

    /// An action that is dispatched while the chart renders runs at the end of `setOption`, its state is
    /// visible at once.
    func testStateOfAnActionQueuedDuringRenderIsApplied() {
        let ec = ECharts(width: 400, height: 300)
        let renderItem: CustomSeriesRenderItem = { [unowned ec] _, _ in
            ec.dispatchAction(self.action("highlight", ["seriesIndex": 0.0, "dataIndex": 1.0]))
            return ["type": "rect", "shape": ["x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0]]
        }
        var option = barOption([])
        option["series"] = [["type": "custom", "data": [1.0, 2.0], "renderItem": renderItem] as Option]
        ec.setOption(option)

        let el = ec.getModel()!.getSeriesByIndex(0)!.getData().getItemGraphicEl(1)
        XCTAssertEqual(el?.currentStates, ["emphasis"])
    }

    /// The versions are those of echarts.js. `resize` dispatches an action itself, so it counts twice.
    func testTheUpdateCycleVersion() {
        let ec = ECharts(width: 400, height: 300)
        let api = ec.api
        XCTAssertFalse(api.usingTHL())
        XCTAssertEqual(api.getECUpdateCycleVersion(), 1)
        ec.setOption(barOption([]))
        XCTAssertEqual(api.getECUpdateCycleVersion(), 2)
        ec.dispatchAction(action("highlight", ["seriesIndex": 0.0, "dataIndex": 0.0]))
        XCTAssertEqual(api.getECUpdateCycleVersion(), 3)
        ec.resize(width: 300, height: 300)
        XCTAssertEqual(api.getECUpdateCycleVersion(), 5)
    }
}
