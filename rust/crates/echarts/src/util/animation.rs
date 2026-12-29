// Ported from echarts/src/util/animation.ts — keep in sync with upstream

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use jsvalue::Object;
use zrender::animation::AnimationEasing;
use zrender::element::ElementAnimateConfig;
use zrender::El;

struct AnimationWrapStorage {
    el: El,
    target: Object,
    duration: f64,
    delay: f64,
    easing: Option<AnimationEasing>,
}

/// Animate multiple elements with a single done-callback.
///
/// @example
///  animation
///      .createWrap()
///      .add(el1, {x: 10, y: 10})
///      .add(el2, {shape: {width: 500}, style: {fill: 'red'}}, 400)
///      .done(function () { // done })
///      .start('cubicOut');
#[derive(Default)]
pub struct AnimationWrap {
    _storage: Vec<AnimationWrapStorage>,
    _elExistsMap: HashSet<u32>,
    _finishedCallback: Option<Rc<dyn Fn()>>,
}

impl AnimationWrap {
    /// Caution: a el can only be added once, otherwise 'done'
    /// might not be called. This method checks this (by el.id),
    /// suppresses adding and returns false when existing el found.
    ///
    /// @return Whether adding succeeded.
    pub fn add(&mut self, el: &El, target: Object, duration: f64, delay: f64, easing: Option<AnimationEasing>) -> bool {
        if !self._elExistsMap.insert(el.id) {
            return false;
        }

        self._storage.push(AnimationWrapStorage { el: el.clone(), target, duration, delay, easing });

        true
    }

    /// Only execute when animation done/aborted.
    pub fn finished(mut self, callback: impl Fn() + 'static) -> AnimationWrap {
        self._finishedCallback = Some(Rc::new(callback));
        self
    }

    /// Will stop exist animation firstly.
    pub fn start(self) {
        let count = Rc::new(Cell::new(self._storage.len() as isize));
        let finishedCallback = self._finishedCallback;

        let checkTerminate: Rc<dyn Fn()> = Rc::new(move || {
            count.set(count.get() - 1);
            if count.get() <= 0 {
                // Guard.
                if let Some(finishedCallback) = &finishedCallback {
                    finishedCallback();
                }
            }
        });

        for item in self._storage {
            item.el.animateTo(
                &item.target,
                &ElementAnimateConfig {
                    duration: Some(item.duration),
                    delay: Some(item.delay),
                    easing: item.easing,
                    setToFinal: true,
                    done: Some(checkTerminate.clone()),
                    aborted: Some(checkTerminate.clone()),
                    ..Default::default()
                },
                None,
            );
        }
    }
}

pub fn createWrap() -> AnimationWrap {
    AnimationWrap::default()
}
