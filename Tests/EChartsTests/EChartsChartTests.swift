// The Rust core through the Swift API: drawing, options with functions, events, input, timers, disposal.

#if os(macOS)
import CoreGraphics
import CoreText
@testable import ECharts
import XCTest

final class EChartsChartTests: CoreTestCase {

    private let bars: [String: Any] = [
        "animation": false,
        "xAxis": ["type": "category", "data": ["a", "b", "c"]],
        "yAxis": [:] as [String: Any],
        "series": [["type": "bar", "data": [3, 1, 2]]]
    ]

    private final class Captured {
        var images: [CGImage] = []
    }

    /// A chart whose images are collected, with the frames driven like a display link would.
    private func make(_ captured: Captured) throws -> EChartsChart {
        let chart = try XCTUnwrap(EChartsChart(width: 400, height: 300, scale: 1))
        chart.onImage = { captured.images.append($0) }
        return chart
    }

    func testAFunctionCanReturnUndefined() throws {
        let log = EChartsPlatform.log
        defer { EChartsPlatform.log = log }
        var logs: [String] = []
        EChartsPlatform.log = { logs.append($0) }
        let renderItem: EChartsFunction = { arguments in
            // (Nothing for the second item)
            guard (arguments[0] as? [String: Any])?["dataIndex"] as? Double == 0 else { return EChartsUndefined() }
            let shape: [String: Any] = ["x": 10, "y": 10, "width": 50, "height": 50, "r": EChartsUndefined()]
            return ["type": "rect", "shape": shape, "style": ["fill": "#ff0000"], "name": EChartsUndefined()] as [String: Any]
        }
        let chart = try make([
            "xAxis": ["show": false], "yAxis": ["show": false],
            "series": [["type": "custom", "data": [1, 2], "renderItem": renderItem] as [String: Any]]
        ])
        defer { chart.dispose() }
        XCTAssertEqual(try color(chart.getImage(), 30, 30), [255, 0, 0, 255])
        XCTAssertEqual(logs, [])
    }

    func testTheViewDescribesTheChart() throws {
        let view = EChartsView(frame: CGRect(x: 0, y: 0, width: 300, height: 200))
        defer { view.dispose() }
        let chart = try XCTUnwrap(view.chart)
        chart.setOption(bars)
        XCTAssertFalse(view.isAccessibilityElement(), "there is nothing to say")
        chart.setOption(["aria": ["enabled": true], "title": ["text": "Sales"]])
        let label = try XCTUnwrap(view.accessibilityLabel())
        XCTAssertTrue(label.contains("Sales"), label)
        XCTAssertTrue(view.isAccessibilityElement())
        XCTAssertEqual(view.accessibilityRole(), .image)
        chart.setOption(["title": ["text": "Costs"]])
        XCTAssertEqual(view.accessibilityLabel()?.contains("Costs"), true)
        view.setAccessibilityLabel("Of the app")
        XCTAssertEqual(view.accessibilityLabel(), "Of the app")
    }

    func testAChartDrawsAndSleeps() throws {
        let captured = Captured()
        let chart = try make(captured)
        chart.setOption(bars)
        XCTAssertTrue(chart.wantsFrames, "setOption starts the frames")
        runFrames(chart)
        XCTAssertGreaterThanOrEqual(captured.images.count, 1)
        let image = try XCTUnwrap(captured.images.last)
        XCTAssertEqual(image.width, 400)
        XCTAssertEqual(image.height, 300)

        let painted = captured.images.count
        chart.resize(width: 500, height: 350, scale: 2)
        runFrames(chart)
        XCTAssertGreaterThan(captured.images.count, painted, "a resize paints again")
        XCTAssertEqual(captured.images.last?.width, 1000, "at two pixels per point")

        let option = try XCTUnwrap(chart.option)
        let series = option["series"] as? [[String: Any]]
        XCTAssertEqual(series?.first?["type"] as? String, "bar")
        chart.dispose()
        XCTAssertFalse(chart.wantsFrames)
    }

    func testAFunctionInTheOptionIsCalledBack() throws {
        let captured = Captured()
        let chart = try make(captured)
        var seen: [String] = []
        var option = bars
        option["xAxis"] = [
            "type": "category", "data": ["a", "b", "c"],
            "axisLabel": ["formatter": { (args: [Any]) -> Any? in
                seen.append(args.first as? String ?? "?")
                return "L"
            } as EChartsFunction]
        ]
        chart.setOption(option)
        runFrames(chart)
        // The core may format a label more than once: measuring and drawing.
        XCTAssertEqual(Array(seen.prefix(3)), ["a", "b", "c"], "the label formatter got each category")
        chart.dispose()
    }

    func testATransformOfTheHostAndTheAriaLabel() throws {
        var config: [String: Any]?
        var rows: [[Any]]?
        var dimension: [String: Any]?
        EChartsChart.registerTransform("test:sum") { params in
            config = params["config"] as? [String: Any]
            let source = params["upstream"] as? [String: Any]
            rows = source?.call("cloneRawData") as? [[Any]]
            dimension = source?.call("getDimensionInfo", 1) as? [String: Any]
            return ["dimensions": ["name", "sum"], "data": [["x", 5], ["y", 7]]] as [String: Any]
        }
        let chart = try make(Captured())
        XCTAssertNil(chart.ariaLabel)
        chart.setOption([
            "aria": [:] as [String: Any], "animation": false,
            "dataset": [
                ["source": [["name", "a"], ["x", 1]] as [[Any]]],
                ["transform": ["type": "test:sum", "config": ["by": "name"]] as [String: Any]]
            ] as [[String: Any]],
            "xAxis": ["type": "category"], "yAxis": [:] as [String: Any],
            "series": [["type": "bar", "datasetIndex": 1] as [String: Any]]
        ])
        runFrames(chart)
        XCTAssertEqual(config?["by"] as? String, "name")
        XCTAssertEqual(rows?.count, 2)
        XCTAssertEqual(dimension?["name"] as? String, "a")
        XCTAssertTrue(chart.ariaLabel?.contains("the data for y is 1, 7") ?? false, chart.ariaLabel ?? "none")
        chart.dispose()
    }

    func testALocaleIsRegisteredOrGiven() throws {
        let words = ["series": ["typeNames": ["pie": "Tortendiagramm"]]]
        EChartsChart.registerLocale("de", words)
        for locale in ["DE", words] as [Any] {
            let chart = try XCTUnwrap(EChartsChart(width: 400, height: 300, scale: 1, locale: locale))
            chart.setOption(["aria": [:] as [String: Any], "series": [["type": "pie", "data": [1]] as [String: Any]]])
            XCTAssertTrue(chart.ariaLabel?.contains("with type Tortendiagramm") ?? false, chart.ariaLabel ?? "none")
            chart.dispose()
        }
    }

    private func click(_ chart: EChartsChart, _ x: Double, _ y: Double) {
        chart.mouseMoved(x: x, y: y)
        chart.mouseDown(x: x, y: y)
        chart.mouseUp(x: x, y: y)
        runFrames(chart)
    }

    func testRenderItemCallsTheFunctionsOfItsApi() throws {
        let chart = try make(Captured())
        defer { chart.dispose() }
        var boxes: [[Double]] = []
        var contexts: [Int] = []
        let renderItem: EChartsFunction = { arguments in
            guard let params = arguments[0] as? [String: Any], let api = arguments[1] as? [String: Any],
                  let top = api.call("coord", [api.call("value", 0), api.call("value", 1)]) as? [Double],
                  let size = api.call("size", [1, api.call("value", 1)]) as? [Double],
                  let context = params["context"] as? NSMutableDictionary else { return nil }
            contexts.append(context["count"] as? Int ?? 0)
            context["count"] = contexts.count
            boxes.append([top[0], top[1], size[1]])
            return [
                "type": "rect",
                "shape": ["x": top[0] - 10, "y": top[1], "width": 20, "height": size[1]],
                "style": api.call("style", ["fill": "#ff0000"]) ?? [:]
            ] as [String: Any]
        }
        var option = bars
        option["series"] = [["type": "custom", "data": [3, 1, 2], "renderItem": renderItem] as [String: Any]]
        chart.setOption(option)
        runFrames(chart)
        XCTAssertEqual(boxes.count, 3)
        XCTAssertEqual(contexts, [0, 1, 2], "`params.context` is the same for all items")
        for (index, value) in [3.0, 1, 2].enumerated() where index < boxes.count {
            let point = chart.convertToPixel(finder: ["seriesIndex": 0], value: [Double(index), value]) as? [Double]
            XCTAssertEqual(point, Array(boxes[index].prefix(2)))
        }

        var clicks = 0
        chart.on("click") { _ in clicks += 1 }
        click(chart, boxes[0][0], boxes[0][1] + 5)
        XCTAssertEqual(clicks, 1, "the rectangle is where it was put")
    }

    /// rust/crates/ffi/tests/api.rs compares the results with those of ECharts. Here it is that Swift gets them.
    func testTheGlobalFunctions() throws {
        XCTAssertEqual(EChartsChart.version, "6.1.0")
        XCTAssertEqual(EChartsFormat.addCommas(12345.6), "12,345.6")
        XCTAssertEqual(EChartsFormat.toCamelCase("top-left", upperCaseFirst: true), "TopLeft")
        XCTAssertEqual(EChartsFormat.normalizeCssArray([5, 10]) as? [Int], [5, 10, 5, 10])
        XCTAssertEqual(EChartsFormat.encodeHTML("<b>"), "&lt;b&gt;")
        XCTAssertEqual(EChartsFormat.formatTpl("{a}: {b}", ["$vars": ["x", "y"], "x": "one", "y": 2] as [String: Any]), "one: 2")
        XCTAssertTrue(EChartsFormat.getTooltipMarker("#f00").contains("background-color:#f00"))
        XCTAssertNotNil(EChartsFormat.getTooltipMarker(["color": "#f00", "renderMode": "richText"]) as? [String: Any])
        XCTAssertEqual(EChartsFormat.capitalFirst("a"), "A")

        let date = Date(timeIntervalSince1970: 1_600_000_000.123)
        XCTAssertEqual(EChartsFormat.formatTime("yyyy-MM-dd", date, isUTC: true), "2020-09-13")
        XCTAssertEqual(EChartsTime.format(date, "{HH}:{mm} {MMMM}", isUTC: true, lang: "EN"), "12:26 September")
        XCTAssertEqual(EChartsTime.parse("2020-09-13T12:26:40Z"), Date(timeIntervalSince1970: 1_600_000_000))
        XCTAssertNil(EChartsTime.parse("no date"))
        XCTAssertEqual(EChartsTime.roundTime(date, "hour", isUTC: true), Date(timeIntervalSince1970: 1_599_998_400))

        XCTAssertEqual(EChartsNumber.linearMap(5, [0, 10], [100, 200]), 150)
        XCTAssertEqual(EChartsNumber.round(1.23456, 2), 1.23)
        XCTAssertEqual(EChartsNumber.roundToString(1.5, 3), "1.500")
        XCTAssertEqual(EChartsNumber.asc([3, 1, 2]), [1, 2, 3])
        XCTAssertEqual(EChartsNumber.getPrecision(0.125), 3)
        XCTAssertEqual(EChartsNumber.quantityExponent(1234), 3)
        XCTAssertEqual(EChartsNumber.quantityExponent(.nan), 0)
        XCTAssertEqual(EChartsNumber.quantityExponent(.infinity), 0)
        XCTAssertEqual(EChartsNumber.getPercentWithPrecision([1, 1, 1], 0, 2), 33.34)
        XCTAssertEqual(EChartsNumber.parsePercent("20%", 50), 10)
        XCTAssertEqual(EChartsNumber.nice(47), 50)
        XCTAssertTrue(EChartsNumber.isNumeric("12"))
        XCTAssertTrue(EChartsNumber.numericToNumber("12px").isNaN)

        XCTAssertEqual(EChartsColor.parse("rgba(1,2,3,0.5)"), [1, 2, 3, 0.5])
        XCTAssertEqual(EChartsColor.toHex("red"), "ff0000")
        XCTAssertNil(EChartsColor.lift("no color", 0.1))
        let turn: EChartsFunction = { ($0[0] as? Double ?? 0) + 180 }
        XCTAssertEqual(EChartsColor.modifyHSL("#f00", h: turn), "rgba(0,255,255,1)")
        XCTAssertEqual(EChartsColor.lerp(0.5, ["#000", "#fff", "red"]), "rgba(255,255,255,1)")

        let rect: [String: Any] = ["x": 0, "y": 0, "width": 10, "height": 10]
        let clipped = EChartsGraphic.clipRectByRect(["x": -5, "y": 2, "width": 20, "height": 20], rect)
        XCTAssertEqual(clipped, ["x": 0, "y": 2, "width": 10, "height": 8])
        XCTAssertNil(EChartsGraphic.clipRectByRect(["x": 50, "y": 2, "width": 20, "height": 20], rect))
        XCTAssertEqual(EChartsGraphic.clipPointsByRect([[5, 5], [30, -4]], rect), [[5, 5], [10, 0]])

        let width = EChartsPlatform.measureText("some text", font: "20px sans-serif")
        XCTAssertGreaterThan(width, 50)
        XCTAssertEqual(EChartsFormat.getTextRect("some text", font: "20px sans-serif")["width"], width)
        let cut = EChartsFormat.truncateText("some text", containerWidth: width / 2, font: "20px sans-serif")
        XCTAssertTrue(cut.hasPrefix("so") && cut.hasSuffix("..."), cut)
        XCTAssertLessThanOrEqual(EChartsPlatform.measureText(cut, font: "20px sans-serif"), width / 2)
    }

    func testAShapeAndACustomSeriesAreRegistered() throws {
        let captured = Captured()
        let chart = try make(captured)
        defer { chart.dispose() }
        EChartsGraphic.registerShape("testTriangle", shape: ["x": 0, "y": 0, "size": 40]) { path, shape in
            guard let x = shape["x"] as? Double, let y = shape["y"] as? Double, let size = shape["size"] as? Double else {
                return XCTFail("\(shape)")
            }
            path.moveTo(x, y)
            path.lineTo(x + size, y + size)
            path.lineTo(x - size, y + size)
            path.closePath()
        }
        EChartsChart.registerCustomSeries("testTriangles") { arguments in
            let api = arguments[1] as? [String: Any] ?? [:]
            let point = api.call("coord", [api.call("value", 0), api.call("value", 1)]) as? [Double] ?? [0, 0]
            return [
                "type": "testTriangle", "shape": ["x": point[0], "y": point[1]],
                "style": ["fill": EChartsGraphic.linearGradient(0, 0, 0, 1, [(0, "#ff0000"), (1, "#ff0000")])]
            ] as [String: Any]
        }
        var option = bars
        option["series"] = [["type": "custom", "data": [3, 1, 2], "renderItem": "testTriangles"] as [String: Any]]
        chart.setOption(option)
        runFrames(chart)
        let top = try XCTUnwrap(chart.convertToPixel(finder: ["seriesIndex": 0], value: [0, 3]) as? [Double])
        let image = try XCTUnwrap(captured.images.last)
        XCTAssertEqual(pixel(image, top[0], top[1] + 30), [255, 0, 0, 255])
        XCTAssertNotEqual(pixel(image, top[0] - 30, top[1] + 5), [255, 0, 0, 255])
    }

    /// Red, green, blue and alpha of a pixel
    private func pixel(_ image: CGImage, _ x: Double, _ y: Double) -> [UInt8] {
        var bytes = [UInt8](repeating: 0, count: 4)
        let context = CGContext(
            data: &bytes, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        )
        let size = CGSize(width: image.width, height: image.height)
        context?.draw(image, in: CGRect(origin: CGPoint(x: -x.rounded(), y: y.rounded() - size.height + 1), size: size))
        return bytes
    }

    func testAFingerHitsASmallSymbol() throws {
        let chart = try make(Captured())
        defer { chart.dispose() }
        XCTAssertFalse(chart.useCoarsePointer, "a Mac has a mouse")
        chart.setOption([
            "animation": false, "xAxis": ["min": 0, "max": 10], "yAxis": ["min": 0, "max": 10],
            "series": [["type": "scatter", "symbolSize": 4, "data": [[5, 5]]] as [String: Any]]
        ])
        runFrames(chart)
        var clicks = 0
        chart.on("click") { _ in clicks += 1 }
        let point = try XCTUnwrap(chart.convertToPixel(finder: ["seriesIndex": 0], value: [5, 5]) as? [Double])
        click(chart, point[0] + 12, point[1])
        XCTAssertEqual(clicks, 0)
        chart.useCoarsePointer = true
        click(chart, point[0] + 12, point[1])
        XCTAssertEqual(clicks, 1)
        chart.pointerSize = 10
        click(chart, point[0] + 12, point[1])
        XCTAssertEqual(clicks, 1, "too far for this size")
    }

    func testAFeatureOfTheToolboxMarksItsButton() throws {
        let chart = try make(Captured())
        defer { chart.dispose() }
        var marked = false
        let onclick: EChartsFunction = { arguments in
            marked.toggle()
            let this = arguments[3] as? [String: Any]
            (this?["model"] as? [String: Any])?.call("setIconStatus", arguments[2], marked ? "emphasis" : "normal")
            return nil
        }
        let tool: [String: Any] = ["show": true, "title": "Tool", "icon": "M0,0L10,0L10,10L0,10Z", "onclick": onclick]
        let toolbox: [String: Any] = ["left": 0, "top": 0, "itemSize": 20, "padding": 0, "feature": ["myTool": tool]]
        chart.setOption(["animation": false, "toolbox": toolbox])
        runFrames(chart)
        func status() -> String? {
            let toolbox = (chart.option?["toolbox"] as? [[String: Any]])?.first
            let tool = (toolbox?["feature"] as? [String: Any])?["myTool"] as? [String: Any]
            return (tool?["iconStatus"] as? [String: Any])?["myTool"] as? String
        }
        click(chart, 10, 10)
        XCTAssertEqual(status(), "emphasis")
        click(chart, 10, 10)
        XCTAssertEqual(status(), "normal")
    }

    func testAnEventBecomesAnAction() throws {
        let chart = try make(Captured())
        defer { chart.dispose() }
        let action = chart.makeActionFromEvent(["type": "legendselectchanged", "name": "a"])
        XCTAssertEqual(action as? [String: String], ["type": "legendToggleSelect", "name": "a"])
    }

    func testAViewCanHaveItsOwnPixelsPerPoint() throws {
        let view = EChartsView(frame: CGRect(x: 0, y: 0, width: 100, height: 80))
        defer { view.dispose() }
        view.devicePixelRatio = 3
        XCTAssertEqual(view.chart?.devicePixelRatio, 3)
        view.devicePixelRatio = nil
        XCTAssertNotEqual(view.chart?.devicePixelRatio, 3)
    }

    /// A new chart wants frames before its view can listen.
    func testAViewDrivesItsAnimation() throws {
        let view = EChartsView(frame: CGRect(x: 0, y: 0, width: 100, height: 80))
        defer { view.dispose() }
        let chart = try XCTUnwrap(view.chart)
        var option = bars
        option["animationDuration"] = 100
        chart.setOption(option)
        XCTAssertTrue(chart.wantsFrames)
        let end = Date(timeIntervalSinceNow: 5)
        while chart.wantsFrames, Date() < end { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
        XCTAssertFalse(chart.wantsFrames, "nobody drew the frames")
        XCTAssertNotNil(view.layer?.contents)
    }

    func testAFunctionOfAnArgumentThatIsCalledTooLateReturnsNothing() throws {
        let before = EChartsPlatform.log
        defer { EChartsPlatform.log = before }
        var logs: [String] = []
        EChartsPlatform.log = { logs.append($0) }
        let chart = try make(Captured())
        var saved: EChartsFunction?
        let renderItem: EChartsFunction = { arguments in
            saved = (arguments[1] as? [String: Any])?["value"] as? EChartsFunction
            XCTAssertNotNil(saved?([1]))
            return nil
        }
        var option = bars
        option["series"] = [["type": "custom", "data": [3], "renderItem": renderItem] as [String: Any]]
        chart.setOption(option)
        runFrames(chart)
        XCTAssertEqual(logs, [])
        XCTAssertNil(try XCTUnwrap(saved)([1]))
        XCTAssertEqual(logs.count, 1)
        chart.dispose()
        XCTAssertNil(try XCTUnwrap(saved)([1]))
    }

    func testDuringChangesItsElement() throws {
        let chart = try make(Captured())
        defer { chart.dispose() }
        var last = 0.0
        let during: EChartsFunction = { arguments in
            guard let api = arguments[0] as? [String: Any] else { return nil }
            last = api.call("getTransform", "x") as? Double ?? 0
            api.call("setShape", "width", 20 + last)
            XCTAssertEqual(api.call("getShape", "width") as? Double, 20 + last)
            return nil
        }
        let renderItem: EChartsFunction = { _ in
            [
                "type": "rect", "x": 100, "shape": ["x": 10, "y": 10, "width": 20, "height": 20],
                "enterFrom": ["x": 0], "enterAnimation": ["duration": 100], "during": during
            ] as [String: Any]
        }
        chart.setOption([
            "xAxis": [:] as [String: Any], "yAxis": [:] as [String: Any],
            "series": ["type": "custom", "data": [1], "renderItem": renderItem] as [String: Any]
        ])
        let end = Date(timeIntervalSinceNow: 2)
        while last < 100, Date() < end { chart.frame() }
        XCTAssertEqual(last, 100)
    }

    func testTheCallbackOfATooltipShowsAContentLater() throws {
        let captured = Captured()
        let chart = try make(captured)
        var given: (ticket: Any, callback: EChartsFunction)?
        var option = bars
        option["tooltip"] = ["formatter": { arguments in
            if arguments.count > 2, let callback = arguments[2] as? EChartsFunction { given = (arguments[1], callback) }
            return "loading"
        } as EChartsFunction]
        chart.setOption(option)
        runFrames(chart)
        let pixel = try XCTUnwrap(chart.convertToPixel(finder: ["seriesIndex": 0], value: [0, 1.5]) as? [Double])
        chart.mouseMoved(x: pixel[0], y: pixel[1])
        runFrames(chart)
        chart.frame()
        let (ticket, callback) = try XCTUnwrap(given)
        let painted = captured.images.count
        XCTAssertNil(callback([ticket, "a much longer text than before"]))
        runFrames(chart)
        XCTAssertGreaterThan(captured.images.count, painted, "the new content was painted")
        chart.dispose()
    }

    func testAnOptionCanBeSetAgainWithItsFunctions() throws {
        let chart = try make(Captured())
        defer { chart.dispose() }
        var calls = 0
        let formatter: EChartsFunction = { _ in
            calls += 1
            return "L"
        }
        var option = bars
        option["xAxis"] = ["data": ["a", "b", "c"], "axisLabel": ["formatter": formatter]] as [String: Any]
        chart.setOption(option)
        runFrames(chart)
        let registered = CallbackRegistry.count
        for _ in 0..<3 {
            calls = 0
            chart.setOption(try XCTUnwrap(chart.option), notMerge: true)
            runFrames(chart)
            XCTAssertGreaterThan(calls, 2)
            XCTAssertEqual(CallbackRegistry.count, registered, "the function that was replaced is forgotten")
        }
    }

    func testNumbersThatJSONDoesNotHave() throws {
        let chart = try make(Captured())
        defer { chart.dispose() }
        chart.setOption([
            "xAxis": ["type": "category"], "yAxis": ["max": Double.infinity],
            "series": ["type": "line", "data": [1, Double.nan, 3, -Double.infinity]] as [String: Any]
        ])
        let option = try XCTUnwrap(chart.option)
        XCTAssertEqual((option["yAxis"] as? [[String: Any]])?.first?["max"] as? Double, .infinity)
        let data = try XCTUnwrap((option["series"] as? [[String: Any]])?.first?["data"] as? [Double])
        XCTAssertTrue(data[1].isNaN)
        XCTAssertEqual(data[3], -.infinity)
    }

    func testTheEventOfAnElementAndTheEventsOfTheCanvas() throws {
        let chart = try make(Captured())
        chart.setOption(bars)
        runFrames(chart)
        let bar = try XCTUnwrap(chart.convertToPixel(finder: ["seriesIndex": 0], value: [0, 1.5]) as? [Double])
        var events: [[String: Any]] = []
        var onCanvas: [[String: Any]] = []
        var outs = 0
        chart.on("click") { events.append($0["event"] as? [String: Any] ?? [:]) }
        chart.zr.on("click") { onCanvas.append($0) }
        chart.zr.on("globalout") { _ in outs += 1 }

        click(chart, bar[0], bar[1])
        click(chart, 398, 2)
        chart.mouseExited(x: 401, y: 2)
        XCTAssertEqual(events.count, 1)
        XCTAssertEqual(events[0]["type"] as? String, "click")
        XCTAssertEqual(events[0]["which"] as? Int, 1)
        XCTAssertEqual([events[0]["offsetX"] as? Double, events[0]["offsetY"] as? Double], bar)
        XCTAssertEqual(onCanvas.count, 2)
        XCTAssertNotNil(onCanvas[0]["target"])
        XCTAssertNil(onCanvas[1]["target"])
        XCTAssertEqual(onCanvas[1]["offsetX"] as? Double, 398)
        XCTAssertEqual(outs, 1)

        chart.zr.off("click")
        click(chart, bar[0], bar[1])
        XCTAssertEqual([events.count, onCanvas.count], [2, 2], "the events of the chart stay")
        chart.dispose()
    }

    func testTheSizeAndClear() throws {
        let chart = try make(Captured())
        chart.setOption(bars)
        XCTAssertEqual([chart.width, chart.height, chart.devicePixelRatio], [400, 300, 1])
        chart.resize(width: 500, height: 200, scale: 2)
        XCTAssertEqual([chart.width, chart.height, chart.devicePixelRatio], [500, 200, 2])
        XCTAssertEqual(chart.getVisual(finder: ["seriesIndex": 0], visualType: "color") as? String, "#5070dd")
        chart.clear()
        XCTAssertEqual((chart.option?["series"] as? [Any])?.count, 0)
        chart.dispose()
        XCTAssertEqual(chart.width, 0)
        chart.clear()
    }

    func testAMapAndAThemeAreRegistered() throws {
        func region(_ name: String, _ x: Double) -> [String: Any] {
            let square = [[[x, 0], [x + 10, 0], [x + 10, 10], [x, 10], [x, 0]]]
            return ["type": "Feature", "properties": ["name": name],
                    "geometry": ["type": "Polygon", "coordinates": square] as [String: Any]]
        }
        EChartsChart.registerMap("test-squares", [
            "type": "FeatureCollection", "features": [region("west", 0), region("east", 10)]
        ])
        let geoJSON = EChartsChart.getMap("test-squares")?["geoJSON"] as? [String: Any]
        XCTAssertEqual((geoJSON?["features"] as? [Any])?.count, 2)
        XCTAssertNil(EChartsChart.getMap("nowhere"))
        EChartsChart.registerMap("test-svg", ["svg": """
            <svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 200 100'><rect width='200' height='100' fill='#eee'/>
            <rect name='seat' x='20' y='20' width='40' height='40'/></svg>
            """])
        EChartsChart.registerTheme("test-theme", ["color": ["#123456"]])

        let chart = try XCTUnwrap(EChartsChart(width: 400, height: 300, scale: 1, theme: "test-theme"))
        defer { chart.dispose() }
        chart.setOption(["geo": ["map": "test-squares"], "series": ["type": "pie", "data": [1]] as [String: Any]])
        let color = chart.getVisual(finder: ["seriesIndex": 0, "dataIndex": 0], visualType: "color")
        XCTAssertEqual(color as? String, "#123456")
        let west = try XCTUnwrap(chart.convertToPixel(finder: "geo", value: "west") as? [Double])
        let east = try XCTUnwrap(chart.convertToPixel(finder: "geo", value: "east") as? [Double])
        XCTAssertLessThan(west[0], east[0])

        let map = try JSONSerialization.data(withJSONObject: ["type": "FeatureCollection", "features": [region("only", 0)]])
        EChartsChart.registerMap("test-json", json: String(decoding: map, as: UTF8.self))
        chart.setOption(["geo": ["map": "test-json"]])
        XCTAssertNotNil(chart.convertToPixel(finder: "geo", value: "only") as? [Double])

        chart.setOption(["geo": ["map": "test-svg", "left": 0, "right": 0, "top": 50, "bottom": 50] as [String: Any]])
        XCTAssertEqual(chart.convertToPixel(finder: "geo", value: "seat") as? [Double], [80, 130])
    }

    func testTheFunctionsOfAChartAreForgottenWithIt() throws {
        final class Resource {}
        weak var ofOption: Resource?
        weak var ofItem: Resource?
        weak var ofEvent: Resource?
        let registered = CallbackRegistry.count
        try autoreleasepool {
            let chart = try make(Captured())
            let (option, item, event) = (Resource(), Resource(), Resource())
            (ofOption, ofItem, ofEvent) = (option, item, event)
            chart.on("click") { _ in _ = event }
            let during: EChartsFunction = { _ in
                _ = item
                return nil
            }
            let renderItem: EChartsFunction = { _ in
                _ = option
                return ["type": "rect", "shape": ["width": 9, "height": 9], "during": during] as [String: Any]
            }
            chart.setOption([
                "xAxis": [:] as [String: Any], "yAxis": [:] as [String: Any], "tooltip": [:] as [String: Any],
                "series": ["type": "custom", "data": [1, 2], "renderItem": renderItem] as [String: Any]
            ])
            runFrames(chart)
            XCTAssertEqual(CallbackRegistry.count, registered + 3)
            chart.dispose()
        }
        XCTAssertEqual(CallbackRegistry.count, registered)
        XCTAssertNil(ofOption)
        XCTAssertNil(ofItem)
        XCTAssertNil(ofEvent)
    }

    func testAChartCanBeDisposedInItsCallback() throws {
        let chart = try make(Captured())
        chart.setOption(bars)
        runFrames(chart)
        let bar = try XCTUnwrap(chart.convertToPixel(finder: ["seriesIndex": 0], value: [0, 1.5]) as? [Double])
        chart.on("click") { _ in chart.dispose() }
        chart.mouseDown(x: bar[0], y: bar[1])
        chart.mouseUp(x: bar[0], y: bar[1])
        XCTAssertTrue(chart.isDisposed)
    }

    func testAppendedDataIsPaintedInTheNextFrames() throws {
        let captured = Captured()
        let chart = try make(captured)
        defer { chart.dispose() }
        let scatter: [String: Any] = ["type": "scatter", "symbolSize": 20, "itemStyle": ["color": "#ff0000"]]
        chart.setOption([
            "animation": false,
            "grid": ["left": 0, "top": 0, "right": 0, "bottom": 0],
            "xAxis": ["show": false, "min": 0, "max": 4], "yAxis": ["show": false, "min": 0, "max": 3],
            "series": [
                scatter.merging(["data": [[1, 1]]]) { $1 },
                scatter.merging(["data": EChartsTypedArray(), "dimensions": ["x", "y"]]) { $1 }
            ]
        ])
        runFrames(chart)
        func isPainted(_ x: Double, _ y: Double) throws -> Bool {
            let image = try XCTUnwrap(captured.images.last)
            let pixel = try XCTUnwrap(image.cropping(to: CGRect(x: x * 100, y: 300 - y * 100, width: 1, height: 1)))
            var bytes = [UInt8](repeating: 0, count: 4)
            let context = CGContext(data: &bytes, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                                    space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            context?.draw(pixel, in: CGRect(x: 0, y: 0, width: 1, height: 1))
            return bytes[0] > 200 && bytes[1] < 100
        }
        XCTAssertTrue(try isPainted(1, 1))
        XCTAssertFalse(try isPainted(2, 2))

        chart.appendData(seriesIndex: 0, data: [[2, 2]])
        chart.appendData(seriesIndex: 1, numbers: [3, 1, 3, 2])
        XCTAssertTrue(chart.wantsFrames)
        runFrames(chart)
        for (x, y) in [(1, 1), (2, 2), (3, 1), (3, 2)] {
            XCTAssertTrue(try isPainted(Double(x), Double(y)), "\(x), \(y)")
        }
    }

    func testEventsArriveAndCanBeTakenOff() throws {
        let captured = Captured()
        let chart = try make(captured)
        chart.setOption(bars)
        runFrames(chart)
        var clicks: [[String: Any]] = []
        let id = chart.on("click") { clicks.append($0) }

        let pixel = try XCTUnwrap(chart.convertToPixel(finder: ["seriesIndex": 0], value: [0, 1.5]) as? [Double])
        let tap = [(id: 1.0, x: pixel[0], y: pixel[1])]
        XCTAssertFalse(chart.touch(.began, touches: tap), "nothing drags a bar, so a scroll view may take the gesture")
        chart.touch(.ended, touches: tap)
        XCTAssertEqual(clicks.count, 1)
        XCTAssertEqual(clicks.first?["seriesIndex"] as? Double, 0)

        chart.off("click", id: id)
        chart.touch(.began, touches: tap)
        chart.touch(.ended, touches: tap)
        XCTAssertEqual(clicks.count, 1, "off unsubscribed")
        chart.dispose()
    }

    func testInputReportsWhetherTheChartUsedIt() throws {
        let captured = Captured()
        let chart = try make(captured)
        chart.setOption(bars)
        runFrames(chart)

        let pixel = try XCTUnwrap(chart.convertToPixel(finder: ["seriesIndex": 0], value: [0, 1.5]) as? [Double])
        XCTAssertFalse(chart.touch(.began, touches: [(id: 9, x: 398, y: 2)]), "empty space is for the scroll view")
        chart.touch(.cancelled, touches: [(id: 9, x: 398, y: 2)])
        XCTAssertFalse(chart.wheel(x: pixel[0], y: pixel[1], dx: 0, dy: -3, precise: false),
                       "nothing scrolls without roam")
        XCTAssertTrue(chart.containPixel(finder: ["gridIndex": 0], x: pixel[0], y: pixel[1]))
        XCTAssertFalse(chart.containPixel(finder: ["gridIndex": 0], x: 2, y: 2))
        chart.dispose()
    }

    /// A label is measured with another font until the app has loaded the right one.
    func testWidthsAreMeasuredAgainWhenAFontIsRegistered() {
        EChartsPlatform.install()
        let before = EChartsPlatform.measureWidth
        defer { EChartsPlatform.measureWidth = before }
        func width() -> Double? { return EChartsFormat.getTextRect("abc", font: "13px later-font")["width"] }
        EChartsPlatform.measureWidth = { text, _ in 7 * Double(text.count) }
        XCTAssertEqual(width(), 21)
        EChartsPlatform.measureWidth = { text, _ in 9 * Double(text.count) }
        XCTAssertEqual(width(), 21, "the core keeps the widths")
        NotificationCenter.default.post(
            name: kCTFontManagerRegisteredFontsChangedNotification as NSNotification.Name, object: nil
        )
        XCTAssertEqual(width(), 27)
    }

    func testTimersFireAndCancelThroughThePlatform() {
        EChartsPlatform.install()
        let fired = expectation(description: "the timer came back through the main queue")
        let before = EChartsPlatform.onTimer
        defer { EChartsPlatform.onTimer = before }
        var seen: [Double] = []
        EChartsPlatform.onTimer = { id in
            seen.append(id)
            fired.fulfill()
        }
        EChartsPlatform.schedule(id: 7, delay: 10)
        EChartsPlatform.schedule(id: 8, delay: 10)
        EChartsPlatform.cancel(id: 8)
        wait(for: [fired], timeout: 2)
        // The cancelled one stays silent.
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        XCTAssertEqual(seen, [7])
    }

    func testDisposalLeavesNothingBehind() throws {
        weak var leaked: EChartsChart?
        try autoreleasepool {
            let captured = Captured()
            let chart = try make(captured)
            chart.setOption(bars)
            runFrames(chart)
            chart.on("click") { _ in }
            leaked = chart
            chart.dispose()
        }
        XCTAssertNil(leaked, "a disposed chart deallocates")

        weak var leakedView: EChartsChart?
        autoreleasepool {
            let view = EChartsView(frame: CGRect(x: 0, y: 0, width: 300, height: 200))
            view.chart?.setOption(bars)
            leakedView = view.chart
            view.dispose()
        }
        XCTAssertNil(leakedView, "a disposed view lets go of its chart")
    }
}

#endif
