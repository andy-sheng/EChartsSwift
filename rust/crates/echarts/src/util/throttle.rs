// Ported from echarts/src/util/throttle.ts — keep in sync with upstream

use std::cell::Cell;
use std::rc::Rc;

use zrender::core::platform;

// (Upstream stamps ORIGIN_METHOD, RATE and THROTTLE_TYPE onto the throttled function and replaces the method
// on the object. Rust methods cannot be replaced, so the throttled function is a value that its owner stores,
// and the markers are its fields; see `createOrUpdate`.)

pub type ThrottleFunction = Rc<dyn Fn()>;

/// upstream: `export type ThrottleType = 'fixRate' | 'debounce'`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrottleType {
    FixRate,
    Debounce,
}

/// The throttled function with its `ThrottleController`: upstream's `T & ThrottleController`.
pub struct ThrottledFunction {
    fn_: ThrottleFunction,

    delay: f64,
    debounce: bool,

    // The locals that upstream captures in the closure.
    lastCall: Cell<f64>,
    lastExec: Cell<f64>,
    /// A `platform::setTimeout` id; `0` is none.
    timer: Cell<f64>,
    debounceNextCall: Cell<f64>,

    // The markers of `createOrUpdate`, see above.
    originMethod: ThrottleFunction,
    throttleType: ThrottleType,
    rate: f64,
}

impl ThrottledFunction {
    /// upstream: `function exec()`
    fn exec(self: &Rc<Self>) {
        self.lastExec.set(platform::getTime());
        self.timer.set(0.0);
        (self.fn_)();
    }

    /// upstream: `const cb = function (...cbArgs)`
    pub fn call(self: &Rc<Self>) {
        let currCall = platform::getTime();
        let debounceNextCall = self.debounceNextCall.get();
        let thisDelay = if debounceNextCall != 0.0 { debounceNextCall } else { self.delay };
        let thisDebounce = debounceNextCall != 0.0 || self.debounce;
        self.debounceNextCall.set(0.0);
        let diff = currCall - (if thisDebounce { self.lastCall.get() } else { self.lastExec.get() }) - thisDelay;

        platform::clearTimeout(self.timer.replace(0.0));

        // Here we should make sure that: the `exec` SHOULD NOT be called later
        // than a new call of `cb`, that is, preserving the command order. Consider
        // calculating "scale rate" when roaming as an example. When a call of `cb`
        // happens, either the `exec` is called dierectly, or the call is delayed.
        // But the delayed call should never be later than next call of `cb`. Under
        // this assurance, we can simply update view state each time `dispatchAction`
        // triggered by user roaming, but not need to add extra code to avoid the
        // state being "rolled-back".
        if thisDebounce {
            self.schedule(thisDelay);
        } else if diff >= 0.0 {
            self.exec();
        } else {
            self.schedule(-diff);
        }

        self.lastCall.set(currCall);
    }

    /// upstream: `timer = setTimeout(exec, ms)`
    fn schedule(self: &Rc<Self>, ms: f64) {
        let this = Rc::downgrade(self);
        let timer = platform::setTimeout(
            move || {
                if let Some(this) = this.upgrade() {
                    this.exec();
                }
            },
            ms,
        );
        self.timer.set(timer);
    }

    /// Clear throttle.
    pub fn clear(&self) {
        platform::clearTimeout(self.timer.replace(0.0));
    }

    /// Enable debounce once.
    pub fn debounceNextCall(&self, debounceDelay: f64) {
        self.debounceNextCall.set(debounceDelay);
    }
}

/// @param delay Unit: ms.
/// @param debounce
///        true: If call interval less than `delay`, only the last call works.
///        false: If call interval less than `delay, call works on fixed rate.
/// @return throttled fn.
pub fn throttle(fn_: ThrottleFunction, delay: f64, debounce: bool) -> Rc<ThrottledFunction> {
    throttleWithMarkers(fn_.clone(), delay, debounce, fn_.clone(), ThrottleType::FixRate, delay)
}

fn throttleWithMarkers(
    fn_: ThrottleFunction,
    delay: f64,
    debounce: bool,
    originMethod: ThrottleFunction,
    throttleType: ThrottleType,
    rate: f64,
) -> Rc<ThrottledFunction> {
    Rc::new(ThrottledFunction {
        fn_,
        // upstream: `delay = delay || 0`
        delay: if delay != 0.0 && !delay.is_nan() { delay } else { 0.0 },
        debounce,
        lastCall: Cell::new(0.0),
        lastExec: Cell::new(0.0),
        timer: Cell::new(0.0),
        debounceNextCall: Cell::new(0.0),
        originMethod,
        throttleType,
        rate,
    })
}

/// Create throttle method or update throttle rate.
///
/// The caller stores the result where upstream replaces the method on the object, and calls it with `call()`
/// where upstream calls the method. `existing` is what is stored there, `None` before the first call.
/// `None` is returned where upstream leaves the original method on the object: the caller stores it and
/// calls `origin` directly.
///
/// upstream: `export function createOrUpdate(obj, fnAttr, rate, throttleType)`
pub fn createOrUpdate(
    existing: Option<&Rc<ThrottledFunction>>,
    origin: ThrottleFunction,
    rate: f64,
    throttleType: ThrottleType,
) -> Option<Rc<ThrottledFunction>> {
    let originFn = existing.map(|fn_| fn_.originMethod.clone()).unwrap_or(origin);
    let lastThrottleType = existing.map(|fn_| fn_.throttleType);
    let lastRate = existing.map(|fn_| fn_.rate);

    if lastRate != Some(rate) || lastThrottleType != Some(throttleType) {
        if rate == 0.0 || rate.is_nan() {
            return None;
        }
        return Some(throttleWithMarkers(
            originFn.clone(),
            rate,
            throttleType == ThrottleType::Debounce,
            originFn,
            throttleType,
            rate,
        ));
    }
    existing.cloned()
}

/// Clear throttle. Example see throttle.createOrUpdate.
///
/// upstream: `export function clear(obj, fnAttr)`. The caller stores `None` afterwards.
pub fn clear(existing: Option<&Rc<ThrottledFunction>>) {
    if let Some(existing) = existing {
        existing.clear();
    }
}
