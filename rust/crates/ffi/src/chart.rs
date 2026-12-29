//! One chart over the C border. Hand-written, not a translation.
//!
//! A chart lives on the thread that created it; every function of this file must be called on it.

use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr};
use std::rc::Rc;

use echarts::core::{init, DispatchActionOpt, EChartsInitOpts, ECharts, ResizeOpts, SetOptionOpts};
use echarts::data::helper::transform::registerExternalTransform;
use jsvalue::{obj, Str, Value};
use zrender::core::{platform, HandlerId};

use crate::host::{AnimationLoop, Button, FrameClock, HostHandlerProxy, PointerInput, Sample, TouchPhase, TouchSample};
use crate::json::{presentable, revive, to_host_json, typed_array};
use crate::platform::call_host;
use crate::{c_str, guarded, to_c_string};

/// `ech_chart_host` of the header: how one chart reaches its view. Every function gets the `ctx` back
/// as its first argument and is called on the thread of the chart.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EchChartHost {
    pub ctx: *mut c_void,
    /// A finished frame of the draw list. The words are valid only during the call; the host hands them
    /// to its reader or copies them, without another copy in between.
    pub present: Option<unsafe extern "C" fn(ctx: *mut c_void, words: *const u32, count: usize)>,
    /// The chart starts (`true`) or stops (`false`) animating. While it is on, the host calls
    /// `ech_chart_frame` once per display frame: `CADisplayLink`, `Choreographer`.
    pub wants_frames: Option<unsafe extern "C" fn(ctx: *mut c_void, wanted: bool)>,
    /// Shows a CSS cursor name like `"pointer"` or `"default"`. Only mouse platforms need it.
    pub set_cursor: Option<unsafe extern "C" fn(ctx: *mut c_void, cursor: *const c_char)>,
    /// An event that `ech_chart_on` subscribed. `params` is JSON.
    pub event:
        Option<unsafe extern "C" fn(ctx: *mut c_void, id: f64, name: *const c_char, params_json: *const c_char)>,
}

/// The clock of [`AnimationLoop`]: the host drives it by calling `ech_chart_frame` while `wants_frames`
/// is on. The tick lands in `on_frame`, which `ech_chart_frame` shares.
struct HostClock {
    host: EchChartHost,
    on_frame: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
}

impl FrameClock for HostClock {
    fn start(&self, on_frame: Box<dyn Fn()>) {
        *self.on_frame.borrow_mut() = Some(on_frame.into());
        if let Some(wants_frames) = self.host.wants_frames {
            unsafe { wants_frames(self.host.ctx, true) };
        }
    }

    fn stop(&self) {
        self.on_frame.borrow_mut().take();
        if let Some(wants_frames) = self.host.wants_frames {
            unsafe { wants_frames(self.host.ctx, false) };
        }
    }
}

struct Listener {
    event: Str,
    /// The id of the host.
    id: f64,
    handler: HandlerId,
}

/// `ech_chart` of the header.
pub struct EchChart {
    chart: Rc<ECharts>,
    host: EchChartHost,
    input: Rc<PointerInput>,
    animation_loop: Rc<AnimationLoop>,
    on_frame: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    listeners: RefCell<Vec<Listener>>,
}

/// A name, or JSON when it starts like JSON, or undefined when null.
unsafe fn name_or_json(text: *const c_char) -> Value {
    if text.is_null() {
        return Value::Undefined;
    }
    let Ok(text) = (unsafe { CStr::from_ptr(text) }).to_str() else { return Value::Undefined };
    match text.trim_start().starts_with(['{', '[']) {
        true => parse_logged(text).unwrap_or(Value::Undefined),
        false => Value::str(text),
    }
}

fn parse_logged(json: &str) -> Option<Value> {
    match jsvalue::parse(json) {
        Ok(value) => Some(value),
        Err(error) => {
            platform::log(&format!("Not JSON: {error:?}"));
            None
        }
    }
}

unsafe fn parse_arg(json: *const c_char) -> Option<Value> {
    if json.is_null() {
        return None;
    }
    parse_logged((unsafe { CStr::from_ptr(json) }).to_str().ok()?)
}

/// `modifiers`: 1 shift, 2 ctrl, 4 alt.
fn sample(x: f64, y: f64, modifiers: u32, click_count: u32) -> Sample {
    Sample {
        x,
        y,
        shift: modifiers & 1 != 0,
        ctrl: modifiers & 2 != 0,
        alt: modifiers & 4 != 0,
        click_count,
    }
}

impl EchChart {
    /// # Safety
    /// `chart` came from `ech_chart_create` and `ech_chart_destroy` was not called.
    unsafe fn get<'a>(chart: *mut EchChart) -> Option<&'a EchChart> {
        unsafe { chart.as_ref() }
    }
}

/// Creates a chart that draws `width` × `height` points at `scale` pixels per point. `theme` and
/// `locale` are a registered name, a JSON object, or null.
///
/// # Safety
/// `host` points to an `ech_chart_host`, which is copied. The strings are NUL-terminated UTF-8 or null.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_create(
    host: *const EchChartHost, width: f64, height: f64, scale: f64, theme: *const c_char, locale: *const c_char,
) -> *mut EchChart {
    crate::install_panic_hook();
    guarded(std::ptr::null_mut(), || {
        if host.is_null() {
            return std::ptr::null_mut();
        }
        let host = unsafe { *host };
        echarts::installAll();

        let painter = drawlist::DrawListPainter::new(width, height, scale, move |frame: &[u32]| {
            if let Some(present) = host.present {
                unsafe { present(host.ctx, frame.as_ptr(), frame.len()) };
            }
        });
        let theme = unsafe { name_or_json(theme) };
        let locale = unsafe { name_or_json(locale) };
        let chart = init(Box::new(painter), &theme, EChartsInitOpts { locale, ..Default::default() });
        let zr = chart.getZr().clone();

        if let Some(set_cursor) = host.set_cursor {
            zr.handler.onCursor(move |cursor| {
                let cursor = c_str(cursor);
                unsafe { set_cursor(host.ctx, cursor.as_ptr()) };
            });
        }

        let weak = Rc::downgrade(&zr);
        let input = Rc::new(PointerInput::new(HostHandlerProxy::new(&zr), move || {
            weak.upgrade().map(|zr| [zr.getWidth(), zr.getHeight()])
        }));
        // The host drives frames through `ech_chart_frame`; a move between two frames waits for the next.
        input.coalesces_moves.set(true);
        let weak = Rc::downgrade(&zr);
        input.set_on_input(move || {
            if let Some(zr) = weak.upgrade() {
                zr.wakeUp();
            }
        });

        let on_frame: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::default();
        let before_step = {
            let input = input.clone();
            Box::new(move || input.flush_pending_move())
        };
        let animation_loop = AnimationLoop::new(
            Box::new(HostClock { host, on_frame: on_frame.clone() }),
            &zr.animation,
            Some(before_step),
        );
        animation_loop.start();

        Box::into_raw(Box::new(EchChart {
            chart,
            host,
            input,
            animation_loop,
            on_frame,
            listeners: RefCell::default(),
        }))
    })
}

/// Destroys the chart. The pointer is gone afterwards.
///
/// # Safety
/// `chart` came from `ech_chart_create` and is destroyed once.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_destroy(chart: *mut EchChart) {
    if chart.is_null() {
        return;
    }
    let chart = unsafe { Box::from_raw(chart) };
    guarded((), || {
        chart.animation_loop.stop();
        chart.chart.dispose();
    });
}

pub const ECH_NOT_MERGE: u32 = 1;
pub const ECH_LAZY_UPDATE: u32 = 2;
pub const ECH_SILENT: u32 = 4;

/// Sets the option from JSON. `flags`: `ECH_NOT_MERGE` 1, `ECH_LAZY_UPDATE` 2, `ECH_SILENT` 4.
/// `replace_merge` names main types separated by commas, like `"series,xAxis"`, or is null.
/// A function inside the option is sent as `{"$callback": id}`; the core calls it back through
/// `call` of the platform. A typed array is sent as `{"$typed": [1, 2, …]}`, where `null` is `NaN`.
///
/// # Safety
/// `chart` is a live chart of this thread; the strings are NUL-terminated UTF-8 or null.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_set_option(
    chart: *mut EchChart, option_json: *const c_char, flags: u32, replace_merge: *const c_char,
) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let Some(option) = (unsafe { parse_arg(option_json) }) else { return };
        let option = revive(&option);
        let replace_merge = match replace_merge.is_null() {
            true => Vec::new(),
            false => (unsafe { CStr::from_ptr(replace_merge) })
                .to_str()
                .map(|list| list.split(',').map(str::trim).filter(|s| !s.is_empty()).map(Str::new).collect())
                .unwrap_or_default(),
        };
        chart.chart.setOption(
            option,
            SetOptionOpts {
                notMerge: flags & ECH_NOT_MERGE != 0,
                lazyUpdate: flags & ECH_LAZY_UPDATE != 0,
                silent: flags & ECH_SILENT != 0,
                replaceMerge: replace_merge,
                transition: Value::Undefined,
            },
        );
    })
}

/// `appendData`: more data for a series, while the chart shows or still paints the data before. Only the new
/// data is painted, which upstream supports for the series with progressive rendering; the extents of the
/// axes stay as they are until the next update. `data_json` is a list of items, or an object of columns for
/// a dataset of columns.
///
/// # Safety
/// `chart` is a live chart of this thread; `data_json` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_append_data(chart: *mut EchChart, series_index: u32, data_json: *const c_char) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let Some(data) = (unsafe { parse_arg(data_json) }) else { return };
        append_data(chart, series_index, revive(&data));
    })
}

/// `appendData` with a typed array, without JSON: the values of the first item, then the ones of the second and
/// so on, or the flat coordinates of a `lines` series. The data of the series has to be a typed array as well,
/// `{"$typed": []}` in the option for an empty one, with the `dimensions` of the items next to it.
///
/// # Safety
/// `chart` is a live chart of this thread; `numbers` points to `count` doubles, which are copied.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_append_numbers(
    chart: *mut EchChart, series_index: u32, numbers: *const f64, count: usize,
) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        if numbers.is_null() {
            return;
        }
        let numbers = unsafe { std::slice::from_raw_parts(numbers, count) };
        append_data(chart, series_index, typed_array(numbers.to_vec()));
    })
}

fn append_data(chart: &EchChart, series_index: u32, data: Value) {
    chart.chart.appendData(&obj! { seriesIndex: f64::from(series_index), data: data }.into());
}

/// The present option as JSON. Free it with `ech_string_free`. A function inside the option, such as a
/// revived `$callback`, is written as `null`.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_get_option(chart: *mut EchChart) -> *mut c_char {
    guarded(std::ptr::null_mut(), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return std::ptr::null_mut() };
        to_c_string(to_host_json(&chart.chart.getOption()))
    })
}

/// The description of the chart that the component `aria` has made for accessibility, null without one.
/// Free it with `ech_string_free`.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_get_aria_label(chart: *mut EchChart) -> *mut c_char {
    guarded(std::ptr::null_mut(), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return std::ptr::null_mut() };
        let label = chart.chart.getZr().attributes.borrow().at("aria-label").clone();
        label.as_str().map_or(std::ptr::null_mut(), |label| to_c_string(label.to_string()))
    })
}

/// Resizes to `width` × `height` points at `scale` pixels per point.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_resize(chart: *mut EchChart, width: f64, height: f64, scale: f64) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        chart.chart.resize(ResizeOpts { width, height, devicePixelRatio: scale, ..Default::default() });
    })
}

/// One frame of the display: advances the animations and paints what changed. The host calls it while
/// `wants_frames` is on, and may call it any time to paint pending changes, such as before a snapshot.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_frame(chart: *mut EchChart) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let on_frame = chart.on_frame.borrow().clone();
        match on_frame {
            Some(tick) => tick(),
            None => {
                chart.input.flush_pending_move();
                chart.chart.getZr().flush();
            }
        }
    })
}

/// While hidden, the clock of the host rests and animations run out invisibly, like in a background
/// browser tab. The last state is painted when the chart becomes visible again.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_set_visible(chart: *mut EchChart, visible: bool) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        chart.animation_loop.set_suspended(!visible);
    })
}

/// Dispatches an action like `{"type": "highlight", "seriesIndex": 0}`.
///
/// # Safety
/// `chart` is a live chart of this thread; `payload_json` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_dispatch_action(
    chart: *mut EchChart, payload_json: *const c_char, silent: bool, flush: bool,
) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let Some(payload) = (unsafe { parse_arg(payload_json) }) else { return };
        chart.chart.dispatchAction(payload, DispatchActionOpt { silent, flush });
    })
}

/// Subscribes the event `name`, such as `"click"`. `query_json` narrows it as upstream does — a string
/// like `"\"series.line\""` or an object like `{"seriesIndex": 1}` — or is null. The host hears it
/// through `event` of `ech_chart_host`, with the `id` it chose here.
///
/// # Safety
/// `chart` is a live chart of this thread; the strings are NUL-terminated UTF-8 or null.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_on(chart: *mut EchChart, name: *const c_char, query_json: *const c_char, id: f64) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        if name.is_null() {
            return;
        }
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return };
        let query = unsafe { parse_arg(query_json) }.unwrap_or_default();
        let host = chart.host;
        let event_name = c_str(name);
        let handler = chart.chart.on(name, query, move |params| {
            if let Some(event) = host.event {
                let params = c_str(&to_host_json(params));
                unsafe { event(host.ctx, id, event_name.as_ptr(), params.as_ptr()) };
            }
        });
        chart.listeners.borrow_mut().push(Listener { event: Str::new(name), id, handler });
    })
}

/// Unsubscribes. `name` null means every event; `id` below zero means every handler of the name.
///
/// # Safety
/// `chart` is a live chart of this thread; `name` is NUL-terminated UTF-8 or null.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_off(chart: *mut EchChart, name: *const c_char, id: f64) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let name = match name.is_null() {
            true => None,
            false => (unsafe { CStr::from_ptr(name) }).to_str().ok(),
        };
        chart.listeners.borrow_mut().retain(|listener| {
            let matches = name.is_none_or(|name| *listener.event == *name) && (id < 0.0 || listener.id == id);
            if matches {
                chart.chart.off(Some(&listener.event), Some(listener.handler));
            }
            !matches
        });
    })
}

// ------------------------------------------------------------------ Input
// All coordinates are in the points of the chart, y down. `which`: 0 none, 1 left, 2 middle, 3 right.
// `modifiers`: 1 shift, 2 ctrl, 4 alt.

/// The pointer moved, with `which` held (0 for none).
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_mouse_move(chart: *mut EchChart, x: f64, y: f64, which: u32, modifiers: u32) {
    guarded((), || {
        if let Some(chart) = unsafe { EchChart::get(chart) } {
            chart.input.moved(sample(x, y, modifiers, 1), which);
        }
    })
}

/// A button went down. Returns whether a listener prevented the default action of the context menu, so
/// the host does not open its own.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_mouse_down(chart: *mut EchChart, x: f64, y: f64, which: u32, modifiers: u32) -> bool {
    guarded(false, || match unsafe { EchChart::get(chart) } {
        Some(chart) => chart.input.pressed(sample(x, y, modifiers, 1), which),
        None => false,
    })
}

/// A button came up. `click_count` 2 makes the release a double click.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_mouse_up(
    chart: *mut EchChart, x: f64, y: f64, which: u32, modifiers: u32, click_count: u32,
) {
    guarded((), || {
        if let Some(chart) = unsafe { EchChart::get(chart) } {
            chart.input.released(sample(x, y, modifiers, click_count), which);
        }
    })
}

/// The pointer left the view. `button_held`: a mouse button is physically down, so the leave waits.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_mouse_exit(chart: *mut EchChart, x: f64, y: f64, button_held: bool) {
    guarded((), || {
        if let Some(chart) = unsafe { EchChart::get(chart) } {
            chart.input.exited(sample(x, y, 0, 1), button_held);
        }
    })
}

/// A scroll. `dx` / `dy`: the distance the content moves right / down, in points when `precise`
/// (trackpad), else in lines (mouse wheel). Returns whether the chart used the scroll; when it did not,
/// the host lets the enclosing view scroll.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_wheel(
    chart: *mut EchChart, x: f64, y: f64, dx: f64, dy: f64, precise: bool, modifiers: u32,
) -> bool {
    guarded(false, || match unsafe { EchChart::get(chart) } {
        Some(chart) => chart.input.wheel(sample(x, y, modifiers, 1), dx, dy, precise),
        None => false,
    })
}

/// A pinch step that the platform recognized. `scale` is the change since the previous call; 1 is no
/// change and is ignored.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_pinch(chart: *mut EchChart, x: f64, y: f64, scale: f64) {
    guarded((), || {
        if let Some(chart) = unsafe { EchChart::get(chart) } {
            chart.input.pinched(sample(x, y, 0, 1), scale);
        }
    })
}

/// Whether the host recognizes pinches itself and calls `ech_chart_pinch` (the default). Turn it off to
/// let the core recognize pinches from the touches instead.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_set_host_recognizes_pinches(chart: *mut EchChart, host_does: bool) {
    guarded((), || {
        if let Some(chart) = unsafe { EchChart::get(chart) } {
            chart.input.host_recognizes_pinches.set(host_does);
        }
    })
}

/// Touches changed. `phase`: 0 began, 1 moved, 2 ended, 3 cancelled. `touches` holds the changed
/// touches as `id, x, y` triples; the id of a finger stays the same from began to ended. `click_count`
/// 2 makes a quick tap a double click. `which` is the button of an indirect pointer, else 1.
///
/// Returns whether the chart used the touch — it began on an element or a listener prevented the
/// default — so an enclosing scroll view can take the rest.
///
/// # Safety
/// `chart` is a live chart of this thread; `touches` points to `count * 3` doubles.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_touch(
    chart: *mut EchChart, phase: u32, touches: *const f64, count: usize, click_count: u32, which: u32, modifiers: u32,
) -> bool {
    guarded(false, || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return false };
        if touches.is_null() {
            return false;
        }
        let phase = match phase {
            0 => TouchPhase::Began,
            1 => TouchPhase::Moved,
            2 => TouchPhase::Ended,
            _ => TouchPhase::Cancelled,
        };
        let values = unsafe { std::slice::from_raw_parts(touches, count * 3) };
        let changed: Vec<TouchSample> = values
            .chunks_exact(3)
            .map(|triple| TouchSample { id: triple[0] as i64, x: triple[1], y: triple[2] })
            .collect();
        let which = if which == Button::NONE { Button::LEFT } else { which };
        chart.input.touches(phase, &changed, sample(0.0, 0.0, modifiers, click_count), which)
    })
}

// ------------------------------------------------------------------ Coordinates

/// `convertToPixel`: from the coordinates of `finder_json`, like `{"seriesIndex": 0}`, to points.
/// `value_json` is the value as JSON; the result is JSON. Free it with `ech_string_free`.
///
/// # Safety
/// `chart` is a live chart of this thread; the strings are NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_convert_to_pixel(
    chart: *mut EchChart, finder_json: *const c_char, value_json: *const c_char,
) -> *mut c_char {
    guarded(std::ptr::null_mut(), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return std::ptr::null_mut() };
        let (Some(finder), Some(value)) = (unsafe { parse_arg(finder_json) }, unsafe { parse_arg(value_json) })
        else {
            return std::ptr::null_mut();
        };
        to_c_string(to_host_json(&chart.chart.convertToPixel(&finder, &value, &Value::Undefined)))
    })
}

/// `convertFromPixel`: from points back into the coordinates of the finder. The result is JSON; free it
/// with `ech_string_free`.
///
/// # Safety
/// `chart` is a live chart of this thread; the strings are NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_convert_from_pixel(
    chart: *mut EchChart, finder_json: *const c_char, value_json: *const c_char,
) -> *mut c_char {
    guarded(std::ptr::null_mut(), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return std::ptr::null_mut() };
        let (Some(finder), Some(value)) = (unsafe { parse_arg(finder_json) }, unsafe { parse_arg(value_json) })
        else {
            return std::ptr::null_mut();
        };
        to_c_string(to_host_json(&chart.chart.convertFromPixel(&finder, &value, &Value::Undefined)))
    })
}

/// Whether the point lies inside what the finder names, like `{"gridIndex": 0}`.
///
/// # Safety
/// `chart` is a live chart of this thread; `finder_json` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_contain_pixel(
    chart: *mut EchChart, finder_json: *const c_char, x: f64, y: f64,
) -> bool {
    guarded(false, || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return false };
        let Some(finder) = (unsafe { parse_arg(finder_json) }) else { return false };
        chart.chart.containPixel(&finder, [x, y])
    })
}

// ------------------------------------------------------------------ Loading, theme, group

/// Shows the loading animation. `cfg_json` like `{"text": "loading"}`, or null for the default.
///
/// # Safety
/// `chart` is a live chart of this thread; `cfg_json` is NUL-terminated UTF-8 or null.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_show_loading(chart: *mut EchChart, cfg_json: *const c_char) {
    guarded((), || {
        if let Some(chart) = unsafe { EchChart::get(chart) } {
            chart.chart.showLoading(&unsafe { parse_arg(cfg_json) }.unwrap_or_default());
        }
    })
}

/// Hides the loading animation.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_hide_loading(chart: *mut EchChart) {
    guarded((), || {
        if let Some(chart) = unsafe { EchChart::get(chart) } {
            chart.chart.hideLoading();
        }
    })
}

/// Changes the theme: a registered name or a JSON object.
///
/// # Safety
/// `chart` is a live chart of this thread; `theme` is NUL-terminated UTF-8 or null.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_set_theme(chart: *mut EchChart, theme: *const c_char) {
    guarded((), || {
        if let Some(chart) = unsafe { EchChart::get(chart) } {
            chart.chart.setTheme(&unsafe { name_or_json(theme) }, None);
        }
    })
}

/// Puts the chart into a group for `ech_connect`. Null leaves the group.
///
/// # Safety
/// `chart` is a live chart of this thread; `group` is NUL-terminated UTF-8 or null.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_set_group(chart: *mut EchChart, group: *const c_char) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let group = match group.is_null() {
            true => None,
            false => (unsafe { CStr::from_ptr(group) }).to_str().ok().map(Str::new),
        };
        *chart.chart.group.borrow_mut() = group;
    })
}

// ------------------------------------------------------------------ The namespace `echarts`

/// The charts whose group is `group` follow the actions of each other, on this thread.
///
/// # Safety
/// `group` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_connect(group: *const c_char) {
    guarded((), || {
        if let Ok(group) = unsafe { CStr::from_ptr(group) }.to_str() {
            echarts::core::connect(group);
        }
    })
}

/// Ends `ech_connect` for the group.
///
/// # Safety
/// `group` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_disconnect(group: *const c_char) {
    guarded((), || {
        if let Ok(group) = unsafe { CStr::from_ptr(group) }.to_str() {
            echarts::core::disconnect(group);
        }
    })
}

/// Registers a theme for this thread, to be named at `ech_chart_create` or `ech_chart_set_theme`.
///
/// # Safety
/// The strings are NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_register_theme(name: *const c_char, theme_json: *const c_char) {
    guarded((), || {
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return };
        let Some(theme) = (unsafe { parse_arg(theme_json) }) else { return };
        echarts::core::registerTheme(name, theme);
    })
}

/// Registers the texts of a language for this thread, to be named at `ech_chart_create`, where the name is not
/// case-sensitive. What `locale_json` leaves out is English. EN and ZH are always there.
///
/// # Safety
/// The strings are NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_register_locale(name: *const c_char, locale_json: *const c_char) {
    guarded((), || {
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return };
        let Some(locale) = (unsafe { parse_arg(locale_json) }) else { return };
        echarts::core::registerLocale(name, locale);
    })
}

/// Registers a transform for the datasets of this thread, whose name has a namespace like `"ecStat:regression"`. The
/// core calls it through `call` of the platform with `[{"upstreamList": [source, …], "config": …}]`, and it returns
/// `{"data": rows, "dimensions": […]}` or a list of them. A source is `{"sourceFormat": "arrayRows" | "objectRows" | …,
/// "startIndex": n, "data": rows, "dimensions": [{"index", "name", "displayName"}]}`; its first `startIndex` rows are the
/// header.
///
/// # Safety
/// `type_` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_register_transform(type_: *const c_char, id: f64) {
    guarded((), || {
        let Ok(type_) = (unsafe { CStr::from_ptr(type_) }).to_str() else { return };
        registerExternalTransform(type_, move |params| {
            let arguments = Value::from(vec![presentable(&params.toValue())]);
            Ok(call_host(id, &arguments.to_json()))
        });
    })
}

/// Registers a map for this thread, to be named as `map` of a `geo` or of a map series. `map_json` is a GeoJSON,
/// `{"geoJSON": …, "specialAreas": …}`, or `{"svg": "<svg …"}` for a map whose regions are the elements of an SVG with a
/// `name`. A map with the same name is replaced for the charts that get an option after it.
///
/// # Safety
/// The strings are NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_register_map(name: *const c_char, map_json: *const c_char) {
    guarded((), || {
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return };
        let Some(map) = (unsafe { parse_arg(map_json) }) else { return };
        // (`specialAreas` can also be a member of the map.)
        echarts::core::registerMap(name, &map, &Value::Undefined);
    })
}
