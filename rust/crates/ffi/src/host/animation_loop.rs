// Ported from Sources/RenderCore/Host/AnimationLoop.swift — keep in sync
//
// zrender's `Animation` expects the *host* to supply the per-frame tick that the browser provides via
// `requestAnimationFrame` (see Animation.rs `frame`). This file is that platform glue: a small driver
// that calls `Animation::frame()` on a real frame clock and lets the resulting `stage.update` flow
// drive the painter (`Animation::frame -> stage.update -> ZRender::_flush -> _refresh -> painter.refresh`).
//
// Like a browser, which only calls back when a frame was requested, the clock runs only while the
// animation asks for frames: a ZRender stops its loop after some frames without a change, and starts it
// again with the next `refresh()` or `wakeUp()`. A chart that shows nothing new costs no CPU time.

use std::cell::Cell;
use std::rc::Rc;
use zrender::animation::Animation;

/// The source of the frames of a platform: `CADisplayLink`, `Choreographer`, a timer.
pub trait FrameClock {
    /// Call `on_frame` for each frame, on the thread of the chart, until `stop()`.
    fn start(&self, on_frame: Box<dyn Fn()>);
    fn stop(&self);
}

pub struct AnimationLoop {
    clock: Box<dyn FrameClock>,

    /// Called once per frame on the thread of the chart, before the animation advances. An input that
    /// waits for it has to start the loop, see `ZRender::wakeUp()`.
    before_step: Option<Box<dyn Fn()>>,

    /// The animation that decides whether frames are needed.
    animation: Rc<Animation>,

    started: Cell<bool>,

    /// Hold the clock while nobody can see the frames. Animations do not wait: like those of a browser
    /// tab in the background, they are where they would have been when the frames continue.
    suspended: Cell<bool>,

    /// Whether the clock is ticking.
    ticking: Cell<bool>,
}

impl AnimationLoop {
    /// Drive a zrender `Animation`, only while its loop is running. Uses `Animation::setOnStartLoop`.
    pub fn new(
        clock: Box<dyn FrameClock>, animation: &Rc<Animation>, before_step: Option<Box<dyn Fn()>>,
    ) -> Rc<AnimationLoop> {
        let this = Rc::new(AnimationLoop {
            clock,
            before_step,
            animation: animation.clone(),
            started: Cell::new(false),
            suspended: Cell::new(false),
            ticking: Cell::new(false),
        });
        let weak = Rc::downgrade(&this);
        animation.setOnStartLoop(move || {
            if let Some(this) = weak.upgrade() {
                this.update_clock();
            }
        });
        this
    }

    /// Begin driving frames. Idempotent.
    pub fn start(self: &Rc<Self>) {
        self.started.set(true);
        self.update_clock();
    }

    /// Stop driving frames and release the clock. Idempotent.
    pub fn stop(self: &Rc<Self>) {
        let was_started = self.started.replace(false);
        self.update_clock();
        if was_started {
            self.apply_pending_changes();
        }
    }

    pub fn is_suspended(&self) -> bool {
        self.suspended.get()
    }

    pub fn set_suspended(self: &Rc<Self>, suspended: bool) {
        let before = self.suspended.replace(suspended);
        self.update_clock();
        if suspended && !before {
            self.apply_pending_changes();
        }
    }

    /// Something may wait for the next frame, such as the states of a chart that were changed just now. An image
    /// of the scene can be asked for before the clock runs again, if it ever does.
    fn apply_pending_changes(&self) {
        if self.animation.isRunning() {
            self.animation.events.trigger("frame", &0.0);
        }
    }

    /// Whether the clock is ticking.
    pub fn is_ticking(&self) -> bool {
        self.ticking.get()
    }

    fn update_clock(self: &Rc<Self>) {
        let needed = self.started.get() && !self.suspended.get() && self.animation.isRunning();
        if needed == self.ticking.get() {
            return;
        }
        self.ticking.set(needed);
        if needed {
            let weak = Rc::downgrade(self);
            self.clock.start(Box::new(move || {
                if let Some(this) = weak.upgrade() {
                    this.tick();
                }
            }));
        } else {
            self.clock.stop();
        }
    }

    fn tick(self: &Rc<Self>) {
        if !self.ticking.get() {
            return;
        }
        if let Some(before_step) = &self.before_step {
            before_step();
        }
        self.animation.frame();
        self.update_clock();
    }
}

impl Drop for AnimationLoop {
    fn drop(&mut self) {
        if self.ticking.get() {
            self.clock.stop();
        }
    }
}
