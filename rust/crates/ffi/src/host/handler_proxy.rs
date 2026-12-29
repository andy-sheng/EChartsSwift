// Ported from Sources/RenderCore/Host/HostHandlerProxy.swift — keep in sync
//
// `dom/HandlerProxy.ts` is the browser event source that drives zrender's `Handler`: it listens on the
// canvas DOM node, normalizes each DOM event into a `ZRRawEvent` and triggers the `mousedown` /
// `mousemove` / `mouseup` / `click` / `mousewheel` / ... events. Natively there is no DOM, so the work
// is split:
//
//   * `PointerInput` turns the input of a platform into `ZRRawEvent`s in ZRender-local coordinates
//     and decides which events a browser would send.
//   * `HostHandlerProxy` hands them to `Handler::dispatch`, with the touch → mouse sequencing of
//     `HandlerProxy.ts`'s `localDOMHandlers` (touchstart → mousemove + mousedown, touchend → mouseup,
//     plus click within `TOUCH_CLICK_DELAY`).
//
// Drag is NOT mapped here: zrender's `Draggable` mixin (owned by `Handler`) derives
// drag/dragstart/dragend from the mousedown/mousemove/mouseup stream.

use std::cell::Cell;
use std::rc::{Rc, Weak};
use zrender::core::platform;
use zrender::handler::{GestureStage, ZRRawEvent};
use zrender::ZRender;

/// The native replacement for `HandlerProxy.ts`, in front of the `Handler` of one `ZRender`.
pub struct HostHandlerProxy {
    zr: Weak<ZRender>,

    /// See [DRAG_OUTSIDE] in `Handler.rs`. On native touch devices "drag outside" is supported by the
    /// platform automatically (touch events keep firing once a touch sequence starts), so we do not
    /// need the browser's global-document pointer-capture machinery.
    ///
    /// The moment of the last `touchstart`, in the milliseconds of the platform clock.
    last_touch_moment: Cell<f64>,
}

const TOUCH_CLICK_DELAY: f64 = 300.0;

impl HostHandlerProxy {
    pub fn new(zr: &Rc<ZRender>) -> HostHandlerProxy {
        HostHandlerProxy { zr: Rc::downgrade(zr), last_touch_moment: Cell::new(f64::NEG_INFINITY) }
    }

    /// Emit a normalized event to the `Handler`. Mirrors `localDOMHandlers.<name>` doing
    /// `this.trigger(name, event)`.
    fn emit(&self, name: &'static str, event: &ZRRawEvent) {
        if let Some(zr) = self.zr.upgrade() {
            zr.handler.dispatch(name, event);
        }
    }

    // Mark touch, which is useful to distinguish touch and mouse event in the upper application.
    fn mark_touch(event: &mut ZRRawEvent) {
        event.zrByTouch = true;
    }

    /// Whether an element is at the point. `PointerInput::touches` reports a touch that begins on empty
    /// space as unused, so the host can hand it to an enclosing scroll view.
    pub fn hits(&self, x: f64, y: f64) -> bool {
        self.zr.upgrade().is_some_and(|zr| zr.findHover(x, y).target.is_some())
    }

    // ------------------------------------------------------------------ Mouse stream

    pub fn mousedown(&self, event: &ZRRawEvent) {
        self.emit("mousedown", event);
    }
    pub fn mousemove(&self, event: &ZRRawEvent) {
        self.emit("mousemove", event);
    }
    pub fn mouseup(&self, event: &ZRRawEvent) {
        self.emit("mouseup", event);
    }
    pub fn mouseout(&self, event: &ZRRawEvent) {
        self.emit("mouseout", event);
    }
    pub fn click(&self, event: &ZRRawEvent) {
        self.emit("click", event);
    }
    pub fn dblclick(&self, event: &ZRRawEvent) {
        self.emit("dblclick", event);
    }
    pub fn contextmenu(&self, event: &ZRRawEvent) {
        self.emit("contextmenu", event);
    }
    /// Follow `HandlerProxy.ts`: the zrender event name for a wheel is still 'mousewheel'.
    pub fn wheel(&self, event: &ZRRawEvent) {
        self.emit("mousewheel", event);
    }

    // ------------------------------------------------------------------ Touch stream
    // Faithful to `localDOMHandlers.touchstart/touchmove/touchend`.

    pub fn touchstart(&self, event: &mut ZRRawEvent) {
        Self::mark_touch(event);

        self.last_touch_moment.set(platform::getTime());

        self.process_gesture(event, GestureStage::Start);

        // For consistent event listeners across touch and mouse, we simulate "mouseover→mousedown"
        // on touch: trigger `mousemove` here (so `mouseover` fires inside), then `mousedown`.
        self.mousemove(event);
        self.mousedown(event);
    }

    pub fn touchmove(&self, event: &mut ZRRawEvent) {
        Self::mark_touch(event);

        self.process_gesture(event, GestureStage::Change);

        // Mouse move should always be triggered no matter whether there is a gesture event, because
        // mouse move and pinch may be used at the same time.
        self.mousemove(event);
    }

    /// Returns whether the touch was short enough to be a click.
    pub fn touchend(&self, event: &mut ZRRawEvent) -> bool {
        Self::mark_touch(event);

        self.process_gesture(event, GestureStage::End);

        self.mouseup(event);

        // Do not trigger `mouseout` here (see the long note in `HandlerProxy.ts`): "hover style" set
        // on `mouseover` should remain after a touch lifts.
        //
        // click should always be triggered no matter whether there is a gesture event.
        if platform::getTime() - self.last_touch_moment.get() < TOUCH_CLICK_DELAY {
            self.click(event);
            return true;
        }
        false
    }

    /// touchcancel has no DOM analog in `HandlerProxy.ts`; treat it as a touchend WITHOUT the click
    /// (a cancelled touch must not be interpreted as a tap).
    pub fn touchcancel(&self, event: &mut ZRRawEvent) {
        Self::mark_touch(event);
        self.process_gesture(event, GestureStage::End);
        self.mouseup(event);
    }

    fn process_gesture(&self, event: &ZRRawEvent, stage: GestureStage) {
        if let Some(zr) = self.zr.upgrade() {
            zr.handler.processGesture(event, Some(stage));
        }
    }

    // ------------------------------------------------------------------ Pinch

    /// Dispatch a `pinch` that the platform recognized directly to the hovered element. The analog of
    /// `onMSGestureChange` in `HandlerProxy.ts`.
    pub fn pinch(&self, event: &mut ZRRawEvent, scale: f64) {
        Self::mark_touch(event);
        if let Some(zr) = self.zr.upgrade() {
            zr.handler.pinch(event, scale);
        }
    }
}
