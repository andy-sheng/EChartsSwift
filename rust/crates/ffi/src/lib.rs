//! The C interface of the chart core. Hand-written, not a translation.
//!
//! One chart is a `*mut Chart` that the host owns; everything on it stays on the thread that created it.

pub mod host;

use std::ffi::{c_char, CStr};

use echarts::core::{init, EChartsInitOpts, SetOptionOpts};
use jsvalue::Value;

/// A minimal entry point that keeps the whole core alive for the linker: creates a chart,
/// sets an option from JSON, and renders a frame through the draw list.
///
/// # Safety
/// `option_json` is a NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn ech_smoke(option_json: *const c_char) -> i32 {
    let Ok(json) = CStr::from_ptr(option_json).to_str() else { return -1 };
    let Ok(option) = jsvalue::parse(json) else { return -2 };
    echarts::installAll();
    let painter = drawlist::DrawListPainter::new(600.0, 400.0, 1.0, |frame| {
        std::hint::black_box(frame);
    });
    let chart = init(Box::new(painter), &Value::Null, EChartsInitOpts::default());
    chart.setOption(option, SetOptionOpts::default());
    chart.getZr().animation.update(false);
    let used = chart.getWidth() as i32;
    chart.dispose();
    used
}
