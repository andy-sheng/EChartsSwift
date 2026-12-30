// Ported from echarts/src/component/parallel/ParallelView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Value};
use zrender::core::HandlerId;
use zrender::ElementEvent;

use crate::coord::parallel::{parallelOf, SlidedAxisExpandBehavior};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::throttle::{clear, createOrUpdate, ThrottleType, ThrottledFunction};
use crate::view::{View, ViewHooks};

const CLICK_THRESHOLD: f64 = 5.0; // > 4

#[derive(Default)]
pub struct ParallelView {
    state: Rc<ParallelViewState>,
}

#[derive(Default)]
struct ParallelViewState {
    _model: RefCell<Option<Rc<ComponentModel>>>,
    _api: RefCell<Option<Api>>,
    _mouseDownPoint: Cell<Option<[f64; 2]>>,
    _handlers: Cell<Option<[HandlerId; 3]>>,

    /// upstream: the method `_throttledDispatchExpand` that `createOrUpdate` has replaced
    _throttledDispatchExpand: RefCell<Option<Rc<ThrottledFunction>>>,
    /// The argument of the last call of it
    _expandOpt: RefCell<Option<Object>>,
}

type ElementEventHandler = fn(&ParallelViewState, &ElementEvent);

const handlers: [(&str, ElementEventHandler); 3] = [
    ("mousedown", ParallelViewState::mousedown),
    ("mouseup", ParallelViewState::mouseup),
    ("mousemove", ParallelViewState::mousemove),
];

impl ViewHooks for ParallelView {
    fn render(&self, _: &Rc<View>, parallelModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value) {
        let state = &self.state;
        state._model.replace(Some(parallelModel.clone()));
        state._api.replace(Some(api.clone()));

        if state._handlers.get().is_none() {
            let events = &api.getZr().handler.events;
            state._handlers.set(Some(handlers.map(|(eventName, handler)| {
                let weak = Rc::downgrade(state);
                events.on(eventName, move |e: &ElementEvent| {
                    if let Some(state) = Weak::upgrade(&weak) {
                        handler(&state, e);
                    }
                })
            })));
        }
        let weak = Rc::downgrade(state);
        let origin = Rc::new(move || {
            if let Some(state) = weak.upgrade() {
                state._dispatchExpand(state._expandOpt.borrow().clone());
            }
        });
        let throttled = createOrUpdate(
            state._throttledDispatchExpand.borrow().as_ref(),
            origin,
            parallelModel.get("axisExpandRate").as_f64(),
            ThrottleType::FixRate,
        );
        state._throttledDispatchExpand.replace(throttled);
    }

    fn dispose(&self, _: &Rc<View>, _: &Rc<GlobalModel>, api: &Api) {
        let state = &self.state;
        clear(state._throttledDispatchExpand.take().as_ref());
        let zr = api.getZr();
        for ((eventName, _), id) in handlers.into_iter().zip(state._handlers.take().into_iter().flatten()) {
            zr.handler.events.off(Some(eventName), Some(id));
        }
    }
}

impl ParallelViewState {
    /// @internal
    /// @param {Object} [opt] If null, cancel the last action triggering for debounce.
    fn _throttledDispatchExpand(&self, opt: Option<Object>) {
        self._expandOpt.replace(opt.clone());
        let throttled = self._throttledDispatchExpand.borrow().clone();
        match throttled {
            Some(throttled) => throttled.call(),
            None => self._dispatchExpand(opt),
        }
    }

    /// @internal
    fn _dispatchExpand(&self, opt: Option<Object>) {
        let (Some(opt), Some(api)) = (opt, self._api.borrow().clone()) else { return };
        let mut payload = obj! { type: "parallelAxisExpand" };
        payload.extend(&opt);
        api.dispatchAction(payload.into());
    }

    fn mousedown(&self, e: &ElementEvent) {
        if self.checkTrigger("click") {
            self._mouseDownPoint.set(Some([e.offsetX, e.offsetY]));
        }
    }

    fn mouseup(&self, e: &ElementEvent) {
        if let (true, Some(mouseDownPoint)) = (self.checkTrigger("click"), self._mouseDownPoint.get()) {
            let point = [e.offsetX, e.offsetY];
            let dist = (mouseDownPoint[0] - point[0]).powi(2) + (mouseDownPoint[1] - point[1]).powi(2);

            if dist > CLICK_THRESHOLD {
                return;
            }

            let model = self._model.borrow().clone();
            if let Some(coordSys) = model.and_then(|model| parallelOf(&model)) {
                let result = coordSys.getSlidedAxisExpandWindow([e.offsetX, e.offsetY]);

                if result.behavior != SlidedAxisExpandBehavior::None {
                    self._dispatchExpand(Some(obj! {
                        axisExpandWindow: result.axisExpandWindow.map(Value::from).to_vec()
                    }));
                }
            }
        }

        self._mouseDownPoint.set(None);
    }

    fn mousemove(&self, e: &ElementEvent) {
        // Should do nothing when brushing.
        if self._mouseDownPoint.get().is_some() || !self.checkTrigger("mousemove") {
            return;
        }
        let Some(model) = self._model.borrow().clone() else { return };
        let Some(coordSys) = parallelOf(&model) else { return };
        let result = coordSys.getSlidedAxisExpandWindow([e.offsetX, e.offsetY]);

        let behavior = result.behavior;
        if let (SlidedAxisExpandBehavior::Jump, Some(throttled)) =
            (behavior, &*self._throttledDispatchExpand.borrow())
        {
            throttled.debounceNextCall(model.get("axisExpandDebounce").to_number());
        }
        self._throttledDispatchExpand(match behavior {
            // Cancel the last trigger, in case that mouse slide out of the area quickly.
            SlidedAxisExpandBehavior::None => None,
            behavior => Some(obj! {
                axisExpandWindow: result.axisExpandWindow.map(Value::from).to_vec(),
                // Jumping uses animation, and sliding suppresses animation.
                animation: if behavior == SlidedAxisExpandBehavior::Jump {
                    Value::Null
                } else {
                    // Disable animation.
                    obj! { duration: 0.0 }.into()
                }
            }),
        });
    }

    fn checkTrigger(&self, triggerOn: &str) -> bool {
        self._model.borrow().as_ref().is_some_and(|model| {
            model.get("axisExpandable").truthy() && model.get("axisExpandTriggerOn").is(triggerOn)
        })
    }
}
