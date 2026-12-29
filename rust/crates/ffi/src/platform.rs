//! The platform functions of the host, per thread. Hand-written, not a translation.
//!
//! The host fills an [`EchPlatform`] with C function pointers and installs it with `ech_set_platform`
//! before it creates charts on the thread. A `NULL` function keeps the built-in default of the core.

use std::cell::Cell;
use std::ffi::{c_char, c_void, CStr, CString};

use jsvalue::Value;
use zrender::core::platform::{self, setPlatformAPI, Platform};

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
    // TODO: `saveAsImage`, `showDataView` and `hideDataView` of the core, for the toolbox. Without them its icons for
    // them do nothing.
    /// Calls `ech_timer_fired(id)` once, after the delay in milliseconds, on this thread.
    pub schedule_timer: Option<unsafe extern "C" fn(ctx: *mut c_void, id: f64, delay: f64)>,
    /// Takes back a `schedule_timer` that has not fired.
    pub cancel_timer: Option<unsafe extern "C" fn(ctx: *mut c_void, id: f64)>,
    /// Calls the option callback the host keeps under `id`, with the arguments as a JSON array. The host
    /// puts the result into `result` with `ech_return_string`, or leaves it alone for `undefined`.
    pub call: Option<
        unsafe extern "C" fn(ctx: *mut c_void, id: f64, arguments_json: *const c_char, result: *mut c_void),
    >,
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
        if host.is_null() {
            HOST.set(None);
            setPlatformAPI(|p| *p = Platform::default());
            return;
        }
        let host = unsafe { *host };
        HOST.set(Some(host));
        setPlatformAPI(|p| {
            *p = Platform::default();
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

/// Calls the option callback `id` of the host of this thread. `undefined` without a host.
pub(crate) fn call_host(id: f64, arguments_json: &str) -> Value {
    let Some(call) = HOST.get().and_then(|host| host.call) else { return Value::Undefined };
    let ctx = HOST.get().map_or(std::ptr::null_mut(), |host| host.ctx);
    let arguments = c_str(arguments_json);
    let mut result: Option<String> = None;
    // SAFETY: the host promised the function; `result` lives across the call and only
    // `ech_return_string` writes into it.
    unsafe { call(ctx, id, arguments.as_ptr(), (&mut result as *mut Option<String>).cast()) };
    match result {
        Some(json) => jsvalue::parse(&json).unwrap_or_else(|error| {
            platform::log(&format!("The result of callback {id} is not JSON: {error:?}"));
            Value::Undefined
        }),
        None => Value::Undefined,
    }
}

/// The host returns a UTF-8 string from a callback, inside the call that handed it the `result` slot.
///
/// # Safety
/// `result` is the untouched slot of the current `call`; `utf8` is a NUL-terminated UTF-8 string or null.
#[no_mangle]
pub unsafe extern "C" fn ech_return_string(result: *mut c_void, utf8: *const c_char) {
    if result.is_null() || utf8.is_null() {
        return;
    }
    let slot = unsafe { &mut *result.cast::<Option<String>>() };
    *slot = unsafe { CStr::from_ptr(utf8) }.to_str().ok().map(String::from);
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

/// Frees a string returned by this interface, such as by `ech_chart_get_option`.
///
/// # Safety
/// `string` came from this interface and is freed once.
#[no_mangle]
pub unsafe extern "C" fn ech_string_free(string: *mut c_char) {
    if !string.is_null() {
        drop(unsafe { CString::from_raw(string) });
    }
}
