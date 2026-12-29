// The view of a chart with the touches, the trackpad and the mouse of iOS. scripts/test-ios.sh runs these tests.

#if canImport(UIKit)
import UIKit
@testable import ECharts
import XCTest

// Touches and recognizers as UIKit reports them: a test cannot create events.
private final class StubTouch: UITouch {
    var at: CGPoint
    var taps = 1
    init(_ x: Double, _ y: Double) {
        at = CGPoint(x: x, y: y)
        super.init()
    }
    override func location(in view: UIView?) -> CGPoint { return at }
    override var tapCount: Int { return taps }
}

private final class StubHover: UIHoverGestureRecognizer {
    var at = CGPoint.zero
    var phase = UIGestureRecognizer.State.changed
    override var state: UIGestureRecognizer.State { get { return phase } set { phase = newValue } }
    override func location(in view: UIView?) -> CGPoint { return at }
}

private final class StubScroll: UIPanGestureRecognizer {
    var distance = CGPoint.zero
    var phase = UIGestureRecognizer.State.changed
    /// The view asks whose recognizer it is.
    weak var owner: UIView?
    override var view: UIView? { return owner }
    override var state: UIGestureRecognizer.State { get { return phase } set { phase = newValue } }
    override func location(in view: UIView?) -> CGPoint { return CGPoint(x: 200, y: 150) }
    override func translation(in view: UIView?) -> CGPoint { return distance }
    override func setTranslation(_ translation: CGPoint, in view: UIView?) { distance = translation }
}

private final class StubPinch: UIPinchGestureRecognizer {
    var phase = UIGestureRecognizer.State.changed
    override var state: UIGestureRecognizer.State { get { return phase } set { phase = newValue } }
    override func location(in view: UIView?) -> CGPoint { return CGPoint(x: 50, y: 50) }
}

final class EChartsViewUIKitTests: CoreTestCase {

    private var view: EChartsView!
    private var chart: EChartsChart!

    override func setUpWithError() throws {
        try super.setUpWithError()
        view = EChartsView(frame: CGRect(x: 0, y: 0, width: 400, height: 300))
        chart = try XCTUnwrap(view.chart)
        show([:])
    }

    override func tearDown() {
        view = nil
        chart = nil
        super.tearDown()
    }

    private func show(_ option: [String: Any]) {
        chart.setOption([
            "animation": false, "grid": ["top": 0, "bottom": 0], "yAxis": [:] as [String: Any],
            "xAxis": ["type": "category", "data": ["a", "b", "c"]], "series": [["type": "bar", "data": [1, 2, 3]]]
        ].merging(option) { $1 })
        runFrames(chart)
    }

    /// The events of the canvas since the last call. Moves wait for a frame.
    private func record(_ names: String...) -> () -> [String] {
        var log: [String] = []
        for name in names {
            chart.zr.on(name) { log.append("\(name) \($0["offsetX"] ?? "-"),\($0["offsetY"] ?? "-")") }
        }
        return { [unowned self] in
            runFrames(chart)
            defer { log = [] }
            return log
        }
    }

    // MARK: Touches

    func testATapIsAClick() {
        var log: [String] = []
        chart.on("click") { log.append("\($0["name"] ?? "-") \($0["dataIndex"] ?? "-")") }
        let touch = StubTouch(200, 250)
        view.touchesBegan([touch], with: nil)
        view.touchesEnded([touch], with: nil)
        XCTAssertEqual(log, ["b 1"])
    }

    func testTheSecondTapIsADoubleClick() {
        var log: [String] = []
        for name in ["click", "dblclick"] { chart.zr.on(name) { _ in log.append(name) } }
        for taps in 1...2 {
            let touch = StubTouch(10, 10)
            touch.taps = taps
            view.touchesBegan([touch], with: nil)
            view.touchesEnded([touch], with: nil)
        }
        XCTAssertEqual(log, ["click", "click", "dblclick"])
    }

    /// A drag scrolls the page, unless the chart uses it.
    func testAScrollViewWaitsForAChartThatIsDragged() {
        let page = UIPanGestureRecognizer()
        func drag() -> Bool {
            let touch = StubTouch(200, 150)
            view.touchesBegan([touch], with: nil)
            touch.at.x = 180
            view.touchesMoved([touch], with: nil)
            runFrames(chart)
            touch.at.x = 160
            view.touchesMoved([touch], with: nil)
            let mayScroll = view.gestureRecognizerShouldBegin(page)
            view.touchesEnded([touch], with: nil)
            XCTAssertTrue(view.gestureRecognizerShouldBegin(page), "the drag is over")
            return mayScroll
        }
        XCTAssertTrue(drag())
        show(["dataZoom": [["type": "inside", "start": 20, "end": 60]]])
        XCTAssertFalse(drag())
    }

    // MARK: Trackpad, mouse and Pencil

    func testAHoveringPointerMovesAndLeaves() {
        let log = record("mousemove", "mousedown", "globalout")
        let hover = StubHover()
        hover.at = CGPoint(x: 20, y: 30)
        hover.phase = .began
        view.hoverChanged(hover)
        XCTAssertEqual(log(), ["mousemove 20,30"])
        hover.at = CGPoint(x: 40, y: 50)
        hover.phase = .changed
        view.hoverChanged(hover)
        XCTAssertEqual(log(), ["mousemove 40,50"])
        hover.phase = .ended
        view.hoverChanged(hover)
        XCTAssertEqual(log().map { $0.split(separator: " ")[0] }, ["globalout"])
    }

    func testAScrollIsAWheel() {
        show(["dataZoom": [["type": "inside", "start": 20, "end": 60]]])
        var deltas: [Double] = []
        chart.zr.on("mousewheel") { deltas.append($0["wheelDelta"] as? Double ?? 0) }
        let scroll = StubScroll()
        scroll.owner = view
        scroll.distance = CGPoint(x: 0, y: 12)
        scroll.phase = .possible
        XCTAssertTrue(view.gestureRecognizerShouldBegin(scroll), "the chart uses it")
        XCTAssertEqual(scroll.distance, .zero, "delivered steps are not delivered again")
        scroll.phase = .changed
        scroll.distance = CGPoint(x: 0, y: -9)
        view.scrollChanged(scroll)
        XCTAssertEqual(deltas.count, 2)
        XCTAssertGreaterThan(deltas[0], 0)
        XCTAssertLessThan(deltas[1], 0)
        scroll.phase = .ended
        scroll.distance = CGPoint(x: 0, y: 5)
        view.scrollChanged(scroll)
        XCTAssertEqual(deltas.count, 2)
    }

    /// Then an enclosing scroll view scrolls.
    func testAScrollThatTheChartDoesNotUseDoesNotBegin() {
        let scroll = StubScroll()
        scroll.owner = view
        scroll.distance = CGPoint(x: 0, y: 12)
        XCTAssertFalse(view.gestureRecognizerShouldBegin(scroll))
    }

    func testThePinchOfTwoFingersIsAPinch() {
        var scales: [Double] = []
        chart.zr.on("pinch") { scales.append($0["pinchScale"] as? Double ?? 0) }
        let pinch = StubPinch()
        pinch.scale = 1.5
        view.pinchChanged(pinch)
        XCTAssertEqual(scales, [1.5])
        XCTAssertEqual(pinch.scale, 1)
        pinch.phase = .ended
        view.pinchChanged(pinch)
        XCTAssertEqual(scales, [1.5], "the end is not a further step")
    }

    func testTheViewListensToThePointerAndNotToPanningFingers() throws {
        XCTAssertTrue(view.isMultipleTouchEnabled)
        let recognizers = try XCTUnwrap(view.gestureRecognizers)
        XCTAssertTrue(recognizers.contains { $0 is UIHoverGestureRecognizer })
        let scroll = try XCTUnwrap(recognizers.compactMap { $0 as? UIPanGestureRecognizer }.first)
        XCTAssertEqual(scroll.allowedScrollTypesMask, .all)
        XCTAssertFalse(view.gestureRecognizer(scroll, shouldReceive: UIEvent()))
    }

    // MARK: Size

    func testTheChartFollowsTheViewAndTheScreen() {
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 400, height: 400))
        window.addSubview(view)
        window.isHidden = false
        view.layoutIfNeeded()
        XCTAssertEqual(chart.devicePixelRatio, Double(window.traitCollection.displayScale))
        view.frame = CGRect(x: 0, y: 0, width: 300, height: 200)
        view.layoutIfNeeded()
        XCTAssertEqual([chart.width, chart.height], [300, 200])
        view.frame.size.width = 0
        view.layoutIfNeeded()
        XCTAssertEqual([chart.width, chart.height], [300, 200], "a collapsed view keeps its chart")
        view.removeFromSuperview()
        XCTAssertFalse(chart.wantsFrames)
        chart.setOption(["series": [["type": "bar", "data": [3, 2, 1]]]])
        XCTAssertFalse(chart.wantsFrames, "nobody sees it")
        window.isHidden = true
    }
}
#endif
