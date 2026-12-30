// Ported from zrender/src/animation/Animation.ts — keep in sync with upstream
//! Animation main class, dispatch and manage all animation controllers

// TODO Additive animation
// http://iosoteric.com/additive-animations-animatewithduration-in-ios-8/
// https://developer.apple.com/videos/wwdc2014/#236

use super::{AnimationTarget, Animator, Clip};
use crate::core::{platform, Eventful};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

#[derive(Default)]
pub struct Animation {
    /// The event `frame` has the milliseconds since the last one.
    pub events: Eventful<f64>,

    /// upstream: `stage.update`
    stageUpdate: RefCell<Option<Rc<dyn Fn()>>>,

    /// The animation runs again: the host starts its frame clock. Set by the animation loop of the host.
    ///
    /// upstream: `_startLoop` calls `requestAnimationFrame` itself.
    onStartLoop: RefCell<Option<Rc<dyn Fn()>>>,

    // Use linked list to store clip
    _head: RefCell<Option<Rc<Clip>>>,
    _tail: RefCell<Weak<Clip>>,

    _running: Cell<bool>,

    _time: Cell<f64>,
    _pausedTime: Cell<f64>,
    _pauseStart: Cell<f64>,

    _paused: Cell<bool>,

    /// Animators of `animate`, which no element owns.
    _ownAnimators: RefCell<Vec<Rc<Animator>>>,
}

impl Animation {
    pub fn new() -> Rc<Animation> {
        Rc::new(Animation::default())
    }

    pub fn setStageUpdate(&self, update: impl Fn() + 'static) {
        *self.stageUpdate.borrow_mut() = Some(Rc::new(update));
    }

    pub fn setOnStartLoop(&self, onStartLoop: impl Fn() + 'static) {
        *self.onStartLoop.borrow_mut() = Some(Rc::new(onStartLoop));
    }

    /// Add clip
    pub fn addClip(&self, clip: &Rc<Clip>) {
        if clip.inList.get() {
            // Clip has been added
            self.removeClip(clip);
        }

        let tail = self._tail.borrow().upgrade();
        match tail {
            None => *self._head.borrow_mut() = Some(clip.clone()),
            Some(tail) => {
                *tail.next.borrow_mut() = Some(clip.clone());
                *clip.prev.borrow_mut() = Rc::downgrade(&tail);
                *clip.next.borrow_mut() = None;
            }
        }
        *self._tail.borrow_mut() = Rc::downgrade(clip);
        clip.inList.set(true);
    }

    /// Add animator
    pub fn addAnimator(self: &Rc<Self>, animator: &Rc<Animator>) {
        animator.setAnimation(Some(self));
        if let Some(clip) = animator.getClip() {
            self.addClip(&clip);
        }
    }

    /// Delete animation clip
    pub fn removeClip(&self, clip: &Rc<Clip>) {
        if !clip.inList.replace(false) {
            return;
        }
        let prev = std::mem::take(&mut *clip.prev.borrow_mut()).upgrade();
        let next = clip.next.borrow_mut().take();
        match &next {
            Some(next) => *next.prev.borrow_mut() = prev.as_ref().map_or_else(Weak::new, Rc::downgrade),
            // Is tail
            None => *self._tail.borrow_mut() = prev.as_ref().map_or_else(Weak::new, Rc::downgrade),
        }
        match prev {
            Some(prev) => *prev.next.borrow_mut() = next,
            // Is head
            None => *self._head.borrow_mut() = next,
        }
    }

    /// Delete animation clip
    pub fn removeAnimator(&self, animator: &Rc<Animator>) {
        if let Some(clip) = animator.getClip() {
            self.removeClip(&clip);
        }
        animator.setAnimation(None);
    }

    pub fn update(&self, notTriggerFrameAndStageUpdate: bool) {
        let time = platform::getTime() - self._pausedTime.get();
        let delta = time - self._time.get();
        let mut clip = self._head.borrow().clone();

        while let Some(current) = clip {
            // Save the nextClip before step.
            // So the loop will not been affected if the clip is removed in the callback
            let nextClip = current.next.borrow().clone();
            if current.step(time, delta) {
                (current.ondestroy)();
                self.removeClip(&current);
            }
            clip = nextClip;
        }

        self._time.set(time);

        if !notTriggerFrameAndStageUpdate {
            // 'frame' should be triggered before stage, because upper application
            // depends on the sequence (e.g., echarts-stream and finish
            // event judge)
            self.events.trigger("frame", &delta);

            let update = self.stageUpdate.borrow().clone();
            if let Some(update) = update {
                update();
            }
        }
    }

    /// Whether the host has to call `frame` with every frame of its display.
    ///
    /// upstream: `_startLoop` calls `requestAnimationFrame` itself.
    pub fn isRunning(&self) -> bool {
        self._running.get()
    }

    /// What upstream does in a callback of `requestAnimationFrame`.
    pub fn frame(&self) {
        if self._running.get() && !self._paused.get() {
            self.update(false);
        }
    }

    /// Start animation.
    pub fn start(&self) {
        if self._running.replace(true) {
            return;
        }

        self._time.set(platform::getTime());
        self._pausedTime.set(0.0);

        let onStartLoop = self.onStartLoop.borrow().clone();
        if let Some(onStartLoop) = onStartLoop {
            onStartLoop();
        }
    }

    /// Stop animation.
    pub fn stop(&self) {
        self._running.set(false);
    }

    /// Pause animation.
    pub fn pause(&self) {
        if !self._paused.replace(true) {
            self._pauseStart.set(platform::getTime());
        }
    }

    /// Resume animation.
    pub fn resume(&self) {
        if self._paused.replace(false) {
            self._pausedTime.set(self._pausedTime.get() + platform::getTime() - self._pauseStart.get());
        }
    }

    /// Clear animation.
    pub fn clear(&self) {
        let mut clip = self._head.borrow_mut().take();
        while let Some(current) = clip {
            clip = current.next.borrow_mut().take();
            *current.prev.borrow_mut() = Weak::new();
            current.inList.set(false);
        }
        *self._tail.borrow_mut() = Weak::new();
        self._ownAnimators.borrow_mut().clear();
    }

    /// Whether animation finished.
    pub fn isFinished(&self) -> bool {
        self._head.borrow().is_none()
    }

    /// Creat animator for a target, whose props can be animated.
    // TODO Gap
    pub fn animate(self: &Rc<Self>, target: Rc<dyn AnimationTarget>, loop_: bool) -> Rc<Animator> {
        // Start animation loop
        self.start();

        let animator = Animator::new(target, loop_, false, None);
        self.addAnimator(&animator);

        let mut own = self._ownAnimators.borrow_mut();
        own.retain(|a| a.getClip().is_some());
        own.push(animator.clone());
        animator
    }
}

/// The clips are a list, and dropping a long list one inside of the other could overflow the stack.
impl Drop for Animation {
    fn drop(&mut self) {
        self.clear();
    }
}
