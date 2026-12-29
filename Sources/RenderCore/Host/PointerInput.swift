// RenderCore — turns the input of a native view into the event sequence a browser would send to
// zrender's canvas. Hand-written, not a translation.
//
// zrender and ECharts are written against DOM semantics: a press is always followed by a release, also
// when the pointer left the canvas; `globalout` fires once when it is gone; a double click is `click`,
// `click`, `dblclick`; a wheel step is 1 for one notch of a mouse wheel. Every platform differs in some of
// these, so every host goes through this class instead of building `ZRRawEvent`s of its own. It works on
// plain values: the host only reads the events of its platform.

import Foundation
import ZRenderKit

/// Feeds the input of one view to one `HostHandlerProxy`.
public final class PointerInput {

    public let proxy: HostHandlerProxy

    /// The present size of the surface. `nil`: everything is inside.
    private let surfaceSize: () -> (width: Double, height: Double)?

    /// Deliver only the latest pointer move, when `flushPendingMove()` is called, instead of each one.
    /// For a host that calls it from its frame clock: trackpads report moves faster than frames are
    /// drawn, while a browser sends one per frame.
    public var coalescesMoves = false

    /// Called when input arrives, before it is delivered. A host whose frame clock stops when nothing
    /// changes wakes it here (`ZRender.wakeUp()`): a coalesced move waits for the next frame, and
    /// `ZRender.refreshHover()`, which a hover can cause, does not start the clock itself.
    public var onInput: (() -> Void)?

    /// Whether the host recognizes pinches itself and calls `pinched`. Otherwise zrender's `GestureMgr` does it,
    /// from the touches.
    public var hostRecognizesPinches = true

    public init(proxy: HostHandlerProxy, surfaceSize: @escaping () -> (width: Double, height: Double)?) {
        self.proxy = proxy
        self.surfaceSize = surfaceSize
    }

    // MARK: Input values

    /// Where and how a pointer event happened, in the coordinates of the surface (points, y down).
    public struct Sample {
        public var x: Double
        public var y: Double
        public var shift = false
        public var ctrl = false
        public var alt = false
        public var clickCount = 1

        public init(x: Double, y: Double) {
            self.x = x
            self.y = y
        }
    }

    /// DOM `MouseEvent.which`. `none` for a move without a button.
    public enum Button {
        public static let none: Double = 0
        public static let left: Double = 1
        public static let middle: Double = 2
        public static let right: Double = 3
    }

    private func makeEvent(_ type: String, _ s: Sample, which: Double) -> ZRRawEvent {
        let e = ZRRawEvent()
        e.type = type
        e.zrX = s.x
        e.zrY = s.y
        e.clientX = s.x
        e.clientY = s.y
        e.which = which
        e.button = which > 0 ? which - 1 : nil
        e.shiftKey = s.shift
        e.ctrlKey = s.ctrl
        e.altKey = s.alt
        return e
    }

    private func isInside(_ s: Sample) -> Bool {
        guard let size = surfaceSize() else { return true }
        return s.x >= 0 && s.y >= 0 && s.x <= size.width && s.y <= size.height
    }

    // MARK: Mouse

    /// The buttons whose `mousedown` was sent and whose `mouseup` was not.
    private var pressedButtons: [Double] = []
    private var leftPressIsContextClick = false

    private enum Place {
        case inside
        /// Outside with a button held. zrender keeps receiving the moves and the release
        /// ([DRAG_OUTSIDE] in Handler.ts), and `globalout` waits for the release.
        case captured
        /// Outside, `globalout` sent.
        case gone
    }
    private var place = Place.inside

    private var lastSample = Sample(x: 0, y: 0)
    private var pendingMove: (sample: Sample, which: Double)?

    /// Deliver the coalesced pointer move, if there is one.
    public func flushPendingMove() {
        guard let move = pendingMove else { return }
        pendingMove = nil
        deliverMove(move.sample, which: move.which)
    }

    public func moved(_ s: Sample, which: Double) {
        onInput?()
        if coalescesMoves {
            pendingMove = (s, which)
        }
        else {
            deliverMove(s, which: which)
        }
    }

    private func deliverMove(_ s: Sample, which: Double) {
        if which == Button.none { releaseSwallowedButtons() }
        lastSample = s
        if isInside(s) {
            place = .inside
        }
        else if which != Button.none && place != .captured {
            place = .captured
            leave(s, control: "no_globalout")
        }
        proxy.mousemove(makeEvent("mousemove", s, which: which))
    }

    /// Returns whether a listener prevented the default action of the context menu.
    @discardableResult
    public func pressed(_ s: Sample, which: Double) -> Bool {
        onInput?()
        flushPendingMove()
        if pressedButtons.contains(which) { releaseSwallowedButtons() }
        pressedButtons.append(which)
        lastSample = s
        proxy.mousedown(makeEvent("mousedown", s, which: which))
        // macOS: control + left click opens the context menu and is not a click.
        let isContextClick = which == Button.left && s.ctrl
        if which == Button.left { leftPressIsContextClick = isContextClick }
        guard which == Button.right || isContextClick else { return false }
        return emit(makeEvent("contextmenu", s, which: which), proxy.contextmenu)
    }

    public func released(_ s: Sample, which: Double) {
        onInput?()
        flushPendingMove()
        lastSample = s
        pressedButtons.removeAll { $0 == which }
        proxy.mouseup(makeEvent("mouseup", s, which: which))
        guard isInside(s) else {
            if pressedButtons.isEmpty { endCapture(s) }
            return
        }
        // zrender itself filters the click that ends a drag (see `Handler.commonHandler`).
        if which == Button.left && !leftPressIsContextClick {
            let e = makeEvent("click", s, which: which)
            e.detail = Double(s.clickCount)
            proxy.click(e)
            if s.clickCount == 2 {
                let e = makeEvent("dblclick", s, which: which)
                e.detail = 2
                proxy.dblclick(e)
            }
        }
    }

    /// The pointer left the view. `buttonHeld`: a mouse button is physically down.
    public func exited(_ s: Sample, buttonHeld: Bool) {
        onInput?()
        // First, or the move would bring back the hover that the exit clears.
        flushPendingMove()
        if !buttonHeld { releaseSwallowedButtons() }
        if place == .gone { return }
        if pressedButtons.isEmpty {
            place = .gone
            leave(s, control: nil)
        }
        else if place != .captured {
            place = .captured
            leave(s, control: "no_globalout")
        }
    }

    /// AppKit does not deliver the release when something else ran the event loop meanwhile, such as a
    /// context menu or a sheet. A press without a release would leave a dragged element stuck to the
    /// pointer, so send it as soon as an event shows that no button is down.
    private func releaseSwallowedButtons() {
        let buttons = pressedButtons
        pressedButtons.removeAll()
        for which in buttons {
            proxy.mouseup(makeEvent("mouseup", lastSample, which: which))
        }
        if place == .captured { endCapture(lastSample) }
    }

    private func endCapture(_ s: Sample) {
        if place != .captured { leave(s, control: "no_globalout") }
        place = .gone
        leave(s, control: "only_globalout")
    }

    /// `control`: see `ZRRawEvent.zrEventControl`.
    private func leave(_ s: Sample, control: String?) {
        let e = makeEvent("mouseout", s, which: Button.none)
        e.zrEventControl = control
        proxy.mouseout(e)
    }

    // MARK: Wheel

    /// What one line of a mouse wheel scrolls in a browser, in points.
    private static let lineStep: Double = 40

    /// `dx` / `dy`: the distance the content moves right / down (the sign of `NSEvent.scrollingDeltaX/Y`),
    /// in units of the surface when `precise`, else in lines.
    ///
    /// Returns whether a listener prevented the default action, i.e. the chart used the scroll. When it
    /// did not, the host should let the enclosing view scroll.
    public func wheel(_ s: Sample, dx: Double, dy: Double, precise: Bool) -> Bool {
        flushPendingMove()
        // The begin and end of a trackpad gesture are reported as events without a distance.
        if dx == 0 && dy == 0 { return false }
        onInput?()
        let step = precise ? 1 : Self.lineStep
        let e = makeEvent("mousewheel", s, which: Button.none)
        e.deltaX = -dx * step
        e.deltaY = -dy * step
        // As browsers and core/event.ts `normalizeEvent` do: 120 `wheelDelta` for 40 points, the vertical
        // axis unless there is only horizontal movement, and `zrDelta` 1 for 120. The zoom strength of
        // roam and dataZoom depends on the size of the latter.
        let zrDelta = (dy != 0 ? dy : dx) * step / Self.lineStep
        e.wheelDelta = zrDelta * 120
        e.zrDelta = zrDelta
        return emit(e, proxy.wheel)
    }

    // MARK: Pinch

    /// `scale` is the change since the previous call, as zrender's own recognizer reports it. 1 is no
    /// change and must not be sent: ECharts zooms out for every scale that is not above 1.
    public func pinched(_ s: Sample, scale: Double) {
        guard scale != 1, scale > 0, scale.isFinite else { return }
        onInput?()
        flushPendingMove()
        let e = makeEvent("pinch", s, which: Button.none)
        e.pinchX = s.x
        e.pinchY = s.y
        e.pinchScale = scale
        proxy.pinch(e)
    }

    // MARK: Touch

    public enum TouchPhase { case began, moved, ended, cancelled }

    public struct TouchSample {
        /// The same for all events of one finger.
        public var id: Int
        public var x: Double
        public var y: Double

        public init(id: Int, x: Double, y: Double) {
            self.id = id
            self.x = x
            self.y = y
        }
    }

    /// The touches on the view, in the order in which they began. The first one drives the pointer.
    private var activeTouches: [TouchSample] = []

    /// `sample` supplies the modifiers and the tap count; its position is not used. `which` is the
    /// button of an indirect pointer (trackpad or mouse of an iPad), else `left`.
    public func touches(_ phase: TouchPhase, _ changed: [TouchSample], _ sample: Sample, which: Double = Button.left) {
        guard let first = changed.first else { return }
        onInput?()
        flushPendingMove()
        switch phase {
        case .began, .moved:
            for touch in changed {
                if let i = activeTouches.firstIndex(where: { $0.id == touch.id }) { activeTouches[i] = touch }
                else { activeTouches.append(touch) }
            }
        case .ended, .cancelled:
            activeTouches.removeAll { active in changed.contains { $0.id == active.id } }
        }

        // `normalizeEvent`: `targetTouches[0]`, and `changedTouches[0]` when a touch ends.
        let ending = phase == .ended || phase == .cancelled
        let anchor = ending ? first : (activeTouches.first ?? first)
        var s = sample
        s.x = anchor.x
        s.y = anchor.y

        let e: ZRRawEvent
        switch phase {
        case .began: e = makeEvent("touchstart", s, which: which)
        case .moved: e = makeEvent("touchmove", s, which: which)
        case .ended, .cancelled: e = makeEvent("touchend", s, which: which)
        }
        func domTouch(_ t: TouchSample) -> Touch { Touch(clientX: t.x, clientY: t.y) }
        e.targetTouches = activeTouches.map(domTouch)
        e.changedTouches = changed.map(domTouch)
        // `touches` is what zrender's own pinch recognizer (GestureMgr) reads. When pinches come from the
        // platform's recognizer (`pinched`), which cooperates with enclosing scroll views, do not let
        // the second finger through or every step would be reported twice.
        e.touches = hostRecognizesPinches ? [domTouch(anchor)] : activeTouches.map(domTouch)

        switch phase {
        case .began:
            proxy.touchstart(e)
            if which == Button.right { proxy.contextmenu(e) }
        case .moved:
            proxy.touchmove(e)
        case .ended:
            if which == Button.right {
                proxy.touchcancel(e)   // releases without a click
            }
            else if proxy.touchend(e) && s.clickCount == 2 {
                proxy.dblclick(e)
            }
        case .cancelled:
            proxy.touchcancel(e)
        }
    }

    // MARK: Default action

    /// Send `event` and return whether a listener stopped it (`preventDefault`, which is what upstream's
    /// `eventTool.stop` calls).
    private func emit(_ event: ZRRawEvent, _ send: (ZRRawEvent) -> Void) -> Bool {
        var prevented = false
        event.onPreventDefault = { prevented = true }
        send(event)
        event.onPreventDefault = nil
        return prevented
    }
}
