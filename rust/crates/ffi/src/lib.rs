//! The C interface of the chart core. Hand-written, not a translation.
//!
//! The header `include/echarts.h` mirrors this file and `platform.rs` / `chart.rs`. Everything is
//! per thread: the host installs its platform with `ech_set_platform`, then creates charts; a chart and
//! all calls on it stay on the thread that created it.
//!
//! A panic of the core must not cross the border and kill the app: every entry point catches it, logs
//! it through the platform, and returns a default. The chart that panicked may be broken; the host
//! should destroy it.

pub mod host;

mod api;
mod chart;
mod functions;
mod platform;
mod value;

#[cfg(target_os = "android")]
mod jni;

pub use api::*;
pub use chart::*;
pub use platform::*;
pub use value::EchValue;

use std::ffi::CString;

/// Runs `f` for a call of the host, catching a panic: the panic hook has logged it, the caller gets `default`.
pub(crate) fn guarded<T>(default: T, f: impl FnOnce() -> T) -> T {
    functions::enter();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(default);
    let _ = std::panic::catch_unwind(functions::leave);
    result
}

/// Routes panics into `log` of the platform instead of stderr, which nobody sees on a phone.
pub(crate) fn install_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            zrender::core::platform::log(&format!("The chart core panicked. {info}"));
        }));
    });
}

/// A `CString` for the border. An interior NUL, which JSON escapes and a name never has, ends the string.
pub(crate) fn c_str(text: &str) -> CString {
    CString::new(text).unwrap_or_else(|error| {
        let end = error.nul_position();
        CString::new(&error.into_vec()[..end]).unwrap_or_default()
    })
}
