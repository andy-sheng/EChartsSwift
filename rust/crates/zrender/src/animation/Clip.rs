// Ported from zrender/src/animation/Clip.ts — keep in sync with upstream
//! 动画主控制器

use super::{AnimationEasing, EasingFunc};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

pub struct ClipProps {
    pub life: f64,
    pub delay: f64,
    pub loop_: bool,
    /// Gets the eased percent. Returns false if whoever wanted the animation is gone, and the clip ends.
    pub onframe: Box<dyn Fn(f64) -> bool>,
    pub ondestroy: Box<dyn Fn()>,
    pub onrestart: Box<dyn Fn()>,
}

impl Default for ClipProps {
    fn default() -> ClipProps {
        ClipProps {
            life: 1000.0,
            delay: 0.0,
            loop_: false,
            onframe: Box::new(|_| true),
            ondestroy: Box::new(|| {}),
            onrestart: Box::new(|| {}),
        }
    }
}

pub struct Clip {
    _life: f64,
    _delay: f64,

    _inited: Cell<bool>,
    _startTime: Cell<f64>, // 开始时间单位毫秒

    _pausedTime: Cell<f64>,
    _paused: Cell<bool>,

    pub loop_: bool,
    easingFunc: RefCell<Option<EasingFunc>>,

    onframe: Box<dyn Fn(f64) -> bool>,
    pub(super) ondestroy: Box<dyn Fn()>,
    onrestart: Box<dyn Fn()>,

    // For linked list in Animation. upstream marks with `animation` that the clip is in the list.
    pub(super) inList: Cell<bool>,
    pub(super) next: RefCell<Option<Rc<Clip>>>,
    pub(super) prev: RefCell<Weak<Clip>>,
}

impl Clip {
    pub fn new(opts: ClipProps) -> Rc<Clip> {
        Rc::new(Clip {
            _life: if opts.life == 0.0 || opts.life.is_nan() { 1000.0 } else { opts.life },
            // (NaN is falsy.)
            _delay: if opts.delay.is_nan() { 0.0 } else { opts.delay },
            _inited: Cell::new(false),
            _startTime: Cell::new(0.0),
            _pausedTime: Cell::new(0.0),
            _paused: Cell::new(false),
            loop_: opts.loop_,
            easingFunc: RefCell::new(None),
            onframe: opts.onframe,
            ondestroy: opts.ondestroy,
            onrestart: opts.onrestart,
            inList: Cell::new(false),
            next: RefCell::new(None),
            prev: RefCell::new(Weak::new()),
        })
    }

    /// Returns true when the clip is finished.
    pub fn step(&self, globalTime: f64, deltaTime: f64) -> bool {
        // Set startTime on first step, or _startTime may has milleseconds different between clips
        // PENDING
        if !self._inited.replace(true) {
            self._startTime.set(globalTime + self._delay);
        }

        if self._paused.get() {
            self._pausedTime.set(self._pausedTime.get() + deltaTime);
            return false;
        }

        let life = self._life;
        let elapsedTime = globalTime - self._startTime.get() - self._pausedTime.get();
        let mut percent = elapsedTime / life;

        // PENDING: Not begin yet. Still run the loop.
        // In the case callback needs to be invoked.
        // Or want to update to the begin state at next frame when `setToFinal` and `delay` are both used.
        // To avoid the unexpected blink.
        if percent < 0.0 {
            percent = 0.0;
        }

        percent = percent.min(1.0);

        let easingFunc = self.easingFunc.borrow().clone();
        let schedule = easingFunc.map_or(percent, |f| f(percent));

        if !(self.onframe)(schedule) {
            return true;
        }

        // 结束
        if percent == 1.0 {
            if !self.loop_ {
                return true;
            }
            // Restart
            let remainder = elapsedTime % life;
            self._startTime.set(globalTime - remainder);
            self._pausedTime.set(0.0);

            (self.onrestart)();
        }

        false
    }

    /// upstream: `clip.onframe(percent)`
    pub(super) fn frame(&self, percent: f64) {
        (self.onframe)(percent);
    }

    pub fn pause(&self) {
        self._paused.set(true);
    }

    pub fn resume(&self) {
        self._paused.set(false);
    }

    pub fn setEasing(&self, easing: &AnimationEasing) {
        *self.easingFunc.borrow_mut() = easing.func();
    }
}
