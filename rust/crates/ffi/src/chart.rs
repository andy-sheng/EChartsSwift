//! One chart over the C border. Hand-written, not a translation.
//!
//! A chart lives on the thread that created it; every function of this file must be called on it.

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void, CStr};
use std::rc::{Rc, Weak};

use drawlist::{record_image, DrawListPainter};
use echarts::core::{init, DataURLOpts, DispatchActionOpt, EChartsInitOpts, ECharts, ResizeOpts, SetOptionOpts};
use echarts::data::helper::transform::registerExternalTransform;
use jsvalue::{obj, Str, Value};
use zrender::core::platform::{setPlatformAPI, ChartsImage, DataView, DataViewContent, Platform};
use zrender::core::HandlerId;
use zrender::{ElementEvent, ZRender};

use crate::functions::{forget_kept, host_function, Owner};
use crate::host::{AnimationLoop, Button, FrameClock, HostHandlerProxy, PointerInput, Sample, TouchPhase, TouchSample};
use crate::value::{encode, encode_data, returned, typed_array, EchValue};
use crate::{c_str, guarded};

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
    /// An event that `ech_chart_on` subscribed. A function in `params`, like `event.stop`, works until the end of this
    /// call.
    pub event: Option<unsafe extern "C" fn(ctx: *mut c_void, id: f64, name: *const c_char, params: EchValue)>,
    /// Writes into `at` where the left upper corner of the chart is in its window, in points. An image of connected charts
    /// has them at these places.
    pub place: Option<unsafe extern "C" fn(ctx: *mut c_void, at: *mut f64)>,
    /// The user wants a file from the toolbox, with a name like `echarts.png` and the type `png` or `jpeg`. The words are
    /// like those of `ech_chart_get_image`, valid during the call.
    pub save_as_image: Option<
        unsafe extern "C" fn(ctx: *mut c_void, name: *const c_char, r#type: *const c_char, words: *const u32, count: usize),
    >,
    /// Shows the data of the chart as a text over the chart, until `hide_data_view` is called with the `id`. `view` is an
    /// object with `title`, `text` or `html`, `readOnly`, `closeText`, `refreshText` and the colors. The host calls
    /// `ech_data_view_refresh` or `ech_data_view_close` for the buttons.
    pub show_data_view: Option<unsafe extern "C" fn(ctx: *mut c_void, id: f64, view: EchValue)>,
    pub hide_data_view: Option<unsafe extern "C" fn(ctx: *mut c_void, id: f64)>,
}

/// The host of a chart until the chart is destroyed. The core can still be busy then, when a callback has destroyed it.
struct HostOfChart {
    host: EchChartHost,
    is_alive: Cell<bool>,
}

impl HostOfChart {
    fn call<F>(&self, function: impl FnOnce(&EchChartHost) -> Option<F>, call: impl FnOnce(F, *mut c_void)) {
        if self.is_alive.get() {
            if let Some(function) = function(&self.host) {
                call(function, self.host.ctx);
            }
        }
    }
}

/// A data view that a host shows
struct OpenDataView {
    id: f64,
    view: Rc<DataView>,
}

thread_local! {
    /// The charts of the thread, to find the host of one that wants something
    static CHARTS: RefCell<Vec<(Weak<ZRender>, Rc<HostOfChart>)>> = RefCell::default();
    static DATA_VIEWS: RefCell<Vec<OpenDataView>> = RefCell::default();
    static LAST_DATA_VIEW: Cell<f64> = const { Cell::new(0.0) };
}

fn host_of(zr: &Rc<ZRender>) -> Option<Rc<HostOfChart>> {
    CHARTS.with_borrow(|charts| {
        let found = charts.iter().find(|(chart, _)| std::ptr::eq(chart.as_ptr(), Rc::as_ptr(zr)));
        found.map(|(_, host)| host.clone())
    })
}

/// What the toolbox needs goes to the host of its chart.
pub(crate) fn connect_toolbox(platform: &mut Platform) {
    platform.saveAsImage = Rc::new(|name, image| {
        let Some(host) = host_of(&image.zr) else { return };
        let (name, type_, words) = (c_str(name), c_str(&image.type_), record_image(image));
        host.call(
            |host| host.save_as_image,
            |save, ctx| unsafe { save(ctx, name.as_ptr(), type_.as_ptr(), words.as_ptr(), words.len()) },
        );
    });
    platform.showDataView = Rc::new(|view| {
        let Some(host) = host_of(&view.zr) else { return };
        let id = LAST_DATA_VIEW.get() + 1.0;
        LAST_DATA_VIEW.set(id);
        DATA_VIEWS.with_borrow_mut(|views| views.push(OpenDataView { id, view: view.clone() }));
        let mut about = obj! {
            title: view.title.clone(),
            readOnly: view.readOnly,
            closeText: view.closeText.clone(),
            refreshText: view.refreshText.clone(),
            backgroundColor: view.backgroundColor.clone(),
            textColor: view.textColor.clone(),
            textareaColor: view.textareaColor.clone(),
            textareaBorderColor: view.textareaBorderColor.clone(),
            buttonColor: view.buttonColor.clone(),
            buttonTextColor: view.buttonTextColor.clone()
        };
        match &view.content {
            DataViewContent::Text(text) => about.set("text", text.clone()),
            DataViewContent::Html(html) => about.set("html", html.clone()),
        };
        let about = encode_data(&about.into());
        host.call(|host| host.show_data_view, |show, ctx| unsafe { show(ctx, id, EchValue::of(&about)) });
    });
    platform.hideDataView = Rc::new(|view| {
        let hidden = DATA_VIEWS.with_borrow_mut(|views| {
            let at = views.iter().position(|open| std::ptr::eq(Rc::as_ptr(&open.view), view))?;
            Some(views.remove(at))
        });
        let Some(OpenDataView { id, view }) = hidden else { return };
        if let Some(host) = host_of(&view.zr) {
            host.call(|host| host.hide_data_view, |hide, ctx| unsafe { hide(ctx, id) });
        }
    });
}

fn open_data_view(id: f64) -> Option<Rc<DataView>> {
    DATA_VIEWS.with_borrow(|views| views.iter().find(|open| open.id == id).map(|open| open.view.clone()))
}

/// The user has pressed the refresh button of the data view `id`: the chart takes the text, or the HTML, that the view shows
/// now, and the view is hidden.
///
/// # Safety
/// `content` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_data_view_refresh(id: f64, content: *const c_char) {
    guarded((), || {
        let Some(view) = open_data_view(id).filter(|_| !content.is_null()) else { return };
        view.refresh(&unsafe { CStr::from_ptr(content) }.to_string_lossy());
    })
}

/// The user has closed the data view `id`. It is hidden without a change.
#[no_mangle]
pub extern "C" fn ech_data_view_close(id: f64) {
    guarded((), || {
        if let Some(view) = open_data_view(id) {
            view.close();
        }
    })
}

/// The clock of [`AnimationLoop`]: the host drives it by calling `ech_chart_frame` while `wants_frames`
/// is on. The tick lands in `on_frame`, which `ech_chart_frame` shares.
struct HostClock {
    host: Rc<HostOfChart>,
    on_frame: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
}

impl FrameClock for HostClock {
    fn start(&self, on_frame: Box<dyn Fn()>) {
        *self.on_frame.borrow_mut() = Some(on_frame.into());
        self.host.call(|host| host.wants_frames, |wants_frames, ctx| unsafe { wants_frames(ctx, true) });
    }

    fn stop(&self) {
        self.on_frame.borrow_mut().take();
        self.host.call(|host| host.wants_frames, |wants_frames, ctx| unsafe { wants_frames(ctx, false) });
    }
}

struct Listener {
    /// Whether it is one of the ZRender
    of_zr: bool,
    event: Str,
    /// The id of the host.
    id: f64,
    handler: HandlerId,
}

/// `ech_chart` of the header.
pub struct EchChart {
    chart: Rc<ECharts>,
    host: Rc<HostOfChart>,
    input: Rc<PointerInput>,
    animation_loop: Rc<AnimationLoop>,
    on_frame: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    listeners: RefCell<Vec<Listener>>,
    /// The host has said that nobody sees the chart.
    is_hidden: Cell<bool>,
    /// What is done as soon as the chart has a size, or None if it has one
    ///
    /// The view of an app often gets its option before its size. A layout for a chart without a size would be thrown away,
    /// and the resize would also cut off the animation of the beginning. So the option waits, like one with `lazyUpdate`,
    /// and the first size lays it out.
    waiting: RefCell<Option<Vec<AfterSize>>>,
}

type AfterSize = Box<dyn FnOnce(&Rc<EchChart>)>;

/// A list of names that are separated by commas
///
/// # Safety
/// `text` is NUL-terminated or null.
unsafe fn names_of(text: *const c_char) -> Vec<Str> {
    if text.is_null() {
        return Vec::new();
    }
    let list = (unsafe { CStr::from_ptr(text) }).to_str().unwrap_or_default();
    list.split(',').map(str::trim).filter(|name| !name.is_empty()).map(Str::new).collect()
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
    /// The chart stays as long as the result, also when a callback destroys it.
    ///
    /// # Safety
    /// `chart` came from `ech_chart_create` and `ech_chart_destroy` was not called.
    unsafe fn get(chart: *mut EchChart) -> Option<Rc<EchChart>> {
        if chart.is_null() {
            return None;
        }
        // SAFETY: `ech_chart_create` has made the pointer from an `Rc`, which lives until `ech_chart_destroy`.
        unsafe {
            Rc::increment_strong_count(chart);
            Some(Rc::from_raw(chart))
        }
    }

    /// # Safety
    /// `name` is NUL-terminated or null.
    unsafe fn off(&self, of_zr: bool, name: *const c_char, id: f64) {
        let name = match name.is_null() {
            true => None,
            false => (unsafe { CStr::from_ptr(name) }).to_str().ok(),
        };
        self.listeners.borrow_mut().retain(|listener| {
            let matches = listener.of_zr == of_zr
                && name.is_none_or(|name| *listener.event == *name)
                && (id < 0.0 || listener.id == id);
            if matches && of_zr {
                self.chart.getZr().handler.events.off(Some(&listener.event), Some(listener.handler));
            } else if matches {
                self.chart.off(Some(&listener.event), Some(listener.handler));
            }
            !matches
        });
    }

    fn has_size(&self) -> bool {
        self.waiting.borrow().is_none()
    }

    /// Calls `f` now, or after the first layout if the chart does not have a size yet.
    fn once_it_has_a_size(self: &Rc<Self>, f: impl FnOnce(&Rc<EchChart>) + 'static) {
        if let Some(waiting) = self.waiting.borrow_mut().as_mut() {
            waiting.push(Box::new(f));
            return;
        }
        f(self);
    }

    /// Who the functions in its options belong to
    fn owner(&self) -> Owner {
        self as *const EchChart as usize
    }
}

/// Creates a chart that draws `width` × `height` points at `scale` pixels per point. `theme` and
/// `locale` are a registered name, an object, or nothing.
///
/// If the size is not known yet, it is 0 × 0. The chart takes everything then, but it lays its option out only when
/// `ech_chart_resize` gives it a size, with the animation of the beginning.
///
/// # Safety
/// `host` points to an `ech_chart_host`, which is copied. The values are readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_create(
    host: *const EchChartHost, width: f64, height: f64, scale: f64, theme: EchValue, locale: EchValue,
) -> *mut EchChart {
    crate::install_panic_hook();
    guarded(std::ptr::null_mut(), || {
        if host.is_null() {
            return std::ptr::null_mut();
        }
        let host = Rc::new(HostOfChart { host: unsafe { *host }, is_alive: Cell::new(true) });
        echarts::installAll();
        setPlatformAPI(connect_toolbox);

        let of_painter = host.clone();
        let mut painter = DrawListPainter::new(width, height, scale, move |frame: &[u32]| {
            of_painter.call(
                |host| host.present,
                |present, ctx| unsafe { present(ctx, frame.as_ptr(), frame.len()) },
            );
        });
        let of_place = host.clone();
        painter.set_place(move || {
            let mut at = [0.0; 2];
            of_place.call(|host| host.place, |place, ctx| unsafe { place(ctx, at.as_mut_ptr()) });
            at
        });
        let theme = unsafe { theme.read(0) }.unwrap_or_default();
        let locale = unsafe { locale.read(0) }.unwrap_or_default();
        let chart = init(Box::new(painter), &theme, EChartsInitOpts { locale, ..Default::default() });
        let zr = chart.getZr().clone();
        CHARTS.with_borrow_mut(|charts| charts.push((Rc::downgrade(&zr), host.clone())));
        // upstream: `env.touchEventsSupported`
        if cfg!(any(target_os = "ios", target_os = "android")) {
            zr.handler.setPointerSize(44.0);
        }

        let of_cursor = host.clone();
        zr.handler.onCursor(move |cursor| {
            of_cursor.call(
                |host| host.set_cursor,
                |set_cursor, ctx| unsafe { set_cursor(ctx, c_str(cursor).as_ptr()) },
            );
        });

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
            Box::new(HostClock { host: host.clone(), on_frame: on_frame.clone() }),
            &zr.animation,
            Some(before_step),
        );
        animation_loop.start();

        let has_size = width > 0.0 && height > 0.0;
        animation_loop.set_suspended(!has_size);
        let chart = EchChart {
            chart,
            host,
            input,
            animation_loop,
            on_frame,
            listeners: RefCell::default(),
            is_hidden: Cell::new(false),
            waiting: RefCell::new(if has_size { None } else { Some(Vec::new()) }),
        };
        Rc::into_raw(Rc::new(chart)).cast_mut()
    })
}

/// How large the pointer is, in points. Where it hits nothing exactly, it takes the nearest element in a square of this
/// size, so that a finger can hit a small symbol. 0 is a point. The default is that of ECharts: 44 on iOS and Android and 0
/// elsewhere. (`useCoarsePointer` and `pointerSize` of ECharts)
///
/// # Safety
/// `chart` is alive.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_set_pointer_size(chart: *mut EchChart, size: f64) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        chart.chart.getZr().handler.setPointerSize(size.max(0.0));
    })
}

/// Destroys the chart. The pointer is gone afterwards, and the host is not called for this chart any more. A callback of the
/// chart can do this too.
///
/// # Safety
/// `chart` came from `ech_chart_create` and is destroyed once.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_destroy(chart: *mut EchChart) {
    if chart.is_null() {
        return;
    }
    guarded((), || {
        // SAFETY: promised by the host
        let chart = unsafe { Rc::from_raw(chart) };
        if chart.has_size() {
            chart.animation_loop.stop();
        }
        let zr = chart.chart.getZr().clone();
        let views = DATA_VIEWS.with_borrow(|views| {
            let of_chart = views.iter().filter(|open| Rc::ptr_eq(&open.view.zr, &zr));
            of_chart.map(|open| open.view.clone()).collect::<Vec<_>>()
        });
        views.iter().for_each(|view| view.close());
        chart.host.is_alive.set(false);
        chart.chart.dispose();
        CHARTS.with_borrow_mut(|charts| charts.retain(|(other, _)| !std::ptr::eq(other.as_ptr(), Rc::as_ptr(&zr))));
        forget_kept(chart.owner());
    });
}

pub const ECH_NOT_MERGE: u32 = 1;
pub const ECH_LAZY_UPDATE: u32 = 2;
pub const ECH_SILENT: u32 = 4;

/// Sets the option. `flags`: `ECH_NOT_MERGE` 1, `ECH_LAZY_UPDATE` 2, `ECH_SILENT` 4. `replace_merge` names main types
/// separated by commas, like `"series,xAxis"`, or is null.
///
/// # Safety
/// `chart` is a live chart of this thread; `option` is readable; `replace_merge` is NUL-terminated UTF-8 or null.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_set_option(
    chart: *mut EchChart, option: EchValue, flags: u32, replace_merge: *const c_char,
) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let Some(option) = (unsafe { option.read(chart.owner()) }) else { return };
        if flags & ECH_NOT_MERGE != 0 {
            forget_kept(chart.owner());
        }
        chart.chart.setOption(
            option,
            SetOptionOpts {
                notMerge: flags & ECH_NOT_MERGE != 0,
                lazyUpdate: flags & ECH_LAZY_UPDATE != 0 || !chart.has_size(),
                silent: flags & ECH_SILENT != 0,
                replaceMerge: unsafe { names_of(replace_merge) },
                transition: Value::Undefined,
            },
        );
    })
}

/// `appendData`: more data for a series, while the chart shows or still paints the data before. Only the new
/// data is painted, which upstream supports for the series with progressive rendering; the extents of the
/// axes stay as they are until the next update. `data` is a list of items, or an object of columns for
/// a dataset of columns.
///
/// # Safety
/// `chart` is a live chart of this thread; `data` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_append_data(chart: *mut EchChart, series_index: u32, data: EchValue) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let Some(data) = (unsafe { data.read(chart.owner()) }) else { return };
        append_data(&chart, series_index, data);
    })
}

/// `appendData` with a typed array: the values of the first item, then the ones of the second and so on, or the flat
/// coordinates of a `lines` series. The data of the series has to be a typed array as well, which can be empty, with
/// the `dimensions` of the items next to it.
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
        append_data(&chart, series_index, typed_array(numbers.to_vec()));
    })
}

fn append_data(chart: &Rc<EchChart>, series_index: u32, data: Value) {
    let params = obj! { seriesIndex: f64::from(series_index), data: data }.into();
    chart.once_it_has_a_size(move |chart| chart.chart.appendData(&params));
}

/// The present option. A function in it is the one that the host has given.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_get_option(chart: *mut EchChart) -> EchValue {
    returned(guarded(Vec::new(), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return Vec::new() };
        encode_data(&chart.chart.getOption())
    }))
}

/// The description of the chart that the component `aria` has made for accessibility, nothing without one.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_get_aria_label(chart: *mut EchChart) -> EchValue {
    returned(guarded(Vec::new(), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return Vec::new() };
        let label = chart.chart.getZr().attributes.borrow().at("aria-label").clone();
        if label.as_str().is_some() { encode_data(&label) } else { Vec::new() }
    }))
}

/// `clear()`: removes all components and series.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_clear(chart: *mut EchChart) {
    guarded((), || {
        if let Some(chart) = unsafe { EchChart::get(chart) } {
            forget_kept(chart.owner());
            chart.chart.clear();
        }
    })
}

/// The width of the chart in points
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_get_width(chart: *mut EchChart) -> f64 {
    guarded(0.0, || unsafe { EchChart::get(chart) }.map_or(0.0, |chart| chart.chart.getWidth()))
}

/// The height of the chart in points
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_get_height(chart: *mut EchChart) -> f64 {
    guarded(0.0, || unsafe { EchChart::get(chart) }.map_or(0.0, |chart| chart.chart.getHeight()))
}

/// The pixels per point
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_get_device_pixel_ratio(chart: *mut EchChart) -> f64 {
    guarded(0.0, || unsafe { EchChart::get(chart) }.map_or(0.0, |chart| chart.chart.getDevicePixelRatio()))
}

/// Resizes to `width` × `height` points at `scale` pixels per point. `opts` is nothing, or has `animation`, like
/// `{"duration": 300}` instead of none, and `silent`.
///
/// # Safety
/// `chart` is a live chart of this thread; `opts` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_resize(chart: *mut EchChart, width: f64, height: f64, scale: f64, opts: EchValue) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let opts = unsafe { opts.read(chart.owner()) }.unwrap_or_default();
        let is_first = !chart.has_size();
        if is_first && !(width > 0.0 && height > 0.0) {
            return;
        }
        // The first layout has the animation of the option instead of none.
        let animation =
            if is_first { obj! { duration: Value::Undefined }.into() } else { opts.get("animation").clone() };
        chart.chart.resize(ResizeOpts {
            width,
            height,
            devicePixelRatio: scale,
            animation,
            silent: silent_of(&opts),
        });
        let waiting = if is_first { chart.waiting.take() } else { None };
        waiting.into_iter().flatten().for_each(|f| f(&chart));
        if is_first {
            chart.animation_loop.set_suspended(chart.is_hidden.get());
        }
    })
}

/// `silent` of the options. None if it is not there: then an update that is waiting has the say.
fn silent_of(opts: &Value) -> Option<bool> {
    let silent = opts.get("silent");
    (!silent.is_nullish()).then(|| silent.truthy())
}

/// `getDataURL`, or `getConnectedDataURL` for an image of all charts of the group: what the image shows, as a frame of the
/// draw list. `opts` has `pixelRatio`, `backgroundColor`, `connectedBackgroundColor` and `excludeComponents`, or is nothing.
///
/// The frame has all its resources, so a new reader draws it. It is valid until the next call of this function on the
/// thread. Null if there is no image.
///
/// # Safety
/// `chart` is a live chart of this thread; `opts` is readable; `count` can be written.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_get_image(
    chart: *mut EchChart, opts: EchValue, connected: bool, count: *mut usize,
) -> *const u32 {
    thread_local!(static IMAGE: RefCell<Vec<u32>> = RefCell::default());
    let words = guarded(Vec::new(), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }).filter(|chart| chart.has_size()) else { return Vec::new() };
        let opts = unsafe { opts.read(0) }.unwrap_or_default();
        let excluded = opts.get("excludeComponents");
        let opts = DataURLOpts {
            type_: Str::new("png"),
            pixelRatio: opts.get("pixelRatio").as_f64().unwrap_or(0.0),
            backgroundColor: opts.get("backgroundColor").clone(),
            connectedBackgroundColor: opts.get("connectedBackgroundColor").clone(),
            excludeComponents: excluded.as_array().into_iter().flatten().map(|name| name.to_js_string().into()).collect(),
        };
        let words = RefCell::default();
        let render = |image: &ChartsImage| {
            words.replace(record_image(image));
        };
        match connected {
            true => chart.chart.getConnectedDataURL(&opts, &render),
            false => chart.chart.getDataURL(&opts, &render),
        }
        words.into_inner()
    });
    IMAGE.with_borrow_mut(|image| {
        *image = words;
        // SAFETY: promised by the host
        unsafe { *count = image.len() };
        if image.is_empty() { std::ptr::null() } else { image.as_ptr() }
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
        let Some(chart) = (unsafe { EchChart::get(chart) }).filter(|chart| chart.has_size()) else { return };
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
        chart.is_hidden.set(!visible);
        if chart.has_size() {
            chart.animation_loop.set_suspended(!visible);
        }
    })
}

/// Dispatches an action like `{"type": "highlight", "seriesIndex": 0}`.
///
/// # Safety
/// `chart` is a live chart of this thread; `payload` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_dispatch_action(chart: *mut EchChart, payload: EchValue, silent: bool, flush: bool) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let Some(payload) = (unsafe { payload.read(chart.owner()) }) else { return };
        chart.once_it_has_a_size(move |chart| chart.chart.dispatchAction(payload, DispatchActionOpt { silent, flush }));
    })
}

/// Subscribes the event `name`, such as `"click"`. `query` narrows it as upstream does — a string like
/// `"series.line"` or an object like `{"seriesIndex": 1}` — or is nothing. The host hears it
/// through `event` of `ech_chart_host`, with the `id` it chose here.
///
/// # Safety
/// `chart` is a live chart of this thread; `name` is NUL-terminated UTF-8; `query` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_on(chart: *mut EchChart, name: *const c_char, query: EchValue, id: f64) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        if name.is_null() {
            return;
        }
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return };
        let query = unsafe { query.read(chart.owner()) }.unwrap_or_default();
        let on_event = send_event(&chart, name, id);
        let handler = chart.chart.on(name, query, on_event);
        chart.listeners.borrow_mut().push(Listener { of_zr: false, event: Str::new(name), id, handler });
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
        unsafe { chart.off(false, name, id) };
    })
}

/// `getZr().on(name)`: the events of the whole canvas, also where there is no element: `"click"`, `"dblclick"`,
/// `"mousedown"`, `"mousemove"`, `"mouseup"`, `"mousewheel"`, `"globalout"`, `"contextmenu"`, `"pinch"`, `"rendered"`
/// and so on. The host hears it through `event` of `ech_chart_host`, with the `id` it chose here. The event has
/// `offsetX`, `offsetY`, `which`, `wheelDelta`, `target` and `topTarget` if there is an element at the point, and `event`
/// with `shiftKey`, `ctrlKey` and `altKey`.
///
/// # Safety
/// `chart` is a live chart of this thread; `name` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_zr_on(chart: *mut EchChart, name: *const c_char, id: f64) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        if name.is_null() {
            return;
        }
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return };
        let on_event = send_event(&chart, name, id);
        let handler = chart.chart.getZr().handler.events.on(Str::new(name), move |event: &ElementEvent| {
            on_event(&Value::Native(Rc::new(event.clone())));
        });
        chart.listeners.borrow_mut().push(Listener { of_zr: true, event: Str::new(name), id, handler });
    })
}

/// Unsubscribes from the ZRender. `name` null means every event that the host has subscribed there; `id` below zero
/// means every handler of the name.
///
/// # Safety
/// `chart` is a live chart of this thread; `name` is NUL-terminated UTF-8 or null.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_zr_off(chart: *mut EchChart, name: *const c_char, id: f64) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        unsafe { chart.off(true, name, id) };
    })
}

/// A handler that sends the params of an event to the host
fn send_event(chart: &EchChart, name: &str, id: f64) -> impl Fn(&Value) + 'static {
    let host = chart.host.clone();
    let name = c_str(name);
    move |params: &Value| {
        host.call(
            |host| host.event,
            |event, ctx| {
                let params = encode(params);
                unsafe { event(ctx, id, name.as_ptr(), EchValue::of(&params)) };
            },
        );
    }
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
/// change and is ignored. Returns whether the chart used it, like `ech_chart_touch`.
///
/// # Safety
/// `chart` is a live chart of this thread.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_pinch(chart: *mut EchChart, x: f64, y: f64, scale: f64) -> bool {
    guarded(false, || {
        unsafe { EchChart::get(chart) }.is_some_and(|chart| chart.input.pinched(sample(x, y, 0, 1), scale))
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
/// Returns whether the chart uses the gesture: it drags something, like a map, the window of a dataZoom or a brush. It
/// stays true until the last finger is up. An enclosing scroll view must leave the gesture alone then; while it is false,
/// the scroll view may take it (send 3 for the touches then). Send all touches in either case: a tooltip follows the
/// finger without using the gesture.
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

/// `convertToPixel`: from the coordinates of `finder`, like `{"seriesIndex": 0}`, to points. `opt` is nothing or
/// what the coordinate system takes, like `{"clamp": 1}` of a matrix.
///
/// # Safety
/// `chart` is a live chart of this thread; the values are readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_convert_to_pixel(
    chart: *mut EchChart, finder: EchValue, value: EchValue, opt: EchValue,
) -> EchValue {
    unsafe { convert(chart, [finder, value, opt], ECharts::convertToPixel) }
}

/// `convertToLayout`: from the coordinates of the finder to where a component or a series is laid out, like
/// `{"rect": …, "contentRect": …}` of a cell of a calendar or a matrix.
///
/// # Safety
/// `chart` is a live chart of this thread; the values are readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_convert_to_layout(
    chart: *mut EchChart, finder: EchValue, value: EchValue, opt: EchValue,
) -> EchValue {
    unsafe { convert(chart, [finder, value, opt], ECharts::convertToLayout) }
}

/// `convertFromPixel`: from points back into the coordinates of the finder.
///
/// # Safety
/// `chart` is a live chart of this thread; the values are readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_convert_from_pixel(
    chart: *mut EchChart, finder: EchValue, value: EchValue, opt: EchValue,
) -> EchValue {
    unsafe { convert(chart, [finder, value, opt], ECharts::convertFromPixel) }
}

/// # Safety
/// `chart` is a live chart of this thread; the values are readable.
unsafe fn convert(
    chart: *mut EchChart, [finder, value, opt]: [EchValue; 3],
    convert: fn(&ECharts, &Value, &Value, &Value) -> Value,
) -> EchValue {
    returned(guarded(Vec::new(), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return Vec::new() };
        let Some(finder) = (unsafe { finder.read(0) }) else { return Vec::new() };
        let value = unsafe { value.read(0) }.unwrap_or_default();
        let opt = unsafe { opt.read(0) }.unwrap_or_default();
        encode_data(&convert(&chart.chart, &finder, &value, &opt))
    }))
}

/// `getVisual`: the `"color"`, `"symbol"` or `"symbolSize"` and so on of a series, or of an item if `finder` has a
/// `dataIndex`.
///
/// # Safety
/// `chart` is a live chart of this thread; `finder` is readable; `visual_type` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_get_visual(
    chart: *mut EchChart, finder: EchValue, visual_type: *const c_char,
) -> EchValue {
    returned(guarded(Vec::new(), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return Vec::new() };
        let Some(finder) = (unsafe { finder.read(0) }) else { return Vec::new() };
        let Ok(visual_type) = (unsafe { CStr::from_ptr(visual_type) }).to_str() else { return Vec::new() };
        encode_data(&chart.chart.getVisual(&finder, visual_type))
    }))
}

/// `makeActionFromEvent`: the action that has the same effect as an event of `ech_chart_on`, for example to do it in
/// another chart.
///
/// # Safety
/// `chart` is a live chart of this thread; `event` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_make_action_from_event(chart: *mut EchChart, event: EchValue) -> EchValue {
    returned(guarded(Vec::new(), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return Vec::new() };
        let Some(event) = (unsafe { event.read(0) }) else { return Vec::new() };
        encode_data(&chart.chart.makeActionFromEvent(&event))
    }))
}

/// Whether the point lies inside what the finder names, like `{"gridIndex": 0}`.
///
/// # Safety
/// `chart` is a live chart of this thread; `finder` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_contain_pixel(chart: *mut EchChart, finder: EchValue, x: f64, y: f64) -> bool {
    guarded(false, || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return false };
        let Some(finder) = (unsafe { finder.read(0) }) else { return false };
        chart.chart.containPixel(&finder, [x, y])
    })
}

// ------------------------------------------------------------------ Loading, theme, group

/// Shows the loading effect `name`, or `"default"` if it is null. `cfg` like `{"text": "loading"}`, or nothing.
///
/// # Safety
/// `chart` is a live chart of this thread; `name` is NUL-terminated UTF-8 or null; `cfg` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_show_loading(chart: *mut EchChart, name: *const c_char, cfg: EchValue) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let name = match name.is_null() {
            true => Value::Undefined,
            false => Value::from(unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned()),
        };
        chart.chart.showLoading(&name, &unsafe { cfg.read(chart.owner()) }.unwrap_or_default());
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

/// Changes the theme: a registered name or an object. `opts` can have `silent`, or is nothing.
///
/// # Safety
/// `chart` is a live chart of this thread; `theme` and `opts` are readable.
#[no_mangle]
pub unsafe extern "C" fn ech_chart_set_theme(chart: *mut EchChart, theme: EchValue, opts: EchValue) {
    guarded((), || {
        let Some(chart) = (unsafe { EchChart::get(chart) }) else { return };
        let silent = silent_of(&unsafe { opts.read(0) }.unwrap_or_default());
        let theme = unsafe { theme.read(chart.owner()) }.unwrap_or_default();
        chart.once_it_has_a_size(move |chart| chart.chart.setTheme(&theme, silent));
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
/// `name` is NUL-terminated UTF-8; `theme` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_register_theme(name: *const c_char, theme: EchValue) {
    guarded((), || {
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return };
        let Some(theme) = (unsafe { theme.read(0) }) else { return };
        echarts::core::registerTheme(name, theme);
    })
}

/// Registers the texts of a language for this thread, to be named at `ech_chart_create`, where the name is not
/// case-sensitive. What `locale` leaves out is English. EN and ZH are always there.
///
/// # Safety
/// `name` is NUL-terminated UTF-8; `locale` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_register_locale(name: *const c_char, locale: EchValue) {
    guarded((), || {
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return };
        let Some(locale) = (unsafe { locale.read(0) }) else { return };
        echarts::core::registerLocale(name, locale);
    })
}

/// Registers a transform for the datasets of this thread, whose name has a namespace like `"ecStat:regression"`. The
/// core calls the function `id` of the host with one argument, `{"upstream": source, "upstreamList": [source, …],
/// "config": …}`, and it returns `{"data": rows, "dimensions": […]}` or a list of them. A source has `sourceFormat`,
/// `"arrayRows"` or `"objectRows"`, and the functions `cloneRawData()`, `count()`, `getRawDataItem(index)`,
/// `retrieveValue(index, dimensionIndex)`, `getDimensionInfo(dimension)`, `cloneAllDimensionInfo()` and so on.
///
/// # Safety
/// `type_` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_register_transform(type_: *const c_char, id: f64) {
    guarded((), || {
        let Ok(type_) = (unsafe { CStr::from_ptr(type_) }).to_str() else { return };
        let Value::Func(transform) = host_function(id, 0) else { return };
        registerExternalTransform(type_, move |params| Ok((transform.0)(&[params.toValue()])));
    })
}

/// Registers a map for this thread, to be named as `map` of a `geo` or of a map series. `map` is a GeoJSON,
/// `{"geoJSON": …, "specialAreas": …}`, or `{"svg": "<svg …"}` for a map whose regions are the elements of an SVG with a
/// `name`. A map with the same name is replaced for the charts that get an option after it.
///
/// # Safety
/// `name` is NUL-terminated UTF-8; `map` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_register_map(name: *const c_char, map: EchValue) {
    guarded((), || {
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return };
        let Some(map) = (unsafe { map.read(0) }) else { return };
        // (`specialAreas` can also be a member of the map.)
        echarts::core::registerMap(name, &map, &Value::Undefined);
    })
}
