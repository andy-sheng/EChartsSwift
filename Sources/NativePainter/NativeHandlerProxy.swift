// NativePainter — the native replacement for zrender's `dom/HandlerProxy.ts`. Hand-written, not a
// translation.
//
// `dom/HandlerProxy.ts` is the browser event source that drives zrender's `Handler`: it listens on the
// canvas DOM node, normalizes each DOM event into a `ZRRawEvent` and triggers the `mousedown` /
// `mousemove` / `mouseup` / `click` / `mousewheel` / ... events `Handler.setHandlerProxy` subscribes to.
// Natively there is no DOM (PORTING.md §6), so the work is split:
//
//   * `NativeInputAdapter` turns UIKit / AppKit input into `ZRRawEvent`s in ZRender-local coordinates
//     (`zrX` / `zrY` are set directly, so the browser-only `normalizeEvent` math is bypassed) and
//     decides which events a browser would send.
//   * `NativeHandlerProxy` conforms to the `HandlerProxyInterface` that `Handler` defines and emits
//     them, with the touch → mouse sequencing of `HandlerProxy.ts`'s `localDOMHandlers` (touchstart →
//     mousemove + mousedown, touchend → mouseup, plus click within `TOUCH_CLICK_DELAY`).
//
// Drag is NOT mapped here: zrender's `Draggable` mixin (owned by `Handler`) derives
// drag/dragstart/dragend from the mousedown/mousemove/mouseup stream.

import Foundation

#if canImport(UIKit) || canImport(AppKit)
import ZRenderKit

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

// MARK: - NativeHandlerProxy

/// The native replacement for `HandlerProxy.ts`. Conforms to the `HandlerProxyInterface` that
/// `Handler.setHandlerProxy` consumes: it COMPOSES an inner `Eventful` and `trigger`s the zr event
/// names (the events in `handlerNames`) that `Handler` subscribes to, mirroring `extends Eventful`.
public final class NativeHandlerProxy: HandlerProxyInterface {

    private let _eventful = Eventful()

    /// Set by `Handler.setHandlerProxy`. `weak` to break the Handler ⇄ proxy retain cycle (Handler
    /// strongly owns its proxy).
    public weak var handler: Handler?

    /// See [DRAG_OUTSIDE] in `Handler.ts`. On native touch devices "drag outside" is supported by the
    /// platform automatically (touch events keep firing once a touch sequence starts), so we do not
    /// need the browser's global-document pointer-capture machinery.
    private static let TOUCH_CLICK_DELAY: Double = 300

    private var __lastTouchMoment: Date?

    /// Last cursor requested by zrender's hit-test. Public for host diagnostics/tests; iOS records the
    /// semantic value but has no system mouse cursor to update.
    public private(set) var currentCursorStyle: String = "default"

    public init() {}

    // MARK: HandlerProxyInterface

    public func dispose() {
        self._eventful.off(nil, nil)
        self.handler = nil
    }

    /// Apply zrender's CSS cursor semantic to the native pointer on macOS.
    public func setCursor(_ cursorStyle: String?) {
        let style = cursorStyle ?? "default"
        currentCursorStyle = style
#if canImport(AppKit)
        let cursor: NSCursor
        switch style {
        case "pointer": cursor = .pointingHand
        case "crosshair": cursor = .crosshair
        case "text": cursor = .iBeam
        case "move", "grab": cursor = .openHand
        case "grabbing": cursor = .closedHand
        case "ew-resize", "e-resize", "w-resize", "col-resize": cursor = .resizeLeftRight
        case "ns-resize", "n-resize", "s-resize", "row-resize": cursor = .resizeUpDown
        case "not-allowed": cursor = .operationNotAllowed
        default: cursor = .arrow
        }
        cursor.set()
#endif
    }

    @discardableResult
    public func on(_ event: String, _ handler: @escaping EventCallback, _ context: AnyObject?) -> Eventful {
        return self._eventful.on(event, handler, context)
    }

    // MARK: Emission seam (the analog of `localDOMHandlers.*` calling `this.trigger(...)`)

    /// Emit a normalized event to `Handler` (which subscribed through `on`). Mirrors
    /// `localDOMHandlers.<name>` doing `this.trigger(name, event)`.
    private func emit(_ name: String, _ event: ZRRawEvent) {
        _ = self._eventful.trigger(name, event)
    }

    // Mark touch, which is useful to distinguish touch and mouse event in the upper application.
    private func markTouch(_ event: ZRRawEvent) {
        event.zrByTouch = true
    }

    // MARK: Mouse stream (`NativeInputAdapter` calls these with a normalized ZRRawEvent)

    public func mousedown(_ event: ZRRawEvent) { self.emit("mousedown", event) }
    public func mousemove(_ event: ZRRawEvent) { self.emit("mousemove", event) }
    public func mouseup(_ event: ZRRawEvent)   { self.emit("mouseup", event) }
    public func mouseout(_ event: ZRRawEvent)  { self.emit("mouseout", event) }
    public func click(_ event: ZRRawEvent)     { self.emit("click", event) }
    public func dblclick(_ event: ZRRawEvent)  { self.emit("dblclick", event) }
    public func contextmenu(_ event: ZRRawEvent) { self.emit("contextmenu", event) }
    // Follow `HandlerProxy.ts`: the zrender event name for a wheel is still 'mousewheel'.
    public func wheel(_ event: ZRRawEvent)     { self.emit("mousewheel", event) }

    // MARK: Touch stream — faithful port of `localDOMHandlers.touchstart/touchmove/touchend`.

    public func touchstart(_ event: ZRRawEvent) {
        markTouch(event)

        self.__lastTouchMoment = Date()

        self.handler?.processGesture(event, "start")

        // For consistent event listeners across touch and mouse, we simulate "mouseover→mousedown"
        // on touch: trigger `mousemove` here (so `mouseover` fires inside), then `mousedown`.
        self.mousemove(event)
        self.mousedown(event)
    }

    public func touchmove(_ event: ZRRawEvent) {
        markTouch(event)

        self.handler?.processGesture(event, "change")

        // Mouse move should always be triggered no matter whether there is a gesture event, because
        // mouse move and pinch may be used at the same time.
        self.mousemove(event)
    }

    /// Returns whether the touch was short enough to be a click.
    @discardableResult
    public func touchend(_ event: ZRRawEvent) -> Bool {
        markTouch(event)

        self.handler?.processGesture(event, "end")

        self.mouseup(event)

        // Do not trigger `mouseout` here (see the long note in `HandlerProxy.ts`): "hover style" set
        // on `mouseover` should remain after a touch lifts.
        //
        // click should always be triggered no matter whether there is a gesture event.
        if let last = self.__lastTouchMoment,
           Date().timeIntervalSince(last) * 1000 < NativeHandlerProxy.TOUCH_CLICK_DELAY {
            self.click(event)
            return true
        }
        return false
    }

    /// touchcancel has no DOM analog in `HandlerProxy.ts`; treat it as a touchend WITHOUT the click
    /// (a cancelled touch must not be interpreted as a tap).
    public func touchcancel(_ event: ZRRawEvent) {
        markTouch(event)
        self.handler?.processGesture(event, "end")
        self.mouseup(event)
    }

    // MARK: Pinch — the analog of `onMSGestureChange` in `HandlerProxy.ts`.

    /// Dispatch a `pinch` directly to the hovered element. `event` must already carry
    /// `pinchScale`/`pinchX`/`pinchY` and ZRender-local `zrX`/`zrY` (set by the host). Mirrors the
    /// commented-out `onMSGestureChange`: `proxy.handler.dispatchToElement(target, 'pinch', event)`.
    public func pinch(_ event: ZRRawEvent) {
        guard let handler = self.handler else { return }
        markTouch(event)
        event.gestureEvent = "pinch"
        let hovered = handler.findHover(event.zrX ?? 0, event.zrY ?? 0, nil)
        handler.dispatchToElement(hovered, .pinch, event)
    }
}

#endif // canImport(UIKit) || canImport(AppKit)
