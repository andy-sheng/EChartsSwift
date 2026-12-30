//! The platform functions of the host, per thread. Hand-written, not a translation.
//!
//! The host fills an [`EchPlatform`] with C function pointers and installs it with `ech_set_platform`
//! before it creates charts on the thread. A `NULL` function keeps the built-in default of the core.

use std::cell::Cell;
use std::ffi::{c_char, c_void, CStr};

use jsvalue::Value;
use zrender::core::platform::{self, setPlatformAPI, Platform};

use crate::chart::connect_toolbox;
use crate::functions::{call_exported, Owner};
use crate::value::{encode, encode_arguments, returned, EchValue};
use crate::{c_str, guarded};

/// `ech_platform` of the header. Every function gets the `ctx` back as its first argument.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EchPlatform {
    pub ctx: *mut c_void,
    /// Milliseconds of a monotonic clock. Only differences matter.
    pub get_time: Option<unsafe extern "C" fn(ctx: *mut c_void) -> f64>,
    /// The width of a text, given as UTF-16 units, in a CSS font like `"12px sans-serif"`.
    pub measure_text:
        Option<unsafe extern "C" fn(ctx: *mut c_void, text: *const u16, length: isize, font: *const c_char) -> f64>,
    /// Writes the width and the height of the image into `size` and returns true. When the host has to
    /// load the image first, it returns false and calls `ech_image_loaded` once the size is known.
    pub image_size:
        Option<unsafe extern "C" fn(ctx: *mut c_void, src: *const c_char, size: *mut f64) -> bool>,
    /// A message for the developer, like a wrong option or a caught panic.
    pub log_message: Option<unsafe extern "C" fn(ctx: *mut c_void, message: *const c_char)>,
    /// Opens a link that the user has clicked, in a target like `"_blank"`.
    pub open_link: Option<unsafe extern "C" fn(ctx: *mut c_void, link: *const c_char, target: *const c_char)>,
    /// Calls `ech_timer_fired(id)` once, after the delay in milliseconds, on this thread.
    pub schedule_timer: Option<unsafe extern "C" fn(ctx: *mut c_void, id: f64, delay: f64)>,
    /// Takes back a `schedule_timer` that has not fired.
    pub cancel_timer: Option<unsafe extern "C" fn(ctx: *mut c_void, id: f64)>,
    /// Calls the function the host keeps under `id`. The arguments are an array; the host puts the result into `result`
    /// with `ech_return_value`, or leaves it alone for `undefined`.
    pub call: Option<unsafe extern "C" fn(ctx: *mut c_void, id: f64, arguments: EchValue, result: *mut c_void)>,
    /// The core does not need the function `id` of the host any more, which can forget it.
    pub release: Option<unsafe extern "C" fn(ctx: *mut c_void, id: f64)>,
}

thread_local!(static HOST: Cell<Option<EchPlatform>> = const { Cell::new(None) });

/// Installs the platform functions for this thread. `NULL` restores all defaults.
///
/// # Safety
/// `host` is null or points to an `ech_platform` whose functions stay valid for the life of the thread.
#[no_mangle]
pub unsafe extern "C" fn ech_set_platform(host: *const EchPlatform) {
    crate::install_panic_hook();
    guarded((), || {
        zrender::contain::text::clearCache();
        if host.is_null() {
            HOST.set(None);
            setPlatformAPI(|p| {
                *p = Platform::default();
                connect_toolbox(p);
            });
            return;
        }
        let host = unsafe { *host };
        HOST.set(Some(host));
        setPlatformAPI(|p| {
            *p = Platform::default();
            connect_toolbox(p);
            if let Some(get_time) = host.get_time {
                p.getTime = std::rc::Rc::new(move || unsafe { get_time(host.ctx) });
            }
            if let Some(measure_text) = host.measure_text {
                p.measureText = std::rc::Rc::new(move |text, font| {
                    let units: Vec<u16> = text.encode_utf16().collect();
                    let font = c_str(font);
                    unsafe { measure_text(host.ctx, units.as_ptr(), units.len() as isize, font.as_ptr()) }
                });
            }
            if let Some(image_size) = host.image_size {
                p.imageSize = std::rc::Rc::new(move |src| {
                    let src = c_str(src);
                    let mut size = [0.0; 2];
                    unsafe { image_size(host.ctx, src.as_ptr(), size.as_mut_ptr()) }.then_some(size)
                });
            }
            if let Some(log_message) = host.log_message {
                p.log = std::rc::Rc::new(move |message| {
                    let message = c_str(message);
                    unsafe { log_message(host.ctx, message.as_ptr()) }
                });
            }
            if let Some(open_link) = host.open_link {
                p.openLink = std::rc::Rc::new(move |link, target| {
                    let link = c_str(link);
                    let target = c_str(target);
                    unsafe { open_link(host.ctx, link.as_ptr(), target.as_ptr()) }
                });
            }
            if let Some(schedule_timer) = host.schedule_timer {
                p.scheduleTimer = std::rc::Rc::new(move |id, delay| unsafe { schedule_timer(host.ctx, id, delay) });
            }
            if let Some(cancel_timer) = host.cancel_timer {
                p.cancelTimer = std::rc::Rc::new(move |id| unsafe { cancel_timer(host.ctx, id) });
            }
        });
    });
}

/// The `result` of a `call`
struct ResultSlot {
    owner: Owner,
    value: Value,
}

/// Calls the function `id` of the host of this thread. `undefined` without a host.
pub(crate) fn call_host(id: f64, arguments: &[Value], owner: Owner) -> Value {
    let Some((host, call)) = HOST.get().and_then(|host| Some((host, host.call?))) else { return Value::Undefined };
    let arguments = encode_arguments(arguments);
    let mut result = ResultSlot { owner, value: Value::Undefined };
    // SAFETY: the host promised the function; `result` lives across the call and only `ech_return_value` writes into it.
    unsafe { call(host.ctx, id, EchValue::of(&arguments), (&mut result as *mut ResultSlot).cast()) };
    result.value
}

/// Tells the host that the core has no use for its function `id` any more.
pub(crate) fn release_host_function(id: f64) {
    if let Some((host, release)) = HOST.get().and_then(|host| Some((host, host.release?))) {
        unsafe { release(host.ctx, id) };
    }
}

/// The host returns a value from a function, inside of the `call` that handed it the `result`.
///
/// # Safety
/// `result` is that of the current `call`; `value` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_return_value(result: *mut c_void, value: EchValue) {
    if result.is_null() {
        return;
    }
    // SAFETY: `call_host` waits for the host, and nothing else has the slot.
    let slot = unsafe { &mut *result.cast::<ResultSlot>() };
    slot.value = guarded(Value::Undefined, || unsafe { value.read(slot.owner) }.unwrap_or_default());
}

/// Calls a function of the core that was an argument of a function of the host, or a member of one. `arguments` is an
/// array. The result is valid until the next call of this interface on the thread.
///
/// It works until the call of the host into the core that led to the function of the host, like `ech_chart_set_option` or
/// `ech_chart_frame`, has returned. After that it logs a message and the result is `undefined`.
///
/// # Safety
/// `arguments` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_function_call(number: f64, arguments: EchValue) -> EchValue {
    returned(guarded(Vec::new(), || {
        let arguments = unsafe { arguments.read(0) }.unwrap_or_default();
        encode(&call_exported(number, arguments.as_array().unwrap_or_default()))
    }))
}

/// The delay of a `schedule_timer` has passed. A cancelled or unknown id does nothing.
#[no_mangle]
pub extern "C" fn ech_timer_fired(id: f64) {
    guarded((), || platform::fireTimer(id));
}

/// The size of an image that `image_size` could not give is known now: the charts that show it lay it
/// out and paint it again. Returns whether any chart of this thread was waiting for it.
///
/// # Safety
/// `src` is the NUL-terminated UTF-8 source the image was asked for.
#[no_mangle]
pub unsafe extern "C" fn ech_image_loaded(src: *const c_char) -> bool {
    if src.is_null() {
        return false;
    }
    let Ok(src) = (unsafe { CStr::from_ptr(src) }).to_str() else { return false };
    guarded(false, || zrender::graphic::helper::image::imageLoaded(src))
}
