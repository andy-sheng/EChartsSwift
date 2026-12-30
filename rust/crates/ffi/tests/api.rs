//! The C interface, exercised through the C ABI: a test host made of extern "C" functions.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::AssertUnwindSafe;
use std::rc::Rc;

use echarts_ffi::{
    EchChart, EchChartHost, EchPlatform, EchValue, ech_call, ech_chart_append_data, ech_chart_append_numbers,
    ech_chart_clear, ech_chart_contain_pixel, ech_chart_convert_to_pixel, ech_chart_create, ech_chart_destroy,
    ech_chart_dispatch_action, ech_chart_frame, ech_chart_get_aria_label, ech_chart_get_device_pixel_ratio,
    ech_chart_get_height, ech_chart_get_image, ech_chart_get_option, ech_chart_get_visual, ech_chart_get_width,
    ech_chart_make_action_from_event, ech_chart_mouse_down, ech_chart_mouse_exit, ech_chart_mouse_move, ech_chart_mouse_up,
    ech_chart_off, ech_chart_on, ech_chart_pinch, ech_chart_resize, ech_chart_set_group, ech_chart_set_option,
    ech_chart_set_pointer_size, ech_chart_set_theme, ech_chart_set_visible, ech_chart_show_loading, ech_chart_touch,
    ech_chart_wheel, ech_chart_zr_off, ech_chart_zr_on, ech_connect, ech_data_view_close, ech_data_view_refresh,
    ech_disconnect, ech_function_call, ech_image_loaded, ech_register_custom_series, ech_register_locale, ech_register_map,
    ech_register_shape, ech_register_theme, ech_register_transform, ech_return_value, ech_set_platform, ech_timer_fired,
};
use jsvalue::{obj, Value};

#[derive(Default)]
struct Host {
    time: Cell<f64>,
    frames: RefCell<Vec<Vec<u32>>>,
    wants_frames: Cell<bool>,
    cursors: RefCell<Vec<String>>,
    events: RefCell<Vec<(f64, String, Value)>>,
    on_event: RefCell<Option<Rc<dyn Fn(&Value)>>>,
    logs: RefCell<Vec<String>>,
    calls: RefCell<Vec<(f64, Value)>>,
    /// The result of a call from its id and its arguments
    answer: RefCell<Option<Rc<dyn Fn(f64, &Value) -> Value>>>,
    released: RefCell<Vec<f64>>,
    timers: RefCell<Vec<(f64, f64)>>,
    /// The size of the images that are there, and how often each image was asked for
    images: RefCell<HashMap<String, [f64; 2]>>,
    asked: RefCell<HashMap<String, usize>>,
    /// Where the chart is in its window
    place: Cell<[f64; 2]>,
    /// The name, the type and the words of each image that the user wanted
    saved: RefCell<Vec<(String, String, Vec<u32>)>>,
    /// The id and the content of the data view that is shown
    data_view: RefCell<Option<(f64, Value)>>,
    cancelled: RefCell<Vec<f64>>,
    reader: Rc<Reader>,
}

fn host_of<'a>(ctx: *mut c_void) -> &'a Host {
    unsafe { &*ctx.cast::<Host>() }
}

fn string_of(text: *const c_char) -> String {
    match text.is_null() {
        true => String::new(),
        false => unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned(),
    }
}

unsafe extern "C" fn get_time(ctx: *mut c_void) -> f64 {
    let host = host_of(ctx);
    host.time.set(host.time.get() + 16.0);
    host.time.get()
}

unsafe extern "C" fn measure_text(_ctx: *mut c_void, _text: *const u16, length: isize, _font: *const c_char) -> f64 {
    length as f64 * 7.0
}

unsafe extern "C" fn image_size(ctx: *mut c_void, src: *const c_char, size: *mut f64) -> bool {
    let (host, src) = (host_of(ctx), string_of(src));
    let known = host.images.borrow().get(&src).copied();
    *host.asked.borrow_mut().entry(src).or_default() += 1;
    if let Some(known) = known {
        unsafe { size.cast::<[f64; 2]>().write(known) };
    }
    known.is_some()
}

unsafe extern "C" fn log_message(ctx: *mut c_void, message: *const c_char) {
    let message = string_of(message);
    // The panic hook logs through the platform, so show what would otherwise be invisible in a failure.
    eprintln!("[log] {message}");
    host_of(ctx).logs.borrow_mut().push(message);
}

unsafe extern "C" fn schedule_timer(ctx: *mut c_void, id: f64, delay: f64) {
    host_of(ctx).timers.borrow_mut().push((id, delay));
}

unsafe extern "C" fn cancel_timer(ctx: *mut c_void, id: f64) {
    host_of(ctx).cancelled.borrow_mut().push(id);
}

/// Reads the binary form as the header describes it. A function of the core is `{"$function": number}` here, and one of
/// the host `{"$callback": id}`, so that a test can send it back as JSON text.
#[derive(Default)]
struct Reader {
    turn: Cell<u32>,
    kept: RefCell<Vec<Value>>,
    stores: RefCell<Vec<u32>>,
}

impl Reader {
    fn read(&self, value: EchValue) -> Value {
        if value.bytes.is_null() {
            return Value::Undefined;
        }
        let mut rest = unsafe { std::slice::from_raw_parts(value.bytes, value.length) };
        let value = self.value(&mut rest);
        assert!(rest.is_empty(), "{} bytes are left", rest.len());
        value
    }

    fn value(&self, rest: &mut &[u8]) -> Value {
        fn take<const N: usize>(rest: &mut &[u8]) -> [u8; N] {
            let (taken, after) = rest.split_first_chunk::<N>().unwrap();
            *rest = after;
            *taken
        }
        let count = |rest: &mut &[u8]| u32::from_le_bytes(take(rest));
        let number = |rest: &mut &[u8]| f64::from_le_bytes(take(rest));
        let string = |rest: &mut &[u8]| {
            let length = count(rest) as usize;
            let (taken, after) = rest.split_at(length);
            *rest = after;
            std::str::from_utf8(taken).unwrap().to_string()
        };
        let members = |rest: &mut &[u8]| {
            let members = (0..count(rest)).map(|_| (string(rest), self.value(rest)));
            Value::from(members.collect::<jsvalue::Object>())
        };
        let begin_turn = |rest: &mut &[u8]| {
            let turn = count(rest);
            if self.turn.replace(turn) != turn {
                self.kept.borrow_mut().clear();
                self.stores.borrow_mut().clear();
            }
            count(rest)
        };
        match take::<1>(rest)[0] {
            0x80 => Value::Undefined,
            0x81 => Value::Null,
            0x82 => false.into(),
            0x83 => true.into(),
            0x84 => number(rest).into(),
            0x85 => string(rest).into(),
            0x86 => (0..count(rest)).map(|_| self.value(rest)).collect::<Vec<_>>().into(),
            0x87 => members(rest),
            0x88 | 0x89 => (0..count(rest)).map(|_| Value::from(number(rest))).collect::<Vec<_>>().into(),
            0x8a => jsvalue::Object::from_iter([("$function", number(rest))]).into(),
            0x8b => jsvalue::Object::from_iter([("$callback", number(rest))]).into(),
            0x8c => {
                let index = begin_turn(rest) as usize;
                let object = members(rest);
                let mut kept = self.kept.borrow_mut();
                let length = kept.len().max(index + 1);
                kept.resize(length, Value::Undefined);
                kept[index] = object.clone();
                object
            }
            0x8d => {
                let index = begin_turn(rest) as usize;
                self.kept.borrow()[index].clone()
            }
            0x8e => {
                let index = begin_turn(rest);
                self.stores.borrow_mut().push(index);
                obj! { store: index }.into()
            }
            tag => panic!("the tag {tag:#x}"),
        }
    }
}

/// JSON text as a value of the interface. It has to live until the call returns.
fn json(text: &str) -> EchValue {
    EchValue { bytes: text.as_ptr(), length: text.len() }
}

unsafe extern "C" fn call(ctx: *mut c_void, id: f64, arguments: EchValue, result: *mut c_void) {
    let host = host_of(ctx);
    let arguments = host.reader.read(arguments);
    host.calls.borrow_mut().push((id, arguments.clone()));
    let answer = host.answer.borrow().clone();
    if let Some(answer) = answer {
        // (A panic must not leave this function. The hook of the platform has logged it.)
        let returned = std::panic::catch_unwind(AssertUnwindSafe(|| answer(id, &arguments))).unwrap_or_default().to_json();
        unsafe { ech_return_value(result, json(&returned)) };
    }
}

/// Calls a function of the core like a host does. A result with an object that has functions needs the reader of the host.
fn call_function(function: &Value, arguments: &[Value]) -> Value {
    read_result(&Reader::default(), function, arguments)
}

fn read_result(reader: &Reader, function: &Value, arguments: &[Value]) -> Value {
    let number = function.get("$function").as_f64().unwrap_or_else(|| panic!("a function: {function:?}"));
    let arguments = Value::from(arguments.to_vec()).to_json();
    reader.read(unsafe { ech_function_call(number, json(&arguments)) })
}

unsafe extern "C" fn release(ctx: *mut c_void, id: f64) {
    host_of(ctx).released.borrow_mut().push(id);
}

unsafe extern "C" fn present(ctx: *mut c_void, words: *const u32, count: usize) {
    let words = unsafe { std::slice::from_raw_parts(words, count) };
    host_of(ctx).frames.borrow_mut().push(words.to_vec());
}

unsafe extern "C" fn wants_frames(ctx: *mut c_void, wanted: bool) {
    host_of(ctx).wants_frames.set(wanted);
}

unsafe extern "C" fn set_cursor(ctx: *mut c_void, cursor: *const c_char) {
    host_of(ctx).cursors.borrow_mut().push(string_of(cursor));
}

unsafe extern "C" fn event(ctx: *mut c_void, id: f64, name: *const c_char, params: EchValue) {
    let host = host_of(ctx);
    let (name, params) = (string_of(name), host.reader.read(params));
    host.events.borrow_mut().push((id, name, params.clone()));
    let on_event = host.on_event.borrow().clone();
    if let Some(on_event) = on_event {
        on_event(&params);
    }
}

unsafe extern "C" fn place(ctx: *mut c_void, at: *mut f64) {
    unsafe { at.cast::<[f64; 2]>().write(host_of(ctx).place.get()) };
}

unsafe extern "C" fn save_as_image(
    ctx: *mut c_void, name: *const c_char, r#type: *const c_char, words: *const u32, count: usize,
) {
    let words = unsafe { std::slice::from_raw_parts(words, count) };
    host_of(ctx).saved.borrow_mut().push((string_of(name), string_of(r#type), words.to_vec()));
}

unsafe extern "C" fn show_data_view(ctx: *mut c_void, id: f64, view: EchValue) {
    let host = host_of(ctx);
    *host.data_view.borrow_mut() = Some((id, host.reader.read(view)));
}

unsafe extern "C" fn hide_data_view(ctx: *mut c_void, id: f64) {
    let hidden = host_of(ctx).data_view.take();
    assert_eq!(hidden.map(|(id, _)| id), Some(id));
}

impl Host {
    fn answers(&self, answer: impl Fn(f64, &Value) -> Value + 'static) {
        *self.answer.borrow_mut() = Some(Rc::new(answer));
    }

    fn ctx(&self) -> *mut c_void {
        (self as *const Host as *mut Host).cast()
    }

    fn platform(&self) -> EchPlatform {
        EchPlatform {
            ctx: self.ctx(),
            get_time: Some(get_time),
            measure_text: Some(measure_text),
            image_size: Some(image_size),
            log_message: Some(log_message),
            open_link: None,
            schedule_timer: Some(schedule_timer),
            cancel_timer: Some(cancel_timer),
            call: Some(call),
            release: Some(release),
        }
    }

    fn chart_host(&self) -> EchChartHost {
        EchChartHost {
            ctx: self.ctx(),
            present: Some(present),
            wants_frames: Some(wants_frames),
            set_cursor: Some(set_cursor),
            event: Some(event),
            place: Some(place),
            save_as_image: Some(save_as_image),
            show_data_view: Some(show_data_view),
            hide_data_view: Some(hide_data_view),
        }
    }

    /// `theme` is JSON.
    fn create(&self, theme: Option<&str>) -> *mut EchChart {
        unsafe {
            ech_set_platform(&self.platform());
            ech_chart_create(&self.chart_host(), 400.0, 300.0, 1.0, json(theme.unwrap_or("")), EchValue::NONE)
        }
    }

    /// Calls `ech_chart_frame` while the chart wants frames, as a display link would.
    fn run_frames(&self, chart: *mut EchChart) -> usize {
        let mut count = 0;
        while self.wants_frames.get() && count < 300 {
            unsafe { ech_chart_frame(chart) };
            count += 1;
        }
        count
    }
}

fn c(text: &str) -> CString {
    CString::new(text).unwrap()
}

const BARS: &str = r#"{
    "animation": false,
    "xAxis": {"type": "category", "data": ["a", "b", "c"]},
    "yAxis": {},
    "series": [{"type": "bar", "data": [3, 1, 2]}]
}"#;

fn set_option(chart: *mut EchChart, option: &str) {
    unsafe { ech_chart_set_option(chart, json(option), 0, std::ptr::null()) };
}

fn option_of(chart: *mut EchChart) -> Value {
    Reader::default().read(unsafe { ech_chart_get_option(chart) })
}

fn converted(chart: *mut EchChart, finder: &str, value: &str) -> Value {
    Reader::default().read(unsafe { ech_chart_convert_to_pixel(chart, json(finder), json(value), EchValue::NONE) })
}

/// The pixel of a data value, through the border.
fn pixel_of(chart: *mut EchChart, value: &str) -> [f64; 2] {
    let pixel = converted(chart, r#"{"seriesIndex": 0}"#, value);
    [pixel.at(0).as_f64().unwrap(), pixel.at(1).as_f64().unwrap()]
}

#[test]
fn a_chart_lives_and_draws_through_the_border() {
    let host = Host::default();
    let chart = host.create(None);
    assert!(!chart.is_null());

    set_option(chart, BARS);
    assert!(host.wants_frames.get(), "setOption starts the clock");
    let ticks = host.run_frames(chart);
    assert!(ticks > 0 && ticks < 300, "the clock stops when the chart is still, after {ticks} frames");
    assert!(!host.wants_frames.get());
    let frames = host.frames.borrow().len();
    assert!(frames >= 1, "at least one frame was presented");
    assert!(!host.frames.borrow()[0].is_empty());

    // A resize wakes the chart and paints again.
    unsafe { ech_chart_resize(chart, 500.0, 400.0, 2.0, EchValue::NONE) };
    host.run_frames(chart);
    assert!(host.frames.borrow().len() > frames, "the resize painted a new frame");

    assert!(option_of(chart).get("series").at(0).get("type").is("bar"));

    assert!(unsafe { ech_chart_get_aria_label(chart) }.bytes.is_null(), "no description without `aria`");
    set_option(chart, r#"{"aria": {"enabled": true}, "title": {"text": "Sales"}}"#);
    host.run_frames(chart);
    let label = Reader::default().read(unsafe { ech_chart_get_aria_label(chart) });
    assert!(label.as_str().unwrap().contains("Sales"), "the description of `aria`");

    unsafe { ech_chart_destroy(chart) };
    assert!(!host.wants_frames.get(), "destroying stops the clock");
}

#[test]
fn appended_data_is_painted_in_the_next_frames() {
    let host = Host::default();
    let chart = host.create(None);
    set_option(
        chart,
        r#"{"animation": false, "xAxis": {"min": 0, "max": 9}, "yAxis": {"min": 0, "max": 9}, "series": [
            {"type": "scatter", "data": [[1, 1]]},
            {"type": "scatter", "dimensions": ["x", "y"], "data": {"$typed": [2, 2, null, 3]}}
        ]}"#,
    );
    host.run_frames(chart);
    let frames = host.frames.borrow().len();
    let data = |series: usize| option_of(chart).get("series").at(series).get("data").to_json();
    assert_eq!((data(0), data(1)), ("[[1,1]]".into(), "[2,2,null,3]".into()));

    unsafe { ech_chart_append_data(chart, 0, json(r#"[{"value": [4, 4], "name": "a"}, [5, 5]]"#)) };
    assert!(host.wants_frames.get(), "appendData starts the clock");
    host.run_frames(chart);
    assert_eq!(data(0), r#"[[1,1],{"value":[4,4],"name":"a"},[5,5]]"#);

    let numbers = [6.0, 6.0, 7.0, 7.0];
    unsafe { ech_chart_append_numbers(chart, 1, numbers.as_ptr(), numbers.len()) };
    host.run_frames(chart);
    assert_eq!(host.frames.borrow().len(), frames + 2, "each of them is painted");

    unsafe { ech_chart_on(chart, c("click").as_ptr(), EchValue::NONE, 1.0) };
    click(&host, chart, pixel_of(chart, "[4, 4]"));
    click(&host, chart, pixel_of(chart, "[7, 7]"));
    let clicked: Vec<_> = (host.events.borrow().iter())
        .map(|(.., params)| (params.get("seriesIndex").to_number(), params.get("dataIndex").to_number()))
        .collect();
    assert_eq!(clicked, [(0.0, 1.0), (1.0, 3.0)]);

    // Nothing of these stops the chart.
    unsafe {
        ech_chart_append_data(chart, 7, json("[1]"));
        ech_chart_append_data(chart, 0, json("[1"));
        ech_chart_append_data(chart, 0, EchValue::NONE);
        ech_chart_append_numbers(chart, 0, std::ptr::null(), 0);
        ech_chart_append_data(std::ptr::null_mut(), 0, json("[1]"));
    }
    host.run_frames(chart);
    assert!(!host.logs.borrow().iter().any(|log| log.contains("panicked")), "{:?}", host.logs.borrow());
    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_callback_in_the_option_crosses_the_border_both_ways() {
    let host = Host::default();
    host.answers(|_, _| "L".into());
    let chart = host.create(None);

    set_option(
        chart,
        r#"{
            "animation": false,
            "xAxis": {"type": "category", "data": ["a", "b"], "axisLabel": {"formatter": {"$callback": 7}}},
            "yAxis": {},
            "series": [{"type": "bar", "data": [1, 2]}]
        }"#,
    );
    host.run_frames(chart);

    let calls = host.calls.borrow();
    assert!(!calls.is_empty(), "the axis label formatter was called through the host");
    let (id, arguments) = &calls[0];
    assert_eq!(*id, 7.0);
    assert!(arguments.at(0).is("a") && arguments.at(1).as_f64() == Some(0.0), "the category and its index: {arguments:?}");

    unsafe { ech_chart_destroy(chart) };
}

/// The results are those of ECharts itself, see Oracle/dump-helpers.js.
#[test]
fn the_global_functions_return_what_those_of_echarts_do() {
    let host = Host::default();
    unsafe { ech_set_platform(&host.platform()) };
    let call = |name: &str, arguments: &str| Reader::default().read(unsafe { ech_call(c(name).as_ptr(), json(arguments)) });
    let cases = jsvalue::parse(include_str!("fixtures/helpers.json")).unwrap();
    let cases = cases.as_array().unwrap();
    assert!(cases.len() > 50);
    for case in cases {
        let (name, arguments, expected) = (case.at(0).to_js_string(), case.at(1).to_json(), case.at(2));
        let result = call(&name, &arguments);
        let is_same = match (result.as_f64(), expected.as_f64()) {
            (Some(result), Some(expected)) => (result - expected).abs() <= 1e-12 * expected.abs(),
            _ => result == *expected || (result.is_nullish() && expected.is_nullish()),
        };
        assert!(is_same, "{name}{arguments}: {result:?} instead of {expected:?}");
    }

    // Those that measure a text, with the platform of this test
    let measured = |text: &str| text.len() as f64 * 7.0;
    let rect = call("format.getTextRect", r#"["four", "20px x"]"#);
    assert_eq!((rect.get("x").as_f64(), rect.get("width").as_f64()), (Some(0.0), Some(measured("four"))));
    let wide = measured("a long text");
    assert!(call("format.truncateText", &format!(r#"["a long text", {}, "20px x"]"#, wide + 2.0)).is("a long text"));
    let cut = call("format.truncateText", &format!(r#"["a long text", {}, "20px x", ".."]"#, wide / 2.0)).to_js_string();
    assert!(cut.starts_with('a') && cut.ends_with("..") && measured(&cut) <= wide / 2.0, "{cut}");

    assert!(call("color.random", "[]").to_js_string().starts_with("rgb("));
    host.answers(|_, arguments| (arguments.at(0).to_number() + 180.0).into());
    assert!(call("color.modifyHSL", r##"["#ff0000", {"$callback": 3}]"##).is("rgba(0,255,255,1)"), "a function of the hue");

    unsafe { ech_register_map(c("squares").as_ptr(), json(SQUARES)) };
    assert_eq!(call("getMap", r#"["squares"]"#).get("geoJSON").get("features").as_array().unwrap().len(), 2);
    assert!(call("getMap", r#"["nowhere"]"#).is_nullish());

    assert!(host.logs.borrow().is_empty(), "{:?}", host.logs.borrow());
    assert_eq!(call("format.missing", "[]"), Value::Undefined);
    assert!(host.logs.borrow()[0].contains("format.missing"));
}

#[test]
fn a_shape_and_a_custom_series_are_registered() {
    let host = Host::default();
    // 1 is the `renderItem`, 2 the path of a triangle with `x`, `y` and `size`.
    host.answers(|id, arguments| match id {
        1.0 => {
            let api = arguments.at(1);
            let [index, value] = [0, 1].map(|i| call_function(api.get("value"), &[i.into()]));
            let point = call_function(api.get("coord"), &[vec![index, value].into()]);
            obj! { type: "triangle", shape: obj! { x: point.at(0).clone(), y: point.at(1).clone() } }.into()
        }
        _ => {
            let shape = arguments.at(0);
            let [x, y, size] = ["x", "y", "size"].map(|key| shape.get(key).to_number());
            vec![1.0, x, y, 2.0, x + size, y + size, 2.0, x - size, y + size, 6.0].into()
        }
    });
    unsafe {
        ech_set_platform(&host.platform());
        ech_register_custom_series(c("triangles").as_ptr(), 1.0);
        ech_register_shape(c("triangle").as_ptr(), json(r#"{"x": 0, "y": 0, "size": 12}"#), 2.0);
    }
    let chart = host.create(None);
    set_option(chart, &BARS.replace(r#""type": "bar""#, r#""type": "custom", "renderItem": "triangles""#));
    host.run_frames(chart);
    let of_shape = host.calls.borrow().iter().filter(|(id, _)| *id == 2.0).map(|(_, a)| a.at(0).clone()).collect::<Vec<_>>();
    assert!(of_shape.len() >= 3 && of_shape[0].get("size").as_f64() == Some(12.0), "{of_shape:?}");

    unsafe { ech_chart_on(chart, c("click").as_ptr(), EchValue::NONE, 5.0) };
    let [x, y] = pixel_of(chart, "[0, 3]");
    unsafe { ech_chart_set_pointer_size(chart, 0.0) };
    click(&host, chart, [x - 8.0, y + 2.0]);
    assert!(host.events.borrow().is_empty(), "beside the triangle");
    click(&host, chart, [x, y + 10.0]);
    assert_eq!(host.events.borrow().len(), 1, "in it");
    assert!(host.logs.borrow().is_empty(), "{:?}", host.logs.borrow());

    // A path that ends in the middle of a command
    host.answers(|_, _| vec![1.0, 2.0].into());
    set_option(chart, r#"{"graphic": {"type": "triangle"}, "series": []}"#);
    host.run_frames(chart);
    assert!(host.logs.borrow().iter().any(|log| log.contains("the shape triangle")), "{:?}", host.logs.borrow());
    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_finger_hits_a_small_symbol() {
    let host = Host::default();
    let chart = host.create(None);
    set_option(
        chart,
        r#"{"animation": false, "xAxis": {"min": 0, "max": 10}, "yAxis": {"min": 0, "max": 10},
            "series": [{"type": "scatter", "symbolSize": 4, "data": [[5, 5]]}]}"#,
    );
    host.run_frames(chart);
    unsafe { ech_chart_on(chart, c("click").as_ptr(), EchValue::NONE, 1.0) };
    let [x, y] = pixel_of(chart, "[5, 5]");
    let beside = [x + 12.0, y];
    assert!(click(&host, chart, beside).is_empty(), "a mouse has to hit it");
    assert_eq!(click(&host, chart, [x, y]).len(), 1);
    unsafe { ech_chart_set_pointer_size(chart, 44.0) };
    assert_eq!(click(&host, chart, beside).len(), 2, "a finger does not");
    assert_eq!(click(&host, chart, [x + 30.0, y]).len(), 2, "but it has to be near");
    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_feature_of_the_toolbox_marks_its_button() {
    let host = Host::default();
    host.answers(|_, arguments| {
        let (name, this) = (arguments.at(2), arguments.at(3));
        assert!(name.is("myTool") && this.get("model").get("option").get("title").is("Tool"), "{arguments:?}");
        call_function(this.get("model").get("setIconStatus"), &[name.clone(), "emphasis".into()]);
        Value::Undefined
    });
    let chart = host.create(None);
    set_option(
        chart,
        r#"{"toolbox": {"left": 0, "top": 0, "itemSize": 20, "padding": 0, "feature":
            {"myTool": {"show": true, "title": "Tool", "icon": "M0,0L10,0L10,10L0,10Z", "onclick": {"$callback": 1}}}}}"#,
    );
    host.run_frames(chart);
    let status = |chart| option_of(chart).get("toolbox").at(0).get("feature").get("myTool").get("iconStatus").clone();
    assert!(status(chart).get("myTool").is_nullish());
    click(&host, chart, [10.0, 10.0]);
    assert_eq!(host.calls.borrow().len(), 1);
    assert!(status(chart).get("myTool").is("emphasis"), "{:?}", status(chart));
    unsafe { ech_chart_destroy(chart) };
}

/// The width, the height and the pixel ratio of a frame, its background, and how many bytes it has
fn about_frame(words: &[u32]) -> ([f32; 3], u32) {
    assert_eq!(words[0], drawlist::format::MAGIC);
    assert_eq!(words.len(), drawlist::format::HEADER_WORDS + (words[6] + words[7]) as usize);
    ([words[2], words[3], words[4]].map(f32::from_bits), words[5])
}

fn image_of(chart: *mut EchChart, opts: &str, connected: bool) -> Vec<u32> {
    let mut count = 0;
    let words = unsafe { ech_chart_get_image(chart, json(opts), connected, &mut count) };
    assert_eq!(words.is_null(), count == 0);
    if count == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(words, count) }.to_vec() }
}

/// The instructions of the drawing section with their arguments
fn instructions(words: &[u32]) -> Vec<(u32, &[u32])> {
    let mut rest = &words[drawlist::format::HEADER_WORDS + words[6] as usize..];
    let mut found = Vec::new();
    while let [head, after @ ..] = rest {
        let (arguments, after) = after.split_at((head >> 8) as usize);
        found.push((head & 0xff, arguments));
        rest = after;
    }
    found
}

/// How many texts and paths are drawn
fn drawn(words: &[u32]) -> [usize; 2] {
    use drawlist::format::op;
    let count = |ops: &[u32]| instructions(words).iter().filter(|(op, _)| ops.contains(op)).count();
    [count(&[op::DRAW_TEXT]), count(&[op::FILL_PATH, op::STROKE_PATH])]
}

#[test]
fn an_image_shows_the_chart_or_its_group() {
    let (one, two) = (Host::default(), Host::default());
    let chart = one.create(None);
    let option = r##"{"animation": false, "backgroundColor": "#102030", "title": {"text": "Sales"},
        "xAxis": {"data": ["a", "b"]}, "yAxis": {}, "series": [{"type": "bar", "data": [1, 2]}]}"##;
    assert!(!image_of(chart, "{}", false).is_empty(), "also before there is an option");
    set_option(chart, option);
    one.run_frames(chart);
    let frame = one.frames.borrow().last().unwrap().clone();

    let whole = image_of(chart, "", false);
    assert_eq!(about_frame(&whole), ([400.0, 300.0, 1.0], 0), "the background of a chart is a part of the image");
    assert_eq!(drawn(&whole), drawn(&frame));
    assert_eq!(whole, image_of(chart, "{}", true), "without a group there is only this chart");
    let without = image_of(chart, r#"{"pixelRatio": 3, "excludeComponents": ["title"]}"#, false);
    assert_eq!(about_frame(&without).0, [400.0, 300.0, 3.0]);
    assert_eq!(drawn(&without), drawn(&whole).map(|count| count - 1), "its text and its background");

    // The chart does not know about it.
    let count = one.frames.borrow().len();
    unsafe { ech_chart_frame(chart) };
    assert_eq!(one.frames.borrow().len(), count);
    set_option(chart, r#"{"title": {"text": "More"}}"#);
    let changed = image_of(chart, "", false);
    one.run_frames(chart);
    let frame = one.frames.borrow().last().unwrap().clone();
    assert_eq!([drawn(&frame), drawn(&changed)], [drawn(&whole); 2], "what was dirty is still painted");
    let sent = String::from_utf16_lossy(&frame.iter().flat_map(|word| [*word as u16, (*word >> 16) as u16]).collect::<Vec<_>>());
    assert!(sent.contains("More"));

    let other = unsafe { ech_chart_create(&two.chart_host(), 200.0, 100.0, 1.0, EchValue::NONE, EchValue::NONE) };
    set_option(other, option);
    one.place.set([50.0, 20.0]);
    two.place.set([450.0, 340.0]);
    unsafe {
        ech_chart_set_group(chart, c("both").as_ptr());
        ech_chart_set_group(other, c("both").as_ptr());
        ech_connect(c("both").as_ptr());
    }
    let both = image_of(chart, r##"{"pixelRatio": 2, "connectedBackgroundColor": "#ffffff"}"##, true);
    assert_eq!(about_frame(&both), ([600.0, 420.0, 2.0], 0xffff_ffff));
    let [texts, paths] = drawn(&image_of(other, "", false));
    assert_eq!(drawn(&both), [drawn(&whole)[0] + texts, drawn(&whole)[1] + paths]);
    unsafe {
        ech_disconnect(c("both").as_ptr());
        ech_chart_destroy(chart);
        ech_chart_destroy(other);
    }
}

/// A chart with one feature in the toolbox, whose icon is around the point 10, 10
fn chart_with_tool(host: &Host, feature: &str) -> *mut EchChart {
    let chart = host.create(None);
    set_option(
        chart,
        &format!(
            r#"{{"animation": false, "xAxis": {{"data": ["a", "b"]}}, "yAxis": {{}},
                "toolbox": {{"left": 0, "top": 0, "itemSize": 20, "padding": 0, "feature": {{{feature}}}}},
                "series": [{{"name": "s", "type": "bar", "data": [3, 1]}}]}}"#
        ),
    );
    host.run_frames(chart);
    chart
}

#[test]
fn the_toolbox_saves_an_image() {
    let host = Host::default();
    let chart = chart_with_tool(
        &host,
        r##""saveAsImage": {"icon": "M0,0L10,0L10,10L0,10Z", "name": "sales", "type": "jpeg", "pixelRatio": 2}"##,
    );
    click(&host, chart, [10.0, 10.0]);
    let saved = host.saved.borrow();
    let [(name, r#type, words)] = &saved[..] else { panic!("{} images", saved.len()) };
    assert_eq!([&name[..], &r#type[..]], ["sales.jpeg", "jpeg"]);
    assert_eq!(about_frame(words).0, [400.0, 300.0, 2.0]);
    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn the_toolbox_shows_the_data_and_takes_a_change() {
    let host = Host::default();
    let chart = chart_with_tool(&host, r##""dataView": {"icon": "M0,0L10,0L10,10L0,10Z"}"##);
    let open = || {
        click(&host, chart, [10.0, 10.0]);
        host.data_view.borrow().clone().expect("a data view")
    };
    let data = || option_of(chart).get("series").at(0).get("data").clone();

    let (id, view) = open();
    assert!(view.get("title").is("Data View") && view.get("closeText").is("Close"), "{view:?}");
    assert!(!view.get("readOnly").truthy() && view.get("html").is_nullish());
    let text = view.get("text").to_js_string().to_string();
    assert_eq!(text, " \ts\na\t3\nb\t1");
    ech_data_view_close(id);
    assert!(host.data_view.borrow().is_none());
    assert_eq!(data().to_json(), "[3,1]");

    // Another click replaces the view.
    let (first, _) = open();
    let (id, _) = open();
    assert!(id != first);
    unsafe {
        ech_data_view_refresh(first, c("nonsense").as_ptr());
        ech_data_view_refresh(id, c(&text.replace('3', "7")).as_ptr());
    }
    assert!(host.data_view.borrow().is_none());
    assert!(data().at(0).to_json().contains('7'), "{}", data().to_json());

    open();
    unsafe { ech_chart_destroy(chart) };
    assert!(host.data_view.borrow().is_none(), "the end of the chart closes it");
}

#[test]
fn a_resize_can_be_animated_and_silent() {
    let host = Host::default();
    let chart = host.create(None);
    set_option(chart, BARS);
    host.run_frames(chart);
    unsafe { ech_chart_on(chart, c("updated").as_ptr(), EchValue::NONE, 1.0) };
    let frames = |opts: &str| {
        let before = host.frames.borrow().len();
        unsafe { ech_chart_resize(chart, 400.0 + before as f64, 300.0, 1.0, json(opts)) };
        host.run_frames(chart);
        host.frames.borrow().len() - before
    };
    set_option(chart, r#"{"animation": true}"#);
    host.run_frames(chart);
    let events = || host.events.borrow().len();
    let before = events();
    assert!(frames("") <= 2);
    assert_eq!(events(), before + 1);
    assert!(frames(r#"{"animation": {"duration": 300}}"#) > 5);
    assert_eq!(events(), before + 2);
    frames(r#"{"silent": true}"#);
    unsafe { ech_chart_set_theme(chart, json(r#"{"title": {}}"#), json(r#"{"silent": true}"#)) };
    assert_eq!(events(), before + 2);
    unsafe { ech_chart_set_theme(chart, json(r#"{"title": {}}"#), EchValue::NONE) };
    assert_eq!(events(), before + 3);

    unsafe { ech_chart_show_loading(chart, c("spinner").as_ptr(), EchValue::NONE) };
    assert!(host.logs.borrow().iter().any(|log| log.contains("spinner")), "there is no such effect");
    unsafe { ech_chart_show_loading(chart, std::ptr::null(), json(r#"{"text": "Wait"}"#)) };
    assert_eq!(drawn(&image_of(chart, "", false))[0], drawn(&host.frames.borrow().last().unwrap().clone())[0] + 1);
    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn an_event_becomes_an_action() {
    let host = Host::default();
    let chart = host.create(None);
    let event = json(r#"{"type": "legendselectchanged", "name": "a"}"#);
    let action = Reader::default().read(unsafe { ech_chart_make_action_from_event(chart, event) });
    assert!(action.get("type").is("legendToggleSelect") && action.get("name").is("a"), "{action:?}");
    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_handler_of_a_graphic_element_gets_the_event_and_the_element() {
    let host = Host::default();
    let chart = host.create(None);
    set_option(
        chart,
        r#"{"graphic": {"type": "rect", "id": "r", "name": "button", "x": 20, "y": 30, "shape": {"width": 50, "height": 50},
            "onmousemove": {"$callback": 5}}}"#,
    );
    host.run_frames(chart);
    // A move is delivered with the frame.
    unsafe { ech_chart_mouse_move(chart, 25.0, 40.0, 0, 0) };
    unsafe { ech_chart_frame(chart) };

    let calls = host.calls.borrow();
    let (id, arguments) = &calls[0];
    assert_eq!((*id, calls.len()), (5.0, 1));
    let (event, element) = (arguments.at(0), arguments.at(1));
    assert!(event.get("type").is("mousemove") && event.get("offsetX").as_f64() == Some(25.0));
    assert!(event.get("target").get("name").is("button") && element.get("id").is("r"));
    assert_eq!((element.get("x").as_f64(), element.get("shape").get("width").as_f64()), (Some(20.0), Some(50.0)));

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_transform_of_the_host_reads_the_source_and_returns_rows() {
    let host = Host::default();
    host.answers(|_, arguments| {
        let params = arguments.at(0);
        assert_eq!(params.get("config"), &obj! { by: "name" }.into());
        let source = params.get("upstream");
        assert!(source.get("sourceFormat").is("arrayRows"));
        let call = |method: &str, arguments: &[Value]| call_function(source.get(method), arguments);
        let expected = r#"[["name", "a", "b"], ["x", 1, 4], ["y", 2, 5]]"#;
        assert_eq!(call("cloneRawData", &[]), jsvalue::parse(expected).unwrap());
        assert_eq!(call("getDimensionInfo", &["b".into()]), obj! { index: 2, name: "b", displayName: "b" }.into());
        assert_eq!(call("cloneAllDimensionInfo", &[]).as_array().unwrap().len(), 3);
        let count = call("count", &[]).to_number() as usize;
        let row = |index: usize| {
            let value = |dimension: usize| call("retrieveValue", &[index.into(), dimension.into()]);
            Value::from(vec![value(0), (value(1).to_number() + value(2).to_number()).into()])
        };
        let dimensions: Vec<Value> = vec!["name".into(), "sum".into()];
        obj! { dimensions: dimensions, data: (0..count).map(row).collect::<Vec<_>>() }.into()
    });
    let chart = host.create(None);
    unsafe { ech_register_transform(c("my:sum").as_ptr(), 11.0) };

    set_option(
        chart,
        r#"{
            "animation": false, "xAxis": {"type": "category"}, "yAxis": {},
            "dataset": [
                {"source": [["name", "a", "b"], ["x", 1, 4], ["y", 2, 5]]},
                {"transform": {"type": "my:sum", "config": {"by": "name"}}}
            ],
            "series": [{"type": "bar", "datasetIndex": 1}]
        }"#,
    );
    host.run_frames(chart);

    let calls = host.calls.borrow();
    assert_eq!((calls[0].0, calls.len()), (11.0, 1));
    let option = option_of(chart);
    drop(calls);
    assert!(option.get("dataset").at(1).is_object());
    let [_, high] = pixel_of(chart, r#"["y", 7]"#);
    assert!((0.0..200.0).contains(&high), "the axis covers the result of the transform");

    unsafe { ech_chart_destroy(chart) };
}

const CUSTOM: &str = r#"{
    "animation": false, "xAxis": {"type": "category", "data": ["a", "b", "c"]}, "yAxis": {},
    "series": [{"type": "custom", "data": [3, 1, 2], "renderItem": {"$callback": 21}}]
}"#;

#[test]
fn render_item_calls_the_functions_of_its_api() {
    let host = Host::default();
    // What `renderItem` has heard from the api, for each item
    let heard: Rc<RefCell<Vec<[Value; 5]>>> = Rc::default();
    let log = heard.clone();
    host.answers(move |_, arguments| {
        let (params, api) = (arguments.at(0), arguments.at(1));
        let call = |method: &str, arguments: &[Value]| call_function(api.get(method), arguments);
        assert_eq!(params.get("coordSys").get("type"), &"cartesian2d".into());
        let value = [call("value", &[0.into()]), call("value", &[1.into()])];
        let top = call("coord", &[value.to_vec().into()]);
        let size = call("size", &[vec![1.into(), value[1].clone()].into()]);
        let bars = call("barLayout", &[obj! { count: 1 }.into()]);
        let width = bars.at(0).get("width").to_number();
        let rect = obj! {
            x: top.at(0).to_number() - width / 2.0, y: top.at(1).clone(), width: width, height: size.at(1).clone()
        };
        log.borrow_mut().push([params.get("dataIndex").clone(), value[1].clone(), top, size, call("visual", &["color".into()])]);
        obj! { type: "rect", shape: rect, style: call("style", &[]) }.into()
    });
    let chart = host.create(None);
    set_option(chart, CUSTOM);
    host.run_frames(chart);

    assert_eq!(host.logs.borrow().len(), 0, "{:?}", host.logs.borrow());
    for (index, [dataIndex, value, top, size, color]) in heard.borrow().iter().enumerate() {
        assert_eq!((dataIndex.as_f64(), value.as_f64()), (Some(index as f64), Some([3.0, 1.0, 2.0][index])));
        let [x, y] = pixel_of(chart, &format!("[{index}, {}]", value.to_number()));
        assert_eq!(top, &Value::from(vec![x, y]));
        let [_, bottom] = pixel_of(chart, "[0, 0]");
        assert!((size.at(1).to_number() - (bottom - y)).abs() < 1e-9);
        assert!(color.is("#5070dd"), "{color:?}");
    }
    assert_eq!(heard.borrow().len(), 3);
    // The rectangles are where the bars of a bar series are.
    let [x, y] = pixel_of(chart, "[0, 1.5]");
    unsafe { ech_chart_on(chart, c("click").as_ptr(), EchValue::NONE, 1.0) };
    assert_eq!(click(&host, chart, [x, y]), ["a"]);

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_function_of_an_argument_that_is_called_too_late_returns_nothing() {
    let host = Host::default();
    let saved: Rc<RefCell<Value>> = Rc::default();
    let save = saved.clone();
    host.answers(move |_, arguments| {
        *save.borrow_mut() = arguments.at(1).get("value").clone();
        assert_eq!(call_function(&save.borrow(), &[1.into(), 0.into()]), 3.into());
        Value::Null
    });
    let chart = host.create(None);
    set_option(chart, CUSTOM);
    host.run_frames(chart);

    assert_eq!(call_function(&saved.borrow(), &[1.into(), 0.into()]), Value::Undefined);
    assert!(host.logs.borrow()[0].contains("called after the callback"), "{:?}", host.logs.borrow());
    let elsewhere = saved.borrow().to_json();
    std::thread::spawn(move || {
        let function = jsvalue::parse(&elsewhere).unwrap();
        assert_eq!(call_function(&function, &[1.into(), 0.into()]), Value::Undefined);
    })
    .join()
    .unwrap();

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn during_changes_its_element() {
    let host = Host::default();
    let last: Rc<Cell<f64>> = Rc::default();
    let widest = last.clone();
    let reader = host.reader.clone();
    host.answers(move |id, arguments| match id {
        21.0 => {
            let shape = obj! { x: 10, y: 10, width: 20, height: 20 };
            let during = jsvalue::parse(r#"{"$callback": 22}"#).unwrap();
            obj! {
                type: "rect", shape: shape, x: 100, enterFrom: obj! { x: 0 }, enterAnimation: obj! { duration: 100 },
                during: during
            }
            .into()
        }
        _ => {
            let api = arguments.at(0);
            let x = call_function(api.get("getTransform"), &["x".into()]).to_number();
            widest.set(x);
            // The setters return the object itself.
            let api = &read_result(&reader, api.get("setShape"), &["width".into(), (20.0 + x).into()]);
            let api = &read_result(&reader, api.get("setExtra"), &["seen".into(), x.into()]);
            assert_eq!(call_function(api.get("getExtra"), &["seen".into()]), x.into());
            assert_eq!(call_function(api.get("getShape"), &["width".into()]), (20.0 + x).into());
            Value::Null
        }
    });
    let chart = host.create(None);
    set_option(chart, &CUSTOM.replace("\"animation\": false,", "").replace("[3, 1, 2]", "[3]"));
    host.run_frames(chart);
    assert!(host.calls.borrow().iter().filter(|(id, _)| *id == 22.0).count() > 3);
    assert_eq!(last.get(), 100.0);
    assert_eq!(host.logs.borrow().len(), 0, "{:?}", host.logs.borrow());

    unsafe { ech_chart_destroy(chart) };
    let mut released = host.released.borrow().clone();
    released.sort_by(f64::total_cmp);
    assert!(released.starts_with(&[21.0, 22.0]), "the functions of the chart, and that of its element: {released:?}");
}

#[test]
fn the_callback_of_a_tooltip_works_later() {
    let host = Host::default();
    let given: Rc<RefCell<Vec<Value>>> = Rc::default();
    let log = given.clone();
    host.answers(move |_, arguments| {
        *log.borrow_mut() = arguments.as_array().unwrap().to_vec();
        "loading".into()
    });
    let chart = host.create(None);
    let option = BARS.replacen('{', r#"{"tooltip": {"formatter": {"$callback": 5}},"#, 1);
    set_option(chart, &option);
    host.run_frames(chart);

    let [x, y] = pixel_of(chart, "[0, 1.5]");
    unsafe { ech_chart_mouse_move(chart, x, y, 0, 0) };
    host.run_frames(chart);
    unsafe { ech_chart_frame(chart) };
    let [params, ticket, callback] = <[Value; 3]>::try_from(given.borrow().clone()).unwrap();
    assert!(params.get("name").is("a"));
    let frames = host.frames.borrow().len();
    call_function(&callback, &[ticket.clone(), "a much longer text than before".into()]);
    host.run_frames(chart);
    assert!(host.frames.borrow().len() > frames, "the new content was painted");
    assert_eq!(host.logs.borrow().len(), 0, "{:?}", host.logs.borrow());

    unsafe { ech_chart_destroy(chart) };
    call_function(&callback, &[ticket, "too late".into()]);
    assert_eq!(host.logs.borrow().len(), 1);
    assert_eq!(*host.released.borrow(), [5.0]);
}

#[test]
fn the_host_can_forget_a_function_that_was_replaced() {
    let host = Host::default();
    host.answers(|id, _| Value::from(id).to_js_string().into());
    let chart = host.create(None);
    let labels = |id: u32| format!(r#"{{"xAxis": {{"axisLabel": {{"formatter": {{"$callback": {id}}}}}}}}}"#);
    set_option(chart, BARS);
    for id in 1..=3 {
        set_option(chart, &labels(id));
        host.run_frames(chart);
    }
    assert_eq!(*host.released.borrow(), [1.0, 2.0]);
    unsafe { ech_chart_destroy(chart) };
    assert_eq!(*host.released.borrow(), [1.0, 2.0, 3.0]);
}

#[test]
fn a_callback_can_destroy_its_chart() {
    // An event
    let host = Host::default();
    let chart = host.create(None);
    set_option(chart, BARS);
    host.run_frames(chart);
    unsafe { ech_chart_on(chart, c("click").as_ptr(), EchValue::NONE, 1.0) };
    let bar = pixel_of(chart, "[0, 1.5]");
    *host.on_event.borrow_mut() = Some(Rc::new(move |_| unsafe { ech_chart_destroy(chart) }));
    unsafe {
        ech_chart_mouse_down(chart, bar[0], bar[1], 1, 0);
        ech_chart_mouse_up(chart, bar[0], bar[1], 1, 0, 1);
    }
    assert_eq!(host.events.borrow().len(), 1);
    assert_eq!(host.logs.borrow().len(), 0, "{:?}", host.logs.borrow());

    // A function of the option, in the middle of an update
    let host = Host::default();
    let chart = host.create(None);
    host.answers(move |_, _| {
        unsafe { ech_chart_destroy(chart) };
        "label".into()
    });
    // (The second label would destroy it again.)
    set_option(chart, r#"{"xAxis": {"data": ["a"], "axisLabel": {"formatter": {"$callback": 9}, "interval": 0}}, "yAxis": {"show": false},
        "title": {"text": "t"}, "series": {"type": "bar", "data": [1]}}"#);
    assert_eq!(host.frames.borrow().len(), 0);
}

#[test]
fn a_projection_with_a_stream_calls_back_after_it_has_returned() {
    let host = Host::default();
    let out: Rc<RefCell<Value>> = Rc::default();
    let points: Rc<Cell<usize>> = Rc::default();
    let count = points.clone();
    host.answers(move |id, arguments| match id {
        1.0 => vec![arguments.at(0).at(0).clone(), (-arguments.at(0).at(1).to_number()).into()].into(),
        // The stream, whose functions call those of the argument of this function
        3.0 => {
            *out.borrow_mut() = arguments.at(0).clone();
            let functions = r#"{"polygonStart": {"$callback": 10}, "polygonEnd": {"$callback": 11}, "lineStart":
                {"$callback": 12}, "lineEnd": {"$callback": 13}, "point": {"$callback": 14}}"#;
            jsvalue::parse(functions).unwrap()
        }
        14.0 => {
            count.set(count.get() + 1);
            let y = -arguments.at(1).to_number();
            call_function(out.borrow().get("point"), &[arguments.at(0).clone(), y.into()])
        }
        id => {
            let names = ["polygonStart", "polygonEnd", "lineStart", "lineEnd"];
            call_function(out.borrow().get(names[id as usize - 10]), &[])
        }
    });
    let chart = host.create(None);
    unsafe { ech_register_map(c("squares").as_ptr(), json(SQUARES)) };
    set_option(
        chart,
        r#"{"animation": false, "geo": {"map": "squares", "projection": {
            "project": {"$callback": 1}, "unproject": {"$callback": 1}, "stream": {"$callback": 3}}}}"#,
    );
    host.run_frames(chart);
    assert_eq!(points.get(), 10, "the points of both squares");
    assert_eq!(host.logs.borrow().len(), 0, "{:?}", host.logs.borrow());

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn events_are_subscribed_and_unsubscribed() {
    let host = Host::default();
    let chart = host.create(None);
    set_option(chart, BARS);
    host.run_frames(chart);

    unsafe { ech_chart_on(chart, c("click").as_ptr(), EchValue::NONE, 42.0) };
    let [x, y] = pixel_of(chart, "[0, 1.5]");
    let tap = [1.0, x, y];
    unsafe {
        ech_chart_touch(chart, 0, tap.as_ptr(), 1, 1, 1, 0);
        ech_chart_touch(chart, 2, tap.as_ptr(), 1, 1, 1, 0);
    }
    {
        let events = host.events.borrow();
        let click = events.iter().find(|(_, name, _)| name == "click");
        let (id, _, params) = click.expect("a tap on a bar clicks");
        assert_eq!(*id, 42.0);
        assert_eq!(params.get("seriesIndex").as_f64(), Some(0.0), "{params:?}");
    }

    host.events.borrow_mut().clear();
    unsafe { ech_chart_off(chart, c("click").as_ptr(), 42.0) };
    unsafe {
        ech_chart_touch(chart, 0, tap.as_ptr(), 1, 1, 1, 0);
        ech_chart_touch(chart, 2, tap.as_ptr(), 1, 1, 1, 0);
    }
    assert!(host.events.borrow().is_empty(), "off unsubscribed the handler");

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn an_event_has_the_event_of_the_element_and_the_zrender_has_events_too() {
    let host = Host::default();
    let chart = host.create(None);
    set_option(chart, BARS);
    host.run_frames(chart);
    let [x, y] = pixel_of(chart, "[0, 1.5]");
    unsafe {
        ech_chart_on(chart, c("click").as_ptr(), EchValue::NONE, 1.0);
        ech_chart_zr_on(chart, c("click").as_ptr(), 2.0);
        ech_chart_zr_on(chart, c("globalout").as_ptr(), 3.0);
        ech_chart_zr_on(chart, c("rendered").as_ptr(), 4.0);
    }
    click(&host, chart, [x, y]);
    click(&host, chart, [398.0, 2.0]);
    unsafe { ech_chart_mouse_exit(chart, 401.0, 2.0, false) };
    let events = host.events.take();
    let of = |id: f64| events.iter().filter(|event| event.0 == id).map(|(.., params)| params).collect::<Vec<_>>();

    let [params] = of(1.0)[..] else { panic!("one click hit a bar") };
    let event = params.get("event");
    assert!(event.get("type").is("click") && event.get("which").as_f64() == Some(1.0), "{event:?}");
    assert_eq!((event.get("offsetX").as_f64(), event.get("offsetY").as_f64()), (Some(x), Some(y)));
    let [on_bar, on_nothing] = of(2.0)[..] else { panic!("both clicks are clicks on the canvas") };
    assert!(on_bar.get("target").is_object() && !on_nothing.get("target").truthy());
    assert_eq!((on_nothing.get("offsetX").as_f64(), on_nothing.get("offsetY").as_f64()), (Some(398.0), Some(2.0)));
    assert_eq!(of(3.0).len(), 1);
    assert!(of(4.0)[0].get("elapsedTime").as_f64().is_some());

    unsafe { ech_chart_zr_off(chart, std::ptr::null(), -1.0) };
    click(&host, chart, [x, y]);
    assert_eq!(host.events.borrow().iter().map(|event| event.0).collect::<Vec<_>>(), [1.0]);
    assert_eq!(host.logs.borrow().len(), 0, "{:?}", host.logs.borrow());

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_chart_has_a_size_and_can_be_cleared() {
    let host = Host::default();
    let chart = host.create(None);
    set_option(chart, BARS);
    unsafe {
        assert_eq!((ech_chart_get_width(chart), ech_chart_get_height(chart)), (400.0, 300.0));
        ech_chart_resize(chart, 500.0, 200.0, 2.0, EchValue::NONE);
        assert_eq!((ech_chart_get_width(chart), ech_chart_get_height(chart)), (500.0, 200.0));
        assert_eq!(ech_chart_get_device_pixel_ratio(chart), 2.0);
        let color = Reader::default().read(ech_chart_get_visual(chart, json(r#"{"seriesIndex": 0}"#), c("color").as_ptr()));
        assert_eq!(color, "#5070dd".into());
        ech_chart_clear(chart);
    }
    assert_eq!(option_of(chart).get("series"), &Vec::<Value>::new().into());
    set_option(chart, BARS);
    assert!(option_of(chart).get("series").at(0).get("type").is("bar"));
    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn an_option_can_be_set_again_with_its_functions() {
    let host = Host::default();
    host.answers(|_, arguments| format!("<{}>", arguments.at(0).to_js_string()).into());
    let chart = host.create(None);
    let option = BARS.replacen("\"c\"]", "\"c\"], \"axisLabel\": {\"formatter\": {\"$callback\": 8}}", 1);
    set_option(chart, &option);
    host.run_frames(chart);
    let option = option_of(chart);
    assert_eq!(option.get("xAxis").at(0).get("axisLabel").get("formatter").to_json(), r#"{"$callback":8}"#);

    host.calls.borrow_mut().clear();
    let other = host.create(None);
    set_option(other, &option.to_json());
    host.run_frames(other);
    assert!(host.calls.borrow().iter().all(|(id, _)| *id == 8.0) && !host.calls.borrow().is_empty());
    unsafe {
        ech_chart_destroy(chart);
        ech_chart_destroy(other);
    }
}

#[test]
fn numbers_that_json_does_not_have_cross_in_both_directions() {
    let host = Host::default();
    let chart = host.create(None);
    // {"xAxis": {"max": Infinity}, "yAxis": {}, "series": {"type": "line", "data": [1, NaN, 3]}}
    let mut option = Vec::new();
    let string = |out: &mut Vec<u8>, text: &str| {
        out.extend((text.len() as u32).to_le_bytes());
        out.extend(text.as_bytes());
    };
    let numbers = |out: &mut Vec<u8>, numbers: &[f64]| numbers.iter().for_each(|number| out.extend(number.to_le_bytes()));
    option.extend([0x87, 3, 0, 0, 0]);
    string(&mut option, "xAxis");
    option.extend([0x87, 1, 0, 0, 0]);
    string(&mut option, "max");
    option.push(0x84);
    numbers(&mut option, &[f64::INFINITY]);
    string(&mut option, "yAxis");
    option.extend([0x87, 0, 0, 0, 0]);
    string(&mut option, "series");
    option.extend([0x87, 2, 0, 0, 0]);
    string(&mut option, "type");
    option.push(0x85);
    string(&mut option, "line");
    string(&mut option, "data");
    option.extend([0x88, 3, 0, 0, 0]);
    numbers(&mut option, &[1.0, f64::NAN, 3.0]);
    let value = EchValue { bytes: option.as_ptr(), length: option.len() };
    unsafe { ech_chart_set_option(chart, value, 0, std::ptr::null()) };

    let option = option_of(chart);
    assert_eq!(option.get("xAxis").at(0).get("max").as_f64(), Some(f64::INFINITY));
    assert!(option.get("series").at(0).get("data").at(1).to_number().is_nan());
    assert_eq!(host.logs.borrow().len(), 0, "{:?}", host.logs.borrow());
    unsafe { ech_chart_destroy(chart) };
}

/// Whether the chart uses the steps of a drag with one finger: down, two moves, up, and down again.
fn uses_drag(chart: *mut EchChart, [x, y]: [f64; 2]) -> [bool; 5] {
    let step = |phase, by: f64| unsafe { ech_chart_touch(chart, phase, [7.0, x + by, y + by].as_ptr(), 1, 1, 1, 0) };
    let used = [step(0, 0.0), step(1, 5.0), step(1, 9.0), step(2, 9.0), step(0, 9.0)];
    step(3, 9.0);
    used
}

#[test]
fn a_scroll_view_must_not_take_a_drag_that_the_chart_uses() {
    let host = Host::default();
    let make = |more: &str| {
        let chart = host.create(None);
        set_option(chart, &BARS.replacen('{', &format!("{{{more},"), 1));
        host.run_frames(chart);
        chart
    };
    // The dataZoom takes a drag that starts between the bars too, from its first move. A pinch as well.
    let chart = make(
        r#""dataZoom": [{"type": "inside", "start": 20, "end": 80}, {"type": "slider", "height": 30, "bottom": 5}]"#
    );
    let [x, _] = pixel_of(chart, "[1, 1]");
    assert_eq!(uses_drag(chart, [x + 40.0, 80.0]), [false, true, true, true, false]);
    assert!(unsafe { ech_chart_pinch(chart, x, 80.0, 1.2) });
    // Its slider can be dragged, which is known at once.
    assert_eq!(uses_drag(chart, [200.0, 280.0])[..4], [true; 4]);
    unsafe { ech_chart_destroy(chart) };

    // So can an element of the app. Only a title cannot.
    let chart = make(
        r#""title": {"text": "Title"},
           "graphic": {"type": "circle", "draggable": true, "shape": {"cx": 350, "cy": 40, "r": 9}}"#
    );
    assert_eq!(uses_drag(chart, [350.0, 40.0])[..4], [true; 4]);
    assert_eq!(uses_drag(chart, [10.0, 10.0]), [false; 5]);
    unsafe { ech_chart_destroy(chart) };
    assert_eq!(host.logs.borrow().len(), 0, "{:?}", host.logs.borrow());
}

#[test]
fn input_reports_whether_the_chart_used_it() {
    let host = Host::default();
    let chart = host.create(None);
    set_option(chart, BARS);
    host.run_frames(chart);

    let [x, y] = pixel_of(chart, "[0, 1.5]");
    let on_bar = [1.0, x, y];
    let empty = [1.0, 398.0, 2.0];
    unsafe {
        for place in [&on_bar, &empty] {
            assert!(!ech_chart_touch(chart, 0, place.as_ptr(), 1, 1, 1, 0), "nothing can be dragged");
            ech_chart_touch(chart, 3, place.as_ptr(), 1, 1, 1, 0);
        }
        assert!(!ech_chart_pinch(chart, x, y, 1.2), "nothing zooms");
        assert!(!ech_chart_wheel(chart, x, y, 0.0, -3.0, false, 0), "nothing scrolls without roam");
    }

    // Hovering a bar shows the pointer cursor; the move is coalesced and delivered with the frame.
    unsafe { ech_chart_mouse_move(chart, x, y, 0, 0) };
    unsafe { ech_chart_frame(chart) };
    assert!(host.cursors.borrow().iter().any(|cursor| cursor == "pointer"), "{:?}", host.cursors.borrow());

    assert!(unsafe { ech_chart_contain_pixel(chart, json(r#"{"gridIndex": 0}"#), x, y) });
    assert!(!unsafe { ech_chart_contain_pixel(chart, json(r#"{"gridIndex": 0}"#), 2.0, 2.0) });

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_theme_is_registered_by_name() {
    let host = Host::default();
    unsafe {
        ech_set_platform(&host.platform());
        ech_register_theme(c("night").as_ptr(), json(r##"{"backgroundColor": "#123456"}"##));
    }
    let chart = host.create(Some("\"night\""));
    set_option(chart, BARS);
    host.run_frames(chart);
    assert!(!host.frames.borrow().is_empty());
    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_locale_is_registered_by_name_or_given() {
    let host = Host::default();
    let label = |locale: &str| {
        let chart = unsafe {
            ech_set_platform(&host.platform());
            ech_chart_create(&host.chart_host(), 400.0, 300.0, 1.0, EchValue::NONE, json(locale))
        };
        set_option(chart, r#"{"aria": {}, "series": [{"type": "pie", "data": [1]}]}"#);
        let label = Reader::default().read(unsafe { ech_chart_get_aria_label(chart) });
        unsafe { ech_chart_destroy(chart) };
        label.to_js_string()
    };
    let german = r#"{"series": {"typeNames": {"pie": "Tortendiagramm"}}}"#;
    assert!(label("\"De\"").contains("with type Pie chart"), "{}", label("\"De\""));
    unsafe { ech_register_locale(c("dE").as_ptr(), json(german)) };
    assert!(label("\"De\"").contains("with type Tortendiagramm"), "{}", label("\"De\""));
    assert!(label(german).contains("with type Tortendiagramm"), "{}", label(german));
}

/// The pixel of a region in the geo of the chart. `None` if there is no such region.
fn pixel_of_region(chart: *mut EchChart, name: &str) -> Option<[f64; 2]> {
    let pixel = converted(chart, r#"{"geoIndex": 0}"#, &format!("\"{name}\""));
    Some([pixel.at(0).as_f64()?, pixel.at(1).as_f64()?])
}

/// Presses and releases the mouse, and returns the names of the regions of the events `name` until now.
fn click(host: &Host, chart: *mut EchChart, [x, y]: [f64; 2]) -> Vec<String> {
    unsafe {
        ech_chart_mouse_move(chart, x, y, 0, 0);
        ech_chart_mouse_down(chart, x, y, 1, 0);
        ech_chart_mouse_up(chart, x, y, 1, 0, 1);
    }
    host.run_frames(chart);
    let events = host.events.borrow();
    events.iter().map(|(.., params)| params.get("name").to_js_string().to_string()).collect()
}

/// Two squares next to each other
const SQUARES: &str = r#"{"type": "FeatureCollection", "features": [
    {"type": "Feature", "properties": {"name": "west"},
        "geometry": {"type": "Polygon", "coordinates": [[[0, 0], [10, 0], [10, 10], [0, 10], [0, 0]]]}},
    {"type": "Feature", "properties": {"name": "east"},
        "geometry": {"type": "Polygon", "coordinates": [[[10, 0], [20, 0], [20, 10], [10, 10], [10, 0]]]}}
]}"#;

#[test]
fn a_map_of_geo_json_is_shown_by_a_geo_and_a_series() {
    let host = Host::default();
    let chart = host.create(None);
    unsafe {
        ech_register_map(c("squares").as_ptr(), json(SQUARES));
        ech_chart_on(chart, c("click").as_ptr(), EchValue::NONE, 1.0);
    }

    set_option(
        chart,
        r#"{
            "animation": false, "geo": {"map": "squares", "label": {"show": true}},
            "series": [{"type": "map", "geoIndex": 0, "data": [{"name": "west", "value": 3}]}]
        }"#,
    );
    host.run_frames(chart);

    let [west, east] = ["west", "east"].map(|name| pixel_of_region(chart, name).unwrap());
    assert!((west[0] + east[0] - 400.0).abs() < 1e-6 && west[0] < east[0], "in the middle: {west:?} {east:?}");
    assert!((west[1] - 150.0).abs() < 1e-6 && (east[1] - 150.0).abs() < 1e-6, "{west:?} {east:?}");
    assert_eq!(pixel_of_region(chart, "north"), None);
    assert_eq!(click(&host, chart, west), ["west"]);
    assert_eq!(click(&host, chart, east), ["west", "east"]);
    let (.., params) = host.events.borrow()[0].clone();
    assert!(params.get("seriesType").is("map") && params.get("value").as_f64() == Some(3.0), "{params:?}");

    // Another map with the same name is for the next option.
    unsafe { ech_register_map(c("squares").as_ptr(), json(&SQUARES.replace("east", "north"))) };
    set_option(chart, r#"{"geo": {"map": "squares"}}"#);
    host.run_frames(chart);
    assert_eq!(pixel_of_region(chart, "north"), Some(east));
    assert_eq!(pixel_of_region(chart, "east"), None);

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn the_projection_of_a_map_crosses_the_border() {
    let host = Host::default();
    // Twice as wide as the coordinates, and north is up.
    host.answers(|_, arguments| {
        let point = arguments.at(0);
        vec![point.at(0).to_number() * 2.0, -point.at(1).to_number()].into()
    });
    let chart = host.create(None);
    unsafe { ech_register_map(c("squares").as_ptr(), json(SQUARES)) };

    set_option(
        chart,
        r#"{"animation": false, "geo": {
            "map": "squares", "left": 0, "right": 0, "top": 0, "bottom": 0,
            "projection": {"project": {"$callback": 5}, "unproject": {"$callback": 6}}
        }}"#,
    );
    host.run_frames(chart);

    assert!(host.calls.borrow().iter().all(|(id, arguments)| *id == 5.0 && arguments.at(0).is_array()));
    // The map is four times as wide as high.
    assert_eq!(pixel_of_region(chart, "west"), Some([100.0, 150.0]));
    assert_eq!(pixel_of_region(chart, "east"), Some([300.0, 150.0]));

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_map_of_an_svg_is_shown_and_its_regions_are_clicked() {
    let host = Host::default();
    let chart = host.create(None);
    let svg = r#"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 200 100'><rect width='200' height='100' fill='#eee'/>
        <rect name='seat' x='20' y='20' width='40' height='40'/><circle name='door' cx='150' cy='50' r='20'/></svg>"#;
    let map = jsvalue::obj! { svg: svg };
    unsafe {
        ech_register_map(c("room").as_ptr(), json(&Value::from(map).to_json()));
        ech_chart_on(chart, c("geoselectchanged").as_ptr(), EchValue::NONE, 1.0);
    }

    set_option(
        chart,
        r#"{"animation": false, "geo": {
            "map": "room", "left": 0, "right": 0, "top": 50, "bottom": 50, "selectedMode": "single"
        }}"#,
    );
    host.run_frames(chart);

    assert_eq!(pixel_of_region(chart, "seat"), Some([80.0, 130.0]));
    assert_eq!(pixel_of_region(chart, "door"), Some([300.0, 150.0]));
    assert_eq!(click(&host, chart, [300.0, 150.0]), ["door"]);
    // Nothing is selected by the part without a name.
    assert_eq!(click(&host, chart, [200.0, 60.0]), ["door"]);

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_map_that_does_not_exist_is_logged() {
    let host = Host::default();
    let chart = host.create(None);
    unsafe { ech_register_map(c("broken").as_ptr(), json("{")) };
    assert_eq!(host.logs.borrow().len(), 1, "{:?}", host.logs.borrow());

    set_option(chart, r#"{"geo": {"map": "broken"}, "title": {"text": "still here"}}"#);
    host.run_frames(chart);
    assert!(host.logs.borrow().iter().any(|message| message.contains("broken")), "{:?}", host.logs.borrow());
    assert!(!host.frames.borrow().is_empty());

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn timers_go_out_and_come_back_and_a_panic_stays_inside() {
    let host = Host::default();
    unsafe { ech_set_platform(&host.platform()) };

    let fired = std::rc::Rc::new(Cell::new(false));
    let seen = fired.clone();
    let id = zrender::core::platform::setTimeout(move || seen.set(true), 250.0);
    assert_eq!(*host.timers.borrow(), vec![(id, 250.0)], "the timer went out to the host");
    ech_timer_fired(id);
    assert!(fired.get(), "the timer came back");

    let id = zrender::core::platform::setTimeout(|| unreachable!("cancelled"), 250.0);
    zrender::core::platform::clearTimeout(id);
    assert_eq!(*host.cancelled.borrow(), vec![id], "the host took the timer back");
    ech_timer_fired(id);

    // A panic inside the core is caught at the border and logged through the platform.
    let id = zrender::core::platform::setTimeout(|| panic!("boom"), 1.0);
    ech_timer_fired(id);
    assert!(
        host.logs.borrow().iter().any(|line| line.contains("panicked") && line.contains("boom")),
        "{:?}",
        host.logs.borrow()
    );

    assert!(!unsafe { ech_image_loaded(c("nobody-waits.png").as_ptr()) });
}

#[test]
fn images_arrive_later() {
    let host = Host::default();
    let chart = host.create(None);
    let points: Vec<String> = (0..50).map(|i| format!("[{i}, {i}]")).collect();
    let option = format!(
        r#"{{
            "animation": false,
            "graphic": [{{ "type": "image", "right": 10, "top": 0, "style": {{ "image": "logo.png" }} }}],
            "xAxis": {{ "axisLabel": {{ "formatter": "{{icon|}}", "rich": {{ "icon": {{
                "height": 10, "backgroundColor": {{ "image": "icon.png" }} }} }} }} }},
            "yAxis": {{ "show": false }}, "grid": {{ "containLabel": true }},
            "series": [{{ "type": "scatter", "symbol": "image://dot.png", "data": [{}] }}]
        }}"#,
        points.join(",")
    );
    unsafe { ech_chart_set_option(chart, json(&option), 0, std::ptr::null()) };
    host.run_frames(chart);
    let of = |op: u32| -> Vec<Vec<f32>> {
        let frame = host.frames.borrow().last().unwrap().clone();
        let found = instructions(&frame).into_iter().filter(|(this, _)| *this == op);
        found.map(|(_, arguments)| arguments.iter().map(|word| f32::from_bits(*word)).collect()).collect()
    };
    let images = || of(drawlist::format::op::DRAW_IMAGE);
    assert_eq!(images().len(), 0);
    let asked = host.asked.borrow().clone();
    assert!(asked["dot.png"] < 10, "all points have the same image: {asked:?}");

    let arrive = |src: &str, size: [f64; 2]| {
        host.images.borrow_mut().insert(src.to_string(), size);
        assert!(unsafe { ech_image_loaded(c(src).as_ptr()) });
        host.run_frames(chart);
        images()
    };
    assert_eq!(arrive("dot.png", [30.0, 30.0]).len(), 50);
    assert_eq!(arrive("logo.png", [40.0, 20.0]).len(), 51);
    // The logo has its place on the right now that its width is known.
    let translations = of(drawlist::format::op::TRANSFORM);
    assert!(translations.iter().any(|m| m[4] == 350.0), "{translations:?}");
    let labels = arrive("icon.png", [40.0, 20.0]);
    assert!(labels.len() > 53);
    assert!(labels.iter().any(|image| image[7] == 20.0), "an icon is as wide as its image");
    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_chart_waits_for_its_size() {
    let (host, reference) = (Host::default(), Host::default());
    let option = r#"{ "xAxis": { "data": ["a", "b"] }, "yAxis": {}, "series": [{ "type": "bar", "data": [3, 1] }] }"#;
    let expected = reference.create(None);
    set_option(expected, option);
    reference.run_frames(expected);

    let chart = unsafe {
        ech_set_platform(&host.platform());
        ech_chart_create(&host.chart_host(), 0.0, 0.0, 1.0, EchValue::NONE, EchValue::NONE)
    };
    set_option(chart, option);
    unsafe {
        ech_chart_dispatch_action(chart, json(r#"{"type": "legendUnSelect", "name": "nothing"}"#), false, false);
        ech_chart_set_visible(chart, false);
        ech_chart_set_visible(chart, true);
        ech_chart_frame(chart);
    }
    let read = |value: EchValue| host.reader.read(value);
    assert_eq!(read(unsafe { ech_chart_get_option(chart) }).get("series").at(0).get("type").as_str(), Some("bar"));
    assert!(!host.wants_frames.get());
    assert!(host.frames.borrow().is_empty());
    assert!(image_of(chart, "", false).is_empty());

    unsafe { ech_chart_resize(chart, 400.0, 300.0, 1.0, EchValue::NONE) };
    let frames = host.run_frames(chart);
    assert!(frames > 20, "the bars grow: {frames}");
    assert_eq!(image_of(chart, "", false), image_of(expected, "", false));
    // The next size comes at once.
    unsafe { ech_chart_resize(chart, 300.0, 300.0, 1.0, EchValue::NONE) };
    assert!(host.run_frames(chart) < 20);
    unsafe {
        ech_chart_destroy(chart);
        ech_chart_destroy(expected);
        // Without ever having a size
        let chart = ech_chart_create(&host.chart_host(), 0.0, 0.0, 1.0, EchValue::NONE, EchValue::NONE);
        set_option(chart, option);
        ech_chart_destroy(chart);
    }
    assert_eq!(*host.logs.borrow(), [""; 0]);
}
