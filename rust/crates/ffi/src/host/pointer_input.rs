// Ported from Sources/RenderCore/Host/PointerInput.swift — keep in sync
//
// zrender and ECharts are written against DOM semantics: a press is always followed by a release, also
// when the pointer left the canvas; `globalout` fires once when it is gone; a double click is `click`,
// `click`, `dblclick`; a wheel step is 1 for one notch of a mouse wheel. Every platform differs in some of
// these, so every host goes through this type instead of building `ZRRawEvent`s of its own. It works on
// plain values: the host only reads the events of its platform.

use super::handler_proxy::HostHandlerProxy;
use std::cell::{Cell, RefCell};
use zrender::handler::{ZREventControl, ZRRawEvent};

/// Where and how a pointer event happened, in the coordinates of the surface (points, y down).
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub click_count: u32,
}

impl Sample {
    pub fn new(x: f64, y: f64) -> Sample {
        Sample { x, y, shift: false, ctrl: false, alt: false, click_count: 1 }
    }
}

/// DOM `MouseEvent.which`. `NONE` for a move without a button.
pub struct Button;

impl Button {
    pub const NONE: u32 = 0;
    pub const LEFT: u32 = 1;
    pub const MIDDLE: u32 = 2;
    pub const RIGHT: u32 = 3;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchPhase {
    Began,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Debug, Clone, Copy)]
pub struct TouchSample {
    /// The same for all events of one finger.
    pub id: i64,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Inside,
    /// Outside with a button held. zrender keeps receiving the moves and the release
    /// ([DRAG_OUTSIDE] in Handler.rs), and `globalout` waits for the release.
    Captured,
    /// Outside, `globalout` sent.
    Gone,
}

/// Feeds the input of one view to one `HostHandlerProxy`.
pub struct PointerInput {
    pub proxy: HostHandlerProxy,

    /// The present size of the surface. None: everything is inside.
    surface_size: Box<dyn Fn() -> Option<[f64; 2]>>,

    /// Deliver only the latest pointer move, when `flush_pending_move()` is called, instead of each one.
    /// For a host that calls it from its frame clock: trackpads report moves faster than frames are
    /// drawn, while a browser sends one per frame.
    pub coalesces_moves: Cell<bool>,

    /// Called when input arrives, before it is delivered. A host whose frame clock stops when nothing
    /// changes wakes it here (`ZRender::wakeUp()`): a coalesced move waits for the next frame, and
    /// `ZRender::refreshHover()`, which a hover can cause, does not start the clock itself.
    on_input: RefCell<Option<Box<dyn Fn()>>>,

    /// Whether the host recognizes pinches itself and calls `pinched`. Otherwise zrender's `GestureMgr`
    /// does it, from the touches.
    pub host_recognizes_pinches: Cell<bool>,

    /// The buttons whose `mousedown` was sent and whose `mouseup` was not.
    pressed_buttons: RefCell<Vec<u32>>,
    left_press_is_context_click: Cell<bool>,
    place: Cell<Place>,
    last_sample: Cell<Sample>,
    pending_move: Cell<Option<(Sample, u32)>>,

    /// The touches on the view, in the order in which they began. The first one drives the pointer.
    active_touches: RefCell<Vec<TouchSample>>,
    /// Whether the chart has used the gesture of these touches.
    keeps_gesture: Cell<bool>,
}

/// What one line of a mouse wheel scrolls in a browser, in points.
const LINE_STEP: f64 = 40.0;

impl PointerInput {
    pub fn new(proxy: HostHandlerProxy, surface_size: impl Fn() -> Option<[f64; 2]> + 'static) -> PointerInput {
        PointerInput {
            proxy,
            surface_size: Box::new(surface_size),
            coalesces_moves: Cell::new(false),
            on_input: RefCell::new(None),
            host_recognizes_pinches: Cell::new(true),
            pressed_buttons: RefCell::default(),
            left_press_is_context_click: Cell::new(false),
            place: Cell::new(Place::Inside),
            last_sample: Cell::new(Sample::new(0.0, 0.0)),
            pending_move: Cell::new(None),
            active_touches: RefCell::default(),
            keeps_gesture: Cell::new(false),
        }
    }

    pub fn set_on_input(&self, on_input: impl Fn() + 'static) {
        *self.on_input.borrow_mut() = Some(Box::new(on_input));
    }

    fn input(&self) {
        if let Some(on_input) = &*self.on_input.borrow() {
            on_input();
        }
    }

    fn make_event(&self, s: Sample, which: u32) -> ZRRawEvent {
        ZRRawEvent {
            zrX: s.x,
            zrY: s.y,
            which,
            shiftKey: s.shift,
            ctrlKey: s.ctrl,
            altKey: s.alt,
            ..Default::default()
        }
    }

    fn is_inside(&self, s: Sample) -> bool {
        let Some([width, height]) = (self.surface_size)() else { return true };
        s.x >= 0.0 && s.y >= 0.0 && s.x <= width && s.y <= height
    }

    // ------------------------------------------------------------------ Mouse

    /// Deliver the coalesced pointer move, if there is one.
    pub fn flush_pending_move(&self) {
        if let Some((sample, which)) = self.pending_move.take() {
            self.deliver_move(sample, which);
        }
    }

    pub fn moved(&self, s: Sample, which: u32) {
        self.input();
        if self.coalesces_moves.get() {
            self.pending_move.set(Some((s, which)));
        } else {
            self.deliver_move(s, which);
        }
    }

    fn deliver_move(&self, s: Sample, which: u32) {
        if which == Button::NONE {
            self.release_swallowed_buttons();
        }
        self.last_sample.set(s);
        if self.is_inside(s) {
            self.place.set(Place::Inside);
        } else if which != Button::NONE && self.place.get() != Place::Captured {
            self.place.set(Place::Captured);
            self.leave(s, ZREventControl::NoGlobalout);
        }
        self.proxy.mousemove(&self.make_event(s, which));
    }

    /// Returns whether a listener prevented the default action of the context menu.
    pub fn pressed(&self, s: Sample, which: u32) -> bool {
        self.input();
        self.flush_pending_move();
        if self.pressed_buttons.borrow().contains(&which) {
            self.release_swallowed_buttons();
        }
        self.pressed_buttons.borrow_mut().push(which);
        self.last_sample.set(s);
        self.proxy.mousedown(&self.make_event(s, which));
        // macOS: control + left click opens the context menu and is not a click.
        let is_context_click = which == Button::LEFT && s.ctrl;
        if which == Button::LEFT {
            self.left_press_is_context_click.set(is_context_click);
        }
        if !(which == Button::RIGHT || is_context_click) {
            return false;
        }
        let event = self.make_event(s, which);
        self.proxy.contextmenu(&event);
        event.defaultPrevented.get()
    }

    pub fn released(&self, s: Sample, which: u32) {
        self.input();
        self.flush_pending_move();
        self.last_sample.set(s);
        self.pressed_buttons.borrow_mut().retain(|b| *b != which);
        self.proxy.mouseup(&self.make_event(s, which));
        if !self.is_inside(s) {
            if self.pressed_buttons.borrow().is_empty() {
                self.end_capture(s);
            }
            return;
        }
        // zrender itself filters the click that ends a drag (see `Handler::common`).
        if which == Button::LEFT && !self.left_press_is_context_click.get() {
            self.proxy.click(&self.make_event(s, which));
            if s.click_count == 2 {
                self.proxy.dblclick(&self.make_event(s, which));
            }
        }
    }

    /// The pointer left the view. `button_held`: a mouse button is physically down.
    pub fn exited(&self, s: Sample, button_held: bool) {
        self.input();
        // First, or the move would bring back the hover that the exit clears.
        self.flush_pending_move();
        if !button_held {
            self.release_swallowed_buttons();
        }
        if self.place.get() == Place::Gone {
            return;
        }
        if self.pressed_buttons.borrow().is_empty() {
            self.place.set(Place::Gone);
            self.leave(s, ZREventControl::Both);
        } else if self.place.get() != Place::Captured {
            self.place.set(Place::Captured);
            self.leave(s, ZREventControl::NoGlobalout);
        }
    }

    /// AppKit does not deliver the release when something else ran the event loop meanwhile, such as a
    /// context menu or a sheet. A press without a release would leave a dragged element stuck to the
    /// pointer, so send it as soon as an event shows that no button is down.
    fn release_swallowed_buttons(&self) {
        let buttons = std::mem::take(&mut *self.pressed_buttons.borrow_mut());
        for which in buttons {
            self.proxy.mouseup(&self.make_event(self.last_sample.get(), which));
        }
        if self.place.get() == Place::Captured {
            self.end_capture(self.last_sample.get());
        }
    }

    fn end_capture(&self, s: Sample) {
        if self.place.get() != Place::Captured {
            self.leave(s, ZREventControl::NoGlobalout);
        }
        self.place.set(Place::Gone);
        self.leave(s, ZREventControl::OnlyGlobalout);
    }

    fn leave(&self, s: Sample, control: ZREventControl) {
        let mut event = self.make_event(s, Button::NONE);
        event.zrEventControl = control;
        self.proxy.mouseout(&event);
    }

    // ------------------------------------------------------------------ Wheel

    /// `dx` / `dy`: the distance the content moves right / down (the sign of `NSEvent.scrollingDeltaX/Y`),
    /// in units of the surface when `precise`, else in lines.
    ///
    /// Returns whether a listener prevented the default action, i.e. the chart used the scroll. When it
    /// did not, the host should let the enclosing view scroll.
    pub fn wheel(&self, s: Sample, dx: f64, dy: f64, precise: bool) -> bool {
        self.flush_pending_move();
        // The begin and end of a trackpad gesture are reported as events without a distance.
        if dx == 0.0 && dy == 0.0 {
            return false;
        }
        self.input();
        let step = if precise { 1.0 } else { LINE_STEP };
        let mut event = self.make_event(s, Button::NONE);
        // As browsers and core/event.ts `normalizeEvent` do: the vertical axis unless there is only
        // horizontal movement, and `zrDelta` 1 for one line of 40 points. The zoom strength of roam and
        // dataZoom depends on the size of it.
        event.zrDelta = (if dy != 0.0 { dy } else { dx }) * step / LINE_STEP;
        self.proxy.wheel(&event);
        event.defaultPrevented.get()
    }

    // ------------------------------------------------------------------ Pinch

    /// `scale` is the change since the previous call, as zrender's own recognizer reports it. 1 is no
    /// change and must not be sent: ECharts zooms out for every scale that is not above 1.
    ///
    /// Returns whether a listener prevented the default action, i.e. the chart used the pinch.
    pub fn pinched(&self, s: Sample, scale: f64) -> bool {
        if scale == 1.0 || scale <= 0.0 || !scale.is_finite() {
            return false;
        }
        self.input();
        self.flush_pending_move();
        let mut event = self.make_event(s, Button::NONE);
        self.proxy.pinch(&mut event, scale);
        event.defaultPrevented.get()
    }

    // ------------------------------------------------------------------ Touch

    /// `sample` supplies the modifiers and the tap count; its position is not used. `which` is the
    /// button of an indirect pointer (trackpad or mouse of an iPad), else `LEFT`.
    ///
    /// Returns whether the chart uses the gesture, from the first step that it used until the last finger is up: a
    /// listener prevented the default action, as roam, dataZoom and brush do, or an element is being dragged, for which
    /// upstream prevents nothing. An enclosing scroll view must leave the gesture alone then, and may take it until then.
    /// The host sends all touches in either case, because a tooltip follows the finger without preventing anything.
    pub fn touches(&self, phase: TouchPhase, changed: &[TouchSample], sample: Sample, which: u32) -> bool {
        let Some(first) = changed.first() else { return false };
        self.input();
        self.flush_pending_move();
        let ending = phase == TouchPhase::Ended || phase == TouchPhase::Cancelled;
        {
            let mut active = self.active_touches.borrow_mut();
            if ending {
                active.retain(|touch| !changed.iter().any(|c| c.id == touch.id));
            } else {
                for touch in changed {
                    match active.iter_mut().find(|t| t.id == touch.id) {
                        Some(found) => *found = *touch,
                        None => active.push(*touch),
                    }
                }
            }
        }

        // `normalizeEvent`: `targetTouches[0]`, and `changedTouches[0]` when a touch ends.
        let active = self.active_touches.borrow();
        let anchor = if ending { first } else { active.first().unwrap_or(first) };
        let mut s = sample;
        s.x = anchor.x;
        s.y = anchor.y;

        let mut event = self.make_event(s, which);
        // `touches` is what zrender's own pinch recognizer (GestureMgr) reads. When pinches come from the
        // platform's recognizer (`pinched`), which cooperates with enclosing scroll views, do not let
        // the second finger through or every step would be reported twice.
        event.touches = if self.host_recognizes_pinches.get() {
            vec![[anchor.x, anchor.y]]
        } else {
            active.iter().map(|touch| [touch.x, touch.y]).collect()
        };
        drop(active);

        match phase {
            TouchPhase::Began => {
                self.proxy.touchstart(&mut event);
                if which == Button::RIGHT {
                    self.proxy.contextmenu(&event);
                }
            }
            TouchPhase::Moved => self.proxy.touchmove(&mut event),
            TouchPhase::Ended => {
                if which == Button::RIGHT {
                    // releases without a click
                    self.proxy.touchcancel(&mut event);
                } else if self.proxy.touchend(&mut event) && s.click_count == 2 {
                    self.proxy.dblclick(&event);
                }
            }
            TouchPhase::Cancelled => self.proxy.touchcancel(&mut event),
        }
        let keeps = self.keeps_gesture.get() || event.defaultPrevented.get() || self.proxy.is_dragging();
        self.keeps_gesture.set(keeps && !self.active_touches.borrow().is_empty());
        keeps
    }
}
