//! The input and the animation loop behave like `Sources/RenderCore/Host` — same cases as
//! `Tests/RenderCoreTests/PointerInputTests.swift`.

use echarts_ffi::host::{AnimationLoop, Button, FrameClock, HostHandlerProxy, PointerInput, Sample, TouchPhase, TouchSample};
use jsvalue::{obj, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use zrender::core::platform;
use zrender::element::{Draggable, ElementEvent};
use zrender::graphic::shape::RectShape;
use zrender::graphic::Path;
use zrender::storage::Storage;
use zrender::{El, PainterBase, ZRender, ZRenderInitOpt};

struct StubPainter;

impl PainterBase for StubPainter {
    fn resize(&self, _: f64, _: f64, _: f64) {}
    fn refresh(&self, _: &Storage, _: bool, _: bool) {}
    fn clear(&self) {}
    fn getWidth(&self) -> f64 {
        200.0
    }
    fn getHeight(&self) -> f64 {
        200.0
    }
    fn setBackgroundColor(&self, _: &Value) {}
}

/// The event sequence zrender receives.
#[derive(Clone, Default)]
struct EventLog {
    entries: Rc<RefCell<Vec<&'static str>>>,
    last: Rc<RefCell<HashMap<&'static str, ElementEvent>>>,
}

impl EventLog {
    fn new(zr: &Rc<ZRender>, moves: bool) -> EventLog {
        let log = EventLog::default();
        let mut names = vec!["mousedown", "mouseup", "click", "dblclick", "contextmenu", "mousewheel", "pinch", "globalout"];
        if moves {
            names.push("mousemove");
        }
        for name in names {
            let log = log.clone();
            zr.handler.events.on(name, move |event| {
                log.entries.borrow_mut().push(name);
                log.last.borrow_mut().insert(name, event.clone());
            });
        }
        log
    }

    fn take(&self) -> Vec<&'static str> {
        std::mem::take(&mut self.entries.borrow_mut())
    }

    fn last(&self, name: &'static str) -> ElementEvent {
        self.last.borrow().get(name).cloned().unwrap()
    }
}

fn make_scene(draggable: bool) -> (PointerInput, Rc<ZRender>, El) {
    let now = Rc::new(Cell::new(0.0));
    platform::setPlatformAPI(|p| p.getTime = Rc::new(move || now.replace(now.get() + 16.0)));
    let zr = ZRender::new(Box::new(StubPainter), ZRenderInitOpt { ssr: true, ..Default::default() });
    let el = Path::new(RectShape { x: 50.0, y: 50.0, width: 100.0, height: 100.0, ..Default::default() });
    el.setStyle(&obj! { fill: "#f00" });
    if draggable {
        el.draggable.set(Draggable::Yes);
    }
    zr.add(&el);
    let input = PointerInput::new(HostHandlerProxy::new(&zr), || Some([200.0, 200.0]));
    (input, zr, el)
}

fn at(x: f64, y: f64) -> Sample {
    Sample::new(x, y)
}

// ------------------------------------------------------------------ Mouse

#[test]
fn right_click_releases_a_dragged_element() {
    let (input, zr, el) = make_scene(true);
    let log = EventLog::new(&zr, false);
    input.pressed(at(100.0, 100.0), Button::RIGHT);
    input.released(at(100.0, 100.0), Button::RIGHT);
    input.moved(at(160.0, 170.0), Button::NONE);
    assert_eq!(log.take(), ["mousedown", "contextmenu", "mouseup"]);
    assert_eq!([el.tf().x, el.tf().y], [0.0, 0.0]);
    assert!(!el.dragging.get());
}

/// A menu runs its own event loop, so the view never gets the release.
#[test]
fn release_swallowed_by_a_menu_is_sent_with_the_next_move() {
    let (input, zr, el) = make_scene(true);
    let log = EventLog::new(&zr, false);
    input.pressed(at(100.0, 100.0), Button::RIGHT);
    input.moved(at(160.0, 170.0), Button::NONE);
    assert_eq!(log.take(), ["mousedown", "contextmenu", "mouseup"]);
    assert_eq!(el.tf().x, 0.0);

    input.pressed(at(100.0, 100.0), Button::RIGHT);
    input.pressed(at(100.0, 100.0), Button::RIGHT);
    assert_eq!(log.take(), ["mousedown", "contextmenu", "mouseup", "mousedown", "contextmenu"]);

    // The menu is still open and the pointer leaves the view: the tooltip has to go.
    input.exited(at(250.0, 100.0), false);
    assert_eq!(log.take(), ["mouseup", "globalout"]);
}

#[test]
fn quick_clicks() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, false);
    for count in 1..=3 {
        let mut s = at(100.0, 100.0);
        s.click_count = count;
        input.pressed(s, Button::LEFT);
        input.released(s, Button::LEFT);
    }
    let clicks: Vec<_> = log.take().into_iter().filter(|name| name.ends_with("click")).collect();
    assert_eq!(clicks, ["click", "click", "dblclick", "click"]);
    assert_eq!(log.last("click").event.which, 1);
}

#[test]
fn only_the_left_button_clicks() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, false);
    input.pressed(at(100.0, 100.0), Button::MIDDLE);
    input.released(at(100.0, 100.0), Button::MIDDLE);
    assert_eq!(log.take(), ["mousedown", "mouseup"]);

    // Control-click is the context menu, also when the key goes up first.
    let mut s = at(100.0, 100.0);
    s.ctrl = true;
    input.pressed(s, Button::LEFT);
    input.released(at(100.0, 100.0), Button::LEFT);
    assert_eq!(log.take(), ["mousedown", "contextmenu", "mouseup"]);
    assert!(log.last("contextmenu").event.ctrlKey);
    input.pressed(at(100.0, 100.0), Button::LEFT);
    input.released(at(100.0, 100.0), Button::LEFT);
    assert_eq!(log.take(), ["mousedown", "mouseup", "click"]);
}

#[test]
fn modifiers_reach_zrender() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, false);
    let mut s = at(100.0, 100.0);
    s.shift = true;
    s.alt = true;
    input.pressed(s, Button::LEFT);
    let event = log.last("mousedown").event;
    assert!(event.shiftKey && event.altKey && !event.ctrlKey);
    input.wheel(s, 0.0, 1.0, false);
    assert!(log.last("mousewheel").event.shiftKey);
}

// ------------------------------------------------------------------ Leaving the view

#[test]
fn global_out_is_sent_once_per_exit() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, true);
    input.moved(at(100.0, 100.0), Button::NONE);
    input.exited(at(201.0, 100.0), false);
    input.exited(at(201.0, 100.0), false);
    assert_eq!(log.take(), ["mousemove", "globalout"]);
    input.moved(at(100.0, 100.0), Button::NONE);
    input.exited(at(201.0, 100.0), false);
    assert_eq!(log.take(), ["mousemove", "globalout"]);
}

/// [DRAG_OUTSIDE] in Handler.rs.
#[test]
fn drag_continues_outside_the_view() {
    let (input, zr, el) = make_scene(true);
    let log = EventLog::new(&zr, false);
    input.pressed(at(100.0, 100.0), Button::LEFT);
    input.moved(at(150.0, 100.0), Button::LEFT);
    input.moved(at(260.0, 100.0), Button::LEFT);
    input.exited(at(260.0, 100.0), true);
    assert_eq!(log.take(), ["mousedown"], "no globalout while dragging");
    assert_eq!(el.tf().x, 160.0);
    input.released(at(270.0, 100.0), Button::LEFT);
    assert_eq!(log.take(), ["mouseup", "globalout"], "no click outside");
    input.exited(at(270.0, 100.0), false);
    assert_eq!(log.take(), [] as [&str; 0]);
}

#[test]
fn drag_out_and_back_is_an_ordinary_release() {
    let (input, zr, _) = make_scene(true);
    let log = EventLog::new(&zr, false);
    input.pressed(at(100.0, 100.0), Button::LEFT);
    input.moved(at(260.0, 100.0), Button::LEFT);
    input.moved(at(120.0, 100.0), Button::LEFT);
    input.released(at(120.0, 100.0), Button::LEFT);
    // zrender drops the click that ends a drag.
    assert_eq!(log.take(), ["mousedown", "mouseup"]);
    input.exited(at(260.0, 100.0), false);
    assert_eq!(log.take(), ["globalout"]);
}

#[test]
fn coalesced_move_keeps_its_place_in_the_sequence() {
    let (input, zr, _) = make_scene(false);
    input.coalesces_moves.set(true);
    let log = EventLog::new(&zr, true);
    input.moved(at(60.0, 60.0), Button::NONE);
    input.moved(at(100.0, 100.0), Button::NONE);
    assert_eq!(log.take(), [] as [&str; 0]);
    input.flush_pending_move();
    input.flush_pending_move();
    assert_eq!(log.take(), ["mousemove"]);
    assert_eq!(log.last("mousemove").event.zrX, 100.0);
    input.moved(at(110.0, 100.0), Button::NONE);
    input.pressed(at(110.0, 100.0), Button::LEFT);
    input.moved(at(111.0, 100.0), Button::LEFT);
    input.released(at(111.0, 100.0), Button::LEFT);
    input.moved(at(112.0, 100.0), Button::NONE);
    input.exited(at(201.0, 100.0), false);
    assert_eq!(log.take(), ["mousemove", "mousedown", "mousemove", "mouseup", "click", "mousemove", "globalout"]);
}

// ------------------------------------------------------------------ Wheel and pinch

#[test]
fn wheel_delta_is_normalized_like_in_a_browser() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, false);
    let mut delta = |dx: f64, dy: f64, precise: bool| -> Option<f64> {
        input.wheel(at(100.0, 100.0), dx, dy, precise);
        let sent = !log.take().is_empty();
        sent.then(|| log.last("mousewheel").wheelDelta)
    };
    assert_eq!(delta(0.0, 4.0, true), Some(0.1));
    assert_eq!(delta(0.0, -40.0, true), Some(-1.0));
    assert_eq!(delta(0.0, 1.0, false), Some(1.0));
    assert_eq!(delta(8.0, 0.0, true), Some(0.2), "horizontal");
    assert_eq!(delta(8.0, -4.0, true), Some(-0.1), "vertical first");
    assert_eq!(delta(0.0, 0.0, true), None, "begin and end of a gesture");
}

#[test]
fn wheel_reports_whether_it_was_used() {
    let (input, zr, el) = make_scene(false);
    let _keep = zr;
    assert!(!input.wheel(at(100.0, 100.0), 0.0, 1.0, false));
    el.events.on("mousewheel", |event| event.stop());
    assert!(input.wheel(at(100.0, 100.0), 0.0, 1.0, false));
    assert!(!input.wheel(at(10.0, 10.0), 0.0, 1.0, false));
}

#[test]
fn pinch_without_change_is_not_sent() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, false);
    input.pinched(at(100.0, 100.0), 1.0);
    assert_eq!(log.take(), [] as [&str; 0]);
    input.pinched(at(100.0, 90.0), 1.05);
    assert_eq!(log.take(), ["pinch"]);
    let pinch = log.last("pinch");
    assert_eq!((pinch.pinchScale, pinch.pinchX, pinch.pinchY), (1.05, 100.0, 90.0));
}

// ------------------------------------------------------------------ Touch

fn finger(id: i64, x: f64, y: f64) -> TouchSample {
    TouchSample { id, x, y }
}

#[test]
fn tap_is_a_click() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, true);
    for count in 1..=2 {
        let mut s = at(0.0, 0.0);
        s.click_count = count;
        input.touches(TouchPhase::Began, &[finger(1, 100.0, 100.0)], s, Button::LEFT);
        input.touches(TouchPhase::Ended, &[finger(1, 100.0, 100.0)], s, Button::LEFT);
    }
    assert_eq!(
        log.take(),
        ["mousemove", "mousedown", "mouseup", "click", "mousemove", "mousedown", "mouseup", "click", "dblclick"]
    );
    assert!(log.last("click").event.zrByTouch);

    input.touches(TouchPhase::Began, &[finger(1, 100.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    input.touches(TouchPhase::Cancelled, &[finger(1, 100.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    assert_eq!(log.take(), ["mousemove", "mousedown", "mouseup"]);
}

#[test]
fn first_finger_drives_the_pointer() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, true);
    input.touches(TouchPhase::Began, &[finger(1, 100.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    input.touches(TouchPhase::Began, &[finger(2, 20.0, 20.0)], at(0.0, 0.0), Button::LEFT);
    input.touches(TouchPhase::Moved, &[finger(2, 10.0, 10.0)], at(0.0, 0.0), Button::LEFT);
    assert_eq!(log.last("mousemove").event.zrX, 100.0);
    input.touches(TouchPhase::Moved, &[finger(1, 110.0, 100.0), finger(2, 5.0, 5.0)], at(0.0, 0.0), Button::LEFT);
    assert_eq!(log.last("mousemove").event.zrX, 110.0);
    input.touches(TouchPhase::Ended, &[finger(1, 110.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    assert_eq!(log.last("mouseup").event.zrX, 110.0);
    input.touches(TouchPhase::Moved, &[finger(2, 6.0, 6.0)], at(0.0, 0.0), Button::LEFT);
    assert_eq!(log.last("mousemove").event.zrX, 6.0);
}

/// The platform's recognizer reports the pinch, so the two fingers must not do it again.
#[test]
fn two_fingers_alone_send_no_pinch() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, false);
    input.touches(TouchPhase::Began, &[finger(1, 90.0, 100.0), finger(2, 110.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    input.touches(TouchPhase::Moved, &[finger(1, 80.0, 100.0), finger(2, 120.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    input.touches(TouchPhase::Moved, &[finger(1, 70.0, 100.0), finger(2, 130.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    input.touches(TouchPhase::Ended, &[finger(1, 70.0, 100.0), finger(2, 130.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    assert!(!log.take().contains(&"pinch"));
}

/// A hovering pointer, whose moves are collected until the next frame, presses as a touch.
#[test]
fn a_waiting_move_is_sent_before_a_touch() {
    let (input, zr, el) = make_scene(true);
    input.coalesces_moves.set(true);
    let log = EventLog::new(&zr, true);
    input.moved(at(80.0, 80.0), Button::NONE);
    input.touches(TouchPhase::Began, &[finger(1, 100.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    input.flush_pending_move(); // the next frame
    input.touches(TouchPhase::Ended, &[finger(1, 100.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    assert_eq!(log.take(), ["mousemove", "mousemove", "mousedown", "mouseup", "click"]);
    assert_eq!([el.tf().x, el.tf().y], [0.0, 0.0], "the press did not move");

    input.moved(at(80.0, 80.0), Button::NONE);
    input.pinched(at(100.0, 100.0), 1.1);
    input.flush_pending_move();
    assert_eq!(log.take(), ["mousemove", "pinch"]);
}

#[test]
fn secondary_button_of_an_indirect_pointer() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, false);
    input.touches(TouchPhase::Began, &[finger(1, 100.0, 100.0)], at(0.0, 0.0), Button::RIGHT);
    input.touches(TouchPhase::Ended, &[finger(1, 100.0, 100.0)], at(0.0, 0.0), Button::RIGHT);
    assert_eq!(log.take(), ["mousedown", "contextmenu", "mouseup"]);
    assert_eq!(log.last("contextmenu").event.which, 3);
}

#[test]
fn a_touch_that_stays_down_is_not_a_click() {
    let (input, zr, _) = make_scene(false);
    let log = EventLog::new(&zr, false);
    input.touches(TouchPhase::Began, &[finger(1, 100.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    // The platform clock of the test advances 16 ms per call; a long press passes the 300 ms delay.
    for _ in 0..30 {
        platform::getTime();
    }
    input.touches(TouchPhase::Ended, &[finger(1, 100.0, 100.0)], at(0.0, 0.0), Button::LEFT);
    assert!(!log.take().contains(&"click"));
}

// ------------------------------------------------------------------ Animation loop

struct TestClock {
    running: Rc<Cell<bool>>,
    on_frame: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
}

impl FrameClock for TestClock {
    fn start(&self, on_frame: Box<dyn Fn()>) {
        self.running.set(true);
        *self.on_frame.borrow_mut() = Some(Rc::from(on_frame));
    }
    fn stop(&self) {
        self.running.set(false);
        *self.on_frame.borrow_mut() = None;
    }
}

#[test]
fn the_clock_runs_only_while_the_animation_asks_for_frames() {
    let now = Rc::new(Cell::new(0.0));
    platform::setPlatformAPI(|p| p.getTime = Rc::new(move || now.replace(now.get() + 16.0)));
    let zr = ZRender::new(Box::new(StubPainter), ZRenderInitOpt::default());
    let running = Rc::new(Cell::new(false));
    let on_frame: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::default();
    let clock = TestClock { running: running.clone(), on_frame: on_frame.clone() };
    let animation_loop = AnimationLoop::new(Box::new(clock), &zr.animation, None);

    animation_loop.start();
    assert!(running.get(), "a fresh chart wants a first frame");
    let tick = || {
        let f = on_frame.borrow().clone();
        f.unwrap()();
    };
    // The first frame paints; after ten still frames the animation sleeps and releases the clock.
    for _ in 0..12 {
        tick();
    }
    assert!(!running.get(), "a still chart costs nothing");

    zr.refresh();
    assert!(running.get(), "refresh() wakes the clock through onStartLoop");
    tick();

    // Hold the clock while nobody can see the frames.
    animation_loop.set_suspended(true);
    assert!(!running.get());
    animation_loop.set_suspended(false);
    assert!(running.get());

    animation_loop.stop();
    assert!(!running.get());
}
