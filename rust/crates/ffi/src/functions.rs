//! Functions that cross the border, in both directions. Hand-written, not a translation.
//!
//! **A function of the host** — a `formatter`, a `renderItem` — goes over as the number that the host gave it, and becomes
//! a [`HostFunction`]. When the core no longer needs it, the host hears it through `release` of the platform.
//!
//! **A function of the core** — `api.coord` of a custom series, `stop` of an event — gets a number here when it is an
//! argument of a function of the host. The host can call it until the call of the host into the core that led there, like
//! `setOption` or a frame, returns. That is longer than the function of the host runs, because a function that it returns
//! may need its arguments, as the `stream` of a projection does. A later call finds nothing and returns `undefined`.
//!
//! One function of the core is made for later: the `callback` of the `formatter` of a tooltip, which shows a content that
//! has to be loaded. So a function that is itself an argument, not a member of one, stays until the same function of the
//! host is called again, or its chart is gone.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Func, Value};
use zrender::core::platform;

use crate::platform::{call_host, release_host_function};
use crate::value::forget_sent;

/// The chart whose option a function of the host came with. 0 for one that is registered for all charts.
pub type Owner = usize;

struct Exported {
    function: Func,
    /// Not only until the end of the turn
    kept: Option<Owner>,
}

#[derive(Default)]
struct State {
    /// How many calls of the host into the core are running, one inside of the other
    depth: usize,
    /// Counts the turns, so that the host can see when a new one begins.
    turn: u32,
    last_number: u64,
    exported: HashMap<u64, Exported>,
    /// The number of an exported function by its address
    numbers: HashMap<*const (), u64>,
    /// The number of a function of the host by its address
    of_host: HashMap<*const (), f64>,
    /// The functions that the host can forget at the end of the turn. (Not at once: that runs code of the app, and the
    /// core may be in the middle of something.)
    released: Vec<f64>,
}

thread_local!(static STATE: RefCell<State> = RefCell::default());

fn address(function: &Func) -> *const () {
    Rc::as_ptr(&function.0).cast()
}

/// The number of the present turn
pub fn turn() -> u32 {
    STATE.with_borrow(|state| state.turn)
}

/// The host calls the core. A turn is over when the outermost call returns.
pub fn enter() {
    STATE.with_borrow_mut(|state| state.depth += 1);
}

/// The host gets the control back.
pub fn leave() {
    let is_over = STATE.with_borrow_mut(|state| {
        state.depth -= 1;
        if state.depth == 0 {
            state.turn = state.turn.wrapping_add(1);
        }
        state.depth == 0
    });
    if !is_over {
        return;
    }
    forget_sent();
    // Dropping a function can release others, and forgetting one in the host can call the core again.
    let forgotten = STATE.with_borrow_mut(|state| {
        if state.exported.is_empty() {
            return HashMap::new();
        }
        let (kept, forgotten) = std::mem::take(&mut state.exported).into_iter().partition(|(_, e)| e.kept.is_some());
        state.exported = kept;
        state.numbers = state.exported.iter().map(|(number, e)| (address(&e.function), *number)).collect();
        forgotten
    });
    drop(forgotten);
    loop {
        let released = STATE.with_borrow_mut(|state| std::mem::take(&mut state.released));
        if released.is_empty() {
            return;
        }
        released.into_iter().for_each(release_host_function);
    }
}

/// How a function goes over to the host
pub enum Crossing {
    /// A function of the core, under its number
    Core(f64),
    /// One of its own
    Host(f64),
}

/// `None` for a function of the core if the host could not call it, because it gets the value for later.
pub fn export(function: &Func, can_be_called: bool) -> Option<Crossing> {
    STATE.with_borrow_mut(|state| {
        let address = address(function);
        if let Some(id) = state.of_host.get(&address) {
            return Some(Crossing::Host(*id));
        }
        if !can_be_called {
            return None;
        }
        let number = *state.numbers.entry(address).or_insert_with(|| {
            state.last_number += 1;
            state.exported.insert(state.last_number, Exported { function: function.clone(), kept: None });
            state.last_number
        });
        Some(Crossing::Core(number as f64))
    })
}

/// The host calls a function of the core.
pub fn call_exported(number: f64, args: &[Value]) -> Value {
    let function = STATE.with_borrow(|state| state.exported.get(&(number as u64)).map(|e| e.function.clone()));
    match function {
        Some(function) => (function.0)(args),
        None => {
            platform::log(
                "A function that was an argument of a callback is called after the callback, or on another thread. \
                 It returns nothing.",
            );
            Value::Undefined
        }
    }
}

fn forget(number: u64) {
    let forgotten = STATE.with_borrow_mut(|state| {
        let exported = state.exported.remove(&number);
        if let Some(exported) = &exported {
            state.numbers.remove(&address(&exported.function));
        }
        exported
    });
    drop(forgotten);
}

/// Forgets the functions that were kept for later for a chart.
pub fn forget_kept(owner: Owner) {
    let numbers: Vec<u64> = STATE.with_borrow(|state| {
        let ofOwner = state.exported.iter().filter(|(_, e)| e.kept == Some(owner));
        ofOwner.map(|(number, _)| *number).collect()
    });
    numbers.into_iter().for_each(forget);
}

struct HostFunction {
    id: f64,
    owner: Owner,
    address: Cell<*const ()>,
    /// The arguments of the last call that are functions
    kept: RefCell<Vec<u64>>,
}

impl HostFunction {
    fn call(&self, args: &[Value]) -> Value {
        for number in self.kept.take() {
            forget(number);
        }
        let result = call_host(self.id, args, self.owner);
        if args.iter().any(|arg| arg.as_func().is_some()) {
            STATE.with_borrow_mut(|state| {
                for number in args.iter().filter_map(|arg| state.numbers.get(&address(arg.as_func()?)).copied()) {
                    if let Some(exported) = state.exported.get_mut(&number) {
                        exported.kept = Some(self.owner);
                        self.kept.borrow_mut().push(number);
                    }
                }
            });
        }
        result
    }
}

impl Drop for HostFunction {
    fn drop(&mut self) {
        // (Nothing is left to do when the thread ends.)
        let _ = STATE.try_with(|state| {
            let mut state = state.borrow_mut();
            state.of_host.remove(&self.address.get());
            state.released.push(self.id);
        });
        for number in self.kept.take() {
            forget(number);
        }
    }
}

/// The function that the host keeps under `id`
pub fn host_function(id: f64, owner: Owner) -> Value {
    let host = Rc::new(HostFunction { id, owner, address: Cell::new(std::ptr::null()), kept: RefCell::default() });
    let function = Func(Rc::new({
        let host = host.clone();
        move |args: &[Value]| host.call(args)
    }));
    host.address.set(address(&function));
    STATE.with_borrow_mut(|state| state.of_host.insert(address(&function), id));
    Value::Func(function)
}
