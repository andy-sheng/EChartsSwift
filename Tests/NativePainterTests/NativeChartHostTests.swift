import XCTest
import ZRenderKit
@testable import ApplePainterSupport
@testable import NativePainter
@testable import EChartsKit
import NativeRenderer

private let frame = CGRect(x: 0, y: 0, width: 400, height: 300)

/// A grid that leaves 50 points at each side.
private func barOption(_ data: [Double] = [1, 2, 3], animation: Bool = false) -> [String: Any] {
    return [
        "animation": animation,
        "grid": ["left": 50, "right": 50, "top": 50, "bottom": 50],
        "xAxis": ["type": "category", "data": ["a", "b", "c"]],
        "yAxis": [String: Any](),
        "series": [["type": "bar", "data": data]]
    ]
}

private func makeChart(_ host: NativeChartHost, dpr: Double? = 1) throws -> EChartsView {
    echarts.use([CanvasRenderer.self])
    var opts = EChartsInitOpts()
    opts.renderer = "canvas"
    opts.devicePixelRatio = dpr
    return try echarts.`init`(host, nil, opts)
}

private extension NativeChartHost {
    var ticks: Bool { frames?.isTicking ?? false }
}

private extension EChartsView {
    func gridRect() throws -> LayoutRect {
        let grid = try XCTUnwrap(ec.getModel()?.getComponent("grid") as? GridModel)
        return try XCTUnwrap(grid.coordinateSystem as? Grid).getRect()
    }

    /// The texts on the screen, those of the tooltip included.
    var texts: [String] {
        return zr.storage.getDisplayList(true).compactMap { ($0 as? TSpan)?.tspanStyle?.text }
    }

    func firstValue() -> Double? {
        return ec.getModel()?.getSeriesByIndex(0)?.getData().get("y", 0) as? Double
    }

    /// How often the chart is laid out again while `work` runs.
    func updates(during work: () -> Void) -> Int {
        var updates = 0
        on("updated") { _ in updates += 1 }
        work()
        off("updated")
        return updates
    }
}

/// A chart in the public host: ``echarts.`init`(NativeChartHost(frame:))``.
final class NativeChartHostTests: XCTestCase {

    // MARK: Attaching

    private final class PlainPainter: PainterBase {
        func refresh(_ displayList: [Displayable]) {}
        func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) {}
        func clear() {}
        func getWidth() -> Double { return 10 }
        func getHeight() -> Double { return 10 }
        func dispose() {}
    }

    func testAHostShowsOneSceneAtATime() throws {
        let host = NativeChartHost(frame: frame)
        XCTAssertEqual(host.width, 400)
        XCTAssertEqual(host.height, 300)
        XCTAssertNotNil(host.handlerProxy)

        let plain = ZRenderKit.`init`(nil, nil, painter: PlainPainter(), proxy: nil)
        defer { plain.dispose() }
        XCTAssertThrowsError(try host.attach(plain)) {
            XCTAssertEqual($0 as? NativeChartHostError, .requiresLayerHostedPainter)
        }

        let first = try makeChart(host)
        XCTAssertTrue(first === (try makeChart(host)), "init again returns the chart of the host")
        let other = ZRenderKit.`init`(
            nil, nil, painter: CALayerPainter(size: frame.size, dpr: 1), proxy: NativeHandlerProxy()
        )
        defer { other.dispose() }
        XCTAssertThrowsError(try host.attach(other)) {
            XCTAssertEqual($0 as? NativeChartHostError, .alreadyAttached)
        }
        host.detach(other)   // not its own
        XCTAssertTrue(host.ticks)

        // A disposed chart leaves the host free for the next one, which gets input and frames.
        first.dispose()
        XCTAssertNil(host.frames)
        let second = try makeChart(host)
        defer { second.dispose() }
        XCTAssertFalse(second === first)
        XCTAssertTrue(host.ticks)
        second.setOption(barOption())
        var clicks = 0
        second.on("click", "series.bar") { _ in clicks += 1 }
        host.input.pressed(NativeInputAdapter.Sample(x: 200, y: 200), which: NativeInputAdapter.Button.left)
        host.input.released(NativeInputAdapter.Sample(x: 200, y: 200), which: NativeInputAdapter.Button.left)
        XCTAssertEqual(clicks, 1)
    }

    /// `echarts.init` returns the chart of a host that is in use. The other two ways to get a scene throw, and
    /// must leave the first one as it is.
    func testARefusedSecondSceneDoesNotTakeTheInput() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host)
        defer { chart.dispose() }
        chart.setOption(barOption())
        XCTAssertThrowsError(try EChartsView(host, nil, nil))
        XCTAssertThrowsError(try ZRenderKit.`init`(host, ZRenderInitOpt()))
        var clicks = 0
        chart.on("click", "series.bar") { _ in clicks += 1 }
        host.input.pressed(NativeInputAdapter.Sample(x: 200, y: 200), which: NativeInputAdapter.Button.left)
        host.input.released(NativeInputAdapter.Sample(x: 200, y: 200), which: NativeInputAdapter.Button.left)
        XCTAssertEqual(clicks, 1)
    }

    /// Layout has to use the widths of the glyphs that will be drawn, from the first chart on.
    func testTextIsMeasuredWithTheFontsOfTheSystem() {
        _ = NativeChartHost(frame: frame)
        let font = "normal normal 12px sans-serif"
        XCTAssertEqual(
            platformApi.measureText("illicit film", font).width, nativeMeasureTextWidth("illicit film", font)
        )
    }

    // MARK: Size

    func testTheChartFollowsTheSizeOfTheHost() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host)
        defer { chart.dispose() }
        chart.setOption(barOption())
        XCTAssertEqual(try chart.gridRect().width, 300)

        host.frame.size = CGSize(width: 800, height: 600)
        chart.resize()
        XCTAssertEqual(try chart.gridRect().width, 700)
        XCTAssertEqual(try chart.gridRect().height, 500)
        let painter = try XCTUnwrap(chart.zr.painter as? CALayerPainter)
        XCTAssertEqual(painter.rootLayer.frame, CGRect(x: 0, y: 0, width: 800, height: 600))
        chart.zr.flush()
        XCTAssertEqual(try contents(painter).width, 800)
        XCTAssertEqual(chart.updates(during: { chart.resize() }), 0)

        host.frame.size = CGSize(width: 0, height: 600)
        chart.resize()
        XCTAssertEqual(try chart.gridRect().width, 700, "a collapsed view keeps its chart")
    }

    /// As with the `width` and `height` of a web chart, which `resize()` does not forget.
    func testAGivenSizeStays() throws {
        echarts.use([CanvasRenderer.self])
        let host = NativeChartHost(frame: frame)
        var opts = EChartsInitOpts()
        opts.width = 200
        let chart = try echarts.`init`(host, nil, opts)
        defer { chart.dispose() }
        chart.setOption(barOption())
        host.frame.size = CGSize(width: 800, height: 600)
        chart.resize()
        XCTAssertEqual(chart.getWidth(), 200)
        XCTAssertEqual(chart.getHeight(), 600)
        var size = ZRenderResizeOpt()
        size.height = 100
        chart.resize(size)
        host.frame.size = CGSize(width: 700, height: 500)
        chart.resize()
        XCTAssertEqual(chart.getWidth(), 200)
        XCTAssertEqual(chart.getHeight(), 100)
    }

    func testRemovedSeriesLeaveNoGeometryBehind() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host)
        defer { chart.dispose() }
        let axes: [String: Any] = ["animation": false, "xAxis": ["type": "value"], "yAxis": ["type": "value"]]
        let points = (0..<3000).map { [Double($0), Double($0 % 7)] }
        chart.setOption(axes.merging(["series": [
            ["type": "scatter", "large": true, "largeThreshold": 100, "symbolSize": 8, "data": points] as [String: Any],
            ["type": "line", "data": points] as [String: Any]
        ]]) { $1 })
        chart.zr.flush()
        let painter = try XCTUnwrap(chart.zr.painter as? CALayerPainter)
        let count = painter._geometryCache.count
        chart.setOption(axes.merging(["series": [Any]()]) { $1 }, notMerge: true)
        chart.zr.flush()
        XCTAssertLessThan(painter._geometryCache.count, count)
        let elements = chart.zr.storage.getDisplayList(true).filter { $0 is Path }.count
        XCTAssertLessThanOrEqual(painter._geometryCache.count, elements)
    }

    // MARK: Actions, events

    func testActionsAndEvents() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host)
        defer { chart.dispose() }
        chart.setOption([
            "animation": false, "legend": [String: Any](),
            "series": [["type": "pie", "data": [["name": "p", "value": 1], ["name": "q", "value": 2]]]]
        ])
        func toggle(_ name: String) {
            var payload = Payload(type: "legendToggleSelect")
            payload.other["name"] = name
            chart.dispatchAction(payload)
        }
        var selected: [String: Any]?
        chart.on("legendselectchanged") { selected = $0["selected"] as? [String: Any] }
        toggle("p")
        XCTAssertEqual(selected?["p"] as? Bool, false)
        XCTAssertEqual(selected?["q"] as? Bool, true)

        selected = nil
        chart.off("legendselectchanged")
        toggle("p")
        XCTAssertNil(selected)
    }

    // MARK: Frames

    func testAFinishedChartTakesNoFrames() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host)
        defer { chart.dispose() }
        var option = barOption(animation: true)
        option["animationDuration"] = 100
        chart.setOption(option)
        XCTAssertTrue(host.ticks)
        XCTAssertTrue(spin { !host.ticks })
        XCTAssertTrue(chart.zr.animation.isFinished())

        chart.setOption(["series": [["type": "bar", "data": [3, 2, 1]]]])
        XCTAssertTrue(host.ticks)
        XCTAssertTrue(spin { !host.ticks })
        XCTAssertEqual(chart.firstValue(), 3)
    }

    func testInputWakesTheClock() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host)
        defer { chart.dispose() }
        chart.setOption(barOption())
        XCTAssertTrue(spin { !host.ticks })
        var moves = 0
        _ = chart.zr.on("mousemove", { _, _ in moves += 1; return nil })
        for x in [198.0, 199, 200] {
            host.input.moved(NativeInputAdapter.Sample(x: x, y: 200), which: NativeInputAdapter.Button.none)
        }
        XCTAssertEqual(moves, 0)
        XCTAssertTrue(host.ticks)
        XCTAssertTrue(spin { moves > 0 })
        XCTAssertEqual(moves, 1, "one move per frame")
        XCTAssertTrue(spin { !host.ticks })
    }

    // MARK: Lifetime

    private func everyOwner() -> [String: Any] {
        return [
            "animation": true, "tooltip": ["trigger": "axis"], "legend": [String: Any](),
            "toolbox": ["feature": ["saveAsImage": [String: Any]()]],
            "dataZoom": [["type": "inside"], ["type": "slider"]],
            "xAxis": ["type": "category", "data": ["a", "b", "c"]], "yAxis": [String: Any](),
            "series": [
                ["type": "line", "data": [1, 2, 3]],
                ["type": "graph", "layout": "none", "roam": true, "data": [["name": "n", "x": 1, "y": 1]]],
                ["type": "effectScatter", "data": [1, 2, 3]]
            ]
        ]
    }

    /// The app holds the chart, the chart holds the host as its `dom`, and the host does not hold the chart.
    func testTheHostIsReleasedWithItsChart() throws {
        weak var host: NativeChartHost?
        weak var chart: EChartsView?
        weak var ec: ECharts?
        weak var zr: ZRender?
        weak var frames: AnimationLoop?
        try autoreleasepool {
            let view = NativeChartHost(frame: frame)
            let owned = try makeChart(view)
            owned.setOption(everyOwner())
            owned.on("click") { _ in }
            view.frame.size = CGSize(width: 300, height: 200)
            owned.resize()
            _ = spin(0.05) { false }
            host = view; chart = owned; ec = owned.ec; zr = owned.zr; frames = view.frames
            XCTAssertNotNil(frames)
        }
        XCTAssertNil(chart)
        XCTAssertNil(ec)
        XCTAssertNil(zr)
        XCTAssertNil(frames)
        XCTAssertNil(host)
    }

    func testDisposeEndsEverything() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host)
        chart.setOption(everyOwner())
        let painter = try XCTUnwrap(chart.zr.painter as? CALayerPainter)
        XCTAssertNotNil(painter.rootLayer.superlayer)
        chart.dispose()
        XCTAssertTrue(chart.isDisposed())
        XCTAssertNil(host.frames)
        XCTAssertNil(painter.rootLayer.superlayer)
        XCTAssertNil(painter.storage)
        // The host may still be in the hierarchy, and the chart may still be called.
        host.input.moved(NativeInputAdapter.Sample(x: 200, y: 200), which: NativeInputAdapter.Button.none)
        host.input.pressed(NativeInputAdapter.Sample(x: 200, y: 200), which: NativeInputAdapter.Button.left)
        chart.resize()
        chart.dispose()
        XCTAssertNil(host.frames)
    }

    func testAnEventHandlerMayDisposeTheChart() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host)
        chart.setOption(barOption(animation: true))
        chart.on("rendered") { [weak chart] _ in chart?.dispose() }
        XCTAssertTrue(spin { chart.isDisposed() })
        XCTAssertNil(host.frames)
    }
}

#if canImport(AppKit) && !canImport(UIKit)
import AppKit

/// The host in a window, with real events.
final class NativeChartHostWindowTests: XCTestCase {

    private final class ScaledWindow: NSWindow {
        var scale: CGFloat = 1
        override var backingScaleFactor: CGFloat { return scale }
    }

    private var window: ScaledWindow!

    override func setUp() {
        super.setUp()
        _ = NSApplication.shared
        window = ScaledWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
    }

    override func tearDown() {
        window = nil
        super.tearDown()
    }

    private func event(_ type: NSEvent.EventType, _ x: Double, _ y: Double) throws -> NSEvent {
        return try XCTUnwrap(NSEvent.mouseEvent(
            with: type, location: NSPoint(x: x, y: 300 - y), modifierFlags: [], timestamp: 0,
            windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1
        ))
    }

    func testHoverAndClickReachTheChart() throws {
        let host = NativeChartHost(frame: frame)
        window.contentView = host
        let chart = try makeChart(host)
        defer { chart.dispose() }
        var option = barOption()
        option["tooltip"] = ["trigger": "axis", "transitionDuration": 0]
        chart.setOption(option)
        XCTAssertTrue(spin { !host.ticks })
        let before = chart.texts

        host.mouseMoved(with: try event(.mouseMoved, 200, 200))
        XCTAssertTrue(spin { chart.texts.count > before.count }, "the tooltip of the middle bar")

        var clicked: ECEventParams?
        chart.on("click", "series.bar") { clicked = $0 }
        host.mouseDown(with: try event(.leftMouseDown, 200, 200))
        host.mouseUp(with: try event(.leftMouseUp, 200, 200))
        XCTAssertEqual(clicked?.dataIndex, 1)
        XCTAssertEqual(clicked?.name, "b")

        host.mouseExited(with: try event(.mouseMoved, 200, 200))
        XCTAssertTrue(spin { chart.texts.count == before.count }, "the tooltip is gone")
        XCTAssertTrue(spin { !host.ticks })
    }

    func testTheRightButtonIsNotAClick() throws {
        let host = NativeChartHost(frame: frame)
        window.contentView = host
        let chart = try makeChart(host)
        defer { chart.dispose() }
        chart.setOption(barOption())
        var log: [String] = []
        for name in ["mousedown", "contextmenu", "mouseup", "click"] {
            _ = chart.zr.on(name, { _, _ in log.append(name); return nil })
        }
        host.rightMouseDown(with: try event(.rightMouseDown, 200, 200))
        host.rightMouseUp(with: try event(.rightMouseUp, 200, 200))
        XCTAssertEqual(log, ["mousedown", "contextmenu", "mouseup"])
    }

    func testTheScaleIsThatOfTheScreen() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host, dpr: nil)
        defer { chart.dispose() }
        chart.setOption(barOption())
        let painter = try XCTUnwrap(chart.zr.painter as? CALayerPainter)
        window.scale = 3
        window.contentView?.addSubview(host)
        XCTAssertEqual(host.devicePixelRatio, 3)
        XCTAssertEqual(painter.dpr, 3)
        XCTAssertEqual(painter.surfaceSize, frame.size)
        chart.zr.flush()
        XCTAssertEqual(try contents(painter).width, 1200)
        XCTAssertEqual(try chart.gridRect().width, 300)
        chart.resize()
        XCTAssertEqual(painter.dpr, 3)

        window.scale = 1
        host.viewDidChangeBackingProperties()
        XCTAssertEqual(painter.dpr, 1)
    }

    func testAGivenScaleStays() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host, dpr: 5)
        defer { chart.dispose() }
        window.scale = 3
        window.contentView?.addSubview(host)
        host.viewDidChangeBackingProperties()
        XCTAssertEqual((chart.zr.painter as? CALayerPainter)?.dpr, 5)
    }

    func testNoFramesOutsideTheWindow() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host)
        defer { chart.dispose() }
        chart.setOption(barOption(animation: true))
        XCTAssertTrue(host.ticks, "a host that was never in a window can still be animated")
        window.contentView?.addSubview(host)
        XCTAssertTrue(host.ticks)
        host.removeFromSuperview()
        XCTAssertFalse(host.ticks)
        chart.setOption(barOption([3, 2, 1], animation: true))
        XCTAssertFalse(host.ticks)
        window.contentView?.addSubview(host)
        XCTAssertTrue(host.ticks)

        host.isHidden = true
        XCTAssertTrue(host.ticks, "an app may show the chart when `finished` arrives")
    }

    /// There may be no next frame before the app takes a picture.
    func testStatesOutsideTheWindow() throws {
        let host = NativeChartHost(frame: frame)
        let chart = try makeChart(host)
        defer { chart.dispose() }
        chart.setOption(barOption())
        window.contentView?.addSubview(host)
        let bar = try XCTUnwrap(chart.ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(1))
        func dispatch(_ type: String) {
            var payload = Payload(type: type)
            payload.other = ["seriesIndex": 0, "dataIndex": 1]
            chart.dispatchAction(payload)
        }
        dispatch("highlight")
        XCTAssertEqual(bar.currentStates, [], "in the next frame")
        host.removeFromSuperview()
        XCTAssertEqual(bar.currentStates, ["emphasis"])
        dispatch("downplay")
        XCTAssertEqual(bar.currentStates, [])
        window.contentView?.addSubview(host)
        dispatch("highlight")
        XCTAssertEqual(bar.currentStates, [])
    }

    /// A real scroll wheel `NSEvent` whose location maps to the view point (`x`, `y`).
    /// `NSEvent(cgEvent:)` carries no window, so `locationInWindow` is in screen coordinates
    /// (bottom-left origin) while `CGEvent.location` is top-left global; probe where (0, 0)
    /// lands and shift so the event hits that point of the borderless window at the screen origin.
    private func wheelEvent(_ x: Double, _ y: Double, lines: Int32) throws -> NSEvent {
        let cg = try XCTUnwrap(CGEvent(
            scrollWheelEvent2Source: nil, units: .line, wheelCount: 1, wheel1: lines, wheel2: 0, wheel3: 0
        ))
        cg.location = .zero
        let zero = try XCTUnwrap(NSEvent(cgEvent: cg)).locationInWindow
        cg.location = CGPoint(x: x - zero.x, y: zero.y - (300 - y))
        return try XCTUnwrap(NSEvent(cgEvent: cg))
    }

    /// `onmousewheel` of a `graphic` element fires for a wheel scrolled over the shape
    /// (https://github.com/andy-sheng/EChartsSwift/issues/5), and `onclick` keeps working.
    func testGraphicOnMouseWheelFires() throws {
        let host = NativeChartHost(frame: frame)
        window.contentView = host
        let chart = try makeChart(host)
        defer { chart.dispose() }
        var clicks = 0
        var wheels = 0
        var wheelDelta: Double?
        let onClick: GraphicElementEventCallback = { _, _ in clicks += 1 }
        let onWheel: GraphicElementEventCallback = { _, event in
            wheels += 1
            wheelDelta = event.wheelDelta
        }
        chart.setOption([
            "animation": false,
            "graphic": [[
                "type": "rect",
                "shape": ["x": 50.0, "y": 50.0, "width": 200.0, "height": 100.0],
                "style": ["fill": "#5470c6"],
                "onclick": onClick,
                "onmousewheel": onWheel
            ] as [String: Any]]
        ])
        chart.zr.flush()

        host.scrollWheel(with: try wheelEvent(100, 100, lines: 1))
        XCTAssertEqual(wheels, 1, "a wheel over the rect calls onmousewheel")
        XCTAssertNotEqual(wheelDelta ?? 0, 0)
        host.scrollWheel(with: try wheelEvent(320, 250, lines: 1))
        XCTAssertEqual(wheels, 1, "a wheel outside the rect does not")

        host.mouseDown(with: try event(.leftMouseDown, 100, 100))
        host.mouseUp(with: try event(.leftMouseUp, 100, 100))
        XCTAssertEqual(clicks, 1, "onclick still fires")
    }
}
#endif
