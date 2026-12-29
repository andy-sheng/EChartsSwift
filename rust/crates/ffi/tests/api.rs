//! The C interface, exercised through the C ABI: a test host made of extern "C" functions.

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void, CStr, CString};

use echarts_ffi::{
    ech_chart_append_data, ech_chart_append_numbers, ech_chart_contain_pixel, ech_chart_convert_to_pixel, ech_chart_create, ech_chart_destroy, ech_chart_frame,
    ech_chart_get_aria_label, ech_chart_get_option, ech_chart_mouse_down, ech_chart_mouse_move, ech_chart_mouse_up,
    ech_chart_off, ech_chart_on, ech_chart_resize, ech_chart_set_option, ech_chart_touch, ech_chart_wheel,
    ech_image_loaded, ech_register_locale, ech_register_map, ech_register_theme, ech_register_transform, ech_return_string,
    ech_set_platform, ech_string_free, ech_timer_fired, EchChart, EchChartHost, EchPlatform,
};
use jsvalue::Value;

#[derive(Default)]
struct Host {
    time: Cell<f64>,
    frames: RefCell<Vec<Vec<u32>>>,
    wants_frames: Cell<bool>,
    cursors: RefCell<Vec<String>>,
    events: RefCell<Vec<(f64, String, String)>>,
    logs: RefCell<Vec<String>>,
    calls: RefCell<Vec<(f64, String)>>,
    call_result: RefCell<Option<CString>>,
    /// The result of a call from its arguments, instead of `call_result`
    answer: RefCell<Option<fn(&Value) -> Value>>,
    timers: RefCell<Vec<(f64, f64)>>,
    cancelled: RefCell<Vec<f64>>,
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

unsafe extern "C" fn image_size(_ctx: *mut c_void, _src: *const c_char, _size: *mut f64) -> bool {
    false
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

unsafe extern "C" fn call(ctx: *mut c_void, id: f64, arguments_json: *const c_char, result: *mut c_void) {
    let host = host_of(ctx);
    let arguments = string_of(arguments_json);
    if let Some(answer) = *host.answer.borrow() {
        let returned = c(&answer(&jsvalue::parse(&arguments).unwrap()).to_json());
        unsafe { ech_return_string(result, returned.as_ptr()) };
    }
    host.calls.borrow_mut().push((id, arguments));
    if let Some(returned) = &*host.call_result.borrow() {
        unsafe { ech_return_string(result, returned.as_ptr()) };
    }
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

unsafe extern "C" fn event(ctx: *mut c_void, id: f64, name: *const c_char, params_json: *const c_char) {
    host_of(ctx).events.borrow_mut().push((id, string_of(name), string_of(params_json)));
}

impl Host {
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
        }
    }

    fn chart_host(&self) -> EchChartHost {
        EchChartHost {
            ctx: self.ctx(),
            present: Some(present),
            wants_frames: Some(wants_frames),
            set_cursor: Some(set_cursor),
            event: Some(event),
        }
    }

    fn create(&self, theme: Option<&CString>) -> *mut EchChart {
        unsafe {
            ech_set_platform(&self.platform());
            let theme = theme.map_or(std::ptr::null(), |theme| theme.as_ptr());
            ech_chart_create(&self.chart_host(), 400.0, 300.0, 1.0, theme, std::ptr::null())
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
    unsafe { ech_chart_set_option(chart, c(option).as_ptr(), 0, std::ptr::null()) };
}

/// The pixel of a data value, through the border.
fn pixel_of(chart: *mut EchChart, value: &str) -> [f64; 2] {
    let json = unsafe { ech_chart_convert_to_pixel(chart, c(r#"{"seriesIndex": 0}"#).as_ptr(), c(value).as_ptr()) };
    assert!(!json.is_null());
    let parsed = jsvalue::parse(&string_of(json)).unwrap();
    unsafe { ech_string_free(json) };
    [parsed.at(0).as_f64().unwrap(), parsed.at(1).as_f64().unwrap()]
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
    unsafe { ech_chart_resize(chart, 500.0, 400.0, 2.0) };
    host.run_frames(chart);
    assert!(host.frames.borrow().len() > frames, "the resize painted a new frame");

    let option = unsafe { ech_chart_get_option(chart) };
    assert!(string_of(option).contains("\"bar\""), "getOption returns the option as JSON");
    unsafe { ech_string_free(option) };

    assert!(unsafe { ech_chart_get_aria_label(chart) }.is_null(), "no description without `aria`");
    set_option(chart, r#"{"aria": {"enabled": true}, "title": {"text": "Sales"}}"#);
    host.run_frames(chart);
    let label = unsafe { ech_chart_get_aria_label(chart) };
    assert!(string_of(label).contains("Sales"), "the description of `aria`");
    unsafe { ech_string_free(label) };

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
    let data = |series: usize| {
        let option = unsafe { ech_chart_get_option(chart) };
        let parsed = jsvalue::parse(&string_of(option)).unwrap();
        unsafe { ech_string_free(option) };
        parsed.get("series").at(series).get("data").to_json()
    };
    assert_eq!((data(0), data(1)), ("[[1,1]]".into(), "[2,2,null,3]".into()));

    unsafe { ech_chart_append_data(chart, 0, c(r#"[{"value": [4, 4], "name": "a"}, [5, 5]]"#).as_ptr()) };
    assert!(host.wants_frames.get(), "appendData starts the clock");
    host.run_frames(chart);
    assert_eq!(data(0), r#"[[1,1],{"value":[4,4],"name":"a"},[5,5]]"#);

    let numbers = [6.0, 6.0, 7.0, 7.0];
    unsafe { ech_chart_append_numbers(chart, 1, numbers.as_ptr(), numbers.len()) };
    host.run_frames(chart);
    assert_eq!(host.frames.borrow().len(), frames + 2, "each of them is painted");

    unsafe { ech_chart_on(chart, c("click").as_ptr(), std::ptr::null(), 1.0) };
    click(&host, chart, pixel_of(chart, "[4, 4]"));
    click(&host, chart, pixel_of(chart, "[7, 7]"));
    let clicked: Vec<_> = (host.events.borrow().iter())
        .map(|(.., params)| jsvalue::parse(params).unwrap())
        .map(|params| (params.get("seriesIndex").to_number(), params.get("dataIndex").to_number()))
        .collect();
    assert_eq!(clicked, [(0.0, 1.0), (1.0, 3.0)]);

    // Nothing of these stops the chart.
    unsafe {
        ech_chart_append_data(chart, 7, c("[1]").as_ptr());
        ech_chart_append_data(chart, 0, c("[1").as_ptr());
        ech_chart_append_data(chart, 0, std::ptr::null());
        ech_chart_append_numbers(chart, 0, std::ptr::null(), 0);
        ech_chart_append_data(std::ptr::null_mut(), 0, c("[1]").as_ptr());
    }
    host.run_frames(chart);
    assert!(!host.logs.borrow().iter().any(|log| log.contains("panicked")), "{:?}", host.logs.borrow());
    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_callback_in_the_option_crosses_the_border_both_ways() {
    let host = Host::default();
    *host.call_result.borrow_mut() = Some(c("\"L\""));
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
    assert!(arguments.starts_with("[\"a\""), "the category and its index went over as JSON: {arguments}");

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
    let arguments = jsvalue::parse(arguments).unwrap();
    let (event, element) = (arguments.at(0), arguments.at(1));
    assert!(event.get("type").is("mousemove") && event.get("offsetX").as_f64() == Some(25.0));
    assert!(event.get("target").get("name").is("button") && element.get("id").is("r"));
    assert_eq!((element.get("x").as_f64(), element.get("shape").get("width").as_f64()), (Some(20.0), Some(50.0)));

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_transform_of_the_host_gets_the_rows_and_returns_others() {
    let host = Host::default();
    let rows = r#"{"dimensions": ["name", "sum"], "data": [["x", 5], ["y", 7], ["z", 9]]}"#;
    *host.call_result.borrow_mut() = Some(c(rows));
    let chart = host.create(None);
    unsafe { ech_register_transform(c("my:sum").as_ptr(), 11.0) };

    set_option(
        chart,
        r#"{
            "animation": false, "xAxis": {"type": "category"}, "yAxis": {},
            "dataset": [
                {"source": [["name", "a"], ["x", 1]]},
                {"transform": {"type": "my:sum", "config": {"by": "name"}}}
            ],
            "series": [{"type": "bar", "datasetIndex": 1}]
        }"#,
    );
    host.run_frames(chart);

    let calls = host.calls.borrow();
    let source = r#"{"sourceFormat":"arrayRows","startIndex":1,"data":[["name","a"],["x",1]],"dimensions":"#;
    let (id, arguments) = &calls[0];
    assert_eq!((*id, calls.len()), (11.0, 1));
    assert!(arguments.starts_with(&format!(r#"[{{"upstreamList":[{source}"#)), "{arguments}");
    assert!(arguments.ends_with(r#""config":{"by":"name"}}]"#), "{arguments}");
    drop(calls);
    let [_, high] = pixel_of(chart, r#"["z", 9]"#);
    assert!((0.0..200.0).contains(&high), "the axis covers the result of the transform");

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn events_are_subscribed_and_unsubscribed() {
    let host = Host::default();
    let chart = host.create(None);
    set_option(chart, BARS);
    host.run_frames(chart);

    unsafe { ech_chart_on(chart, c("click").as_ptr(), std::ptr::null(), 42.0) };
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
        assert!(params.contains("\"seriesIndex\""), "the params are JSON: {params}");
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
fn input_reports_whether_the_chart_used_it() {
    let host = Host::default();
    let chart = host.create(None);
    set_option(chart, BARS);
    host.run_frames(chart);

    let [x, y] = pixel_of(chart, "[0, 1.5]");
    let on_bar = [1.0, x, y];
    let empty = [1.0, 398.0, 2.0];
    unsafe {
        assert!(ech_chart_touch(chart, 0, on_bar.as_ptr(), 1, 1, 1, 0), "a touch on a bar is used");
        ech_chart_touch(chart, 2, on_bar.as_ptr(), 1, 1, 1, 0);
        assert!(!ech_chart_touch(chart, 0, empty.as_ptr(), 1, 1, 1, 0), "a touch on empty space is not");
        ech_chart_touch(chart, 3, empty.as_ptr(), 1, 1, 1, 0);
        assert!(!ech_chart_wheel(chart, x, y, 0.0, -3.0, false, 0), "nothing scrolls without roam");
    }

    // Hovering a bar shows the pointer cursor; the move is coalesced and delivered with the frame.
    unsafe { ech_chart_mouse_move(chart, x, y, 0, 0) };
    unsafe { ech_chart_frame(chart) };
    assert!(host.cursors.borrow().iter().any(|cursor| cursor == "pointer"), "{:?}", host.cursors.borrow());

    assert!(unsafe { ech_chart_contain_pixel(chart, c(r#"{"gridIndex": 0}"#).as_ptr(), x, y) });
    assert!(!unsafe { ech_chart_contain_pixel(chart, c(r#"{"gridIndex": 0}"#).as_ptr(), 2.0, 2.0) });

    unsafe { ech_chart_destroy(chart) };
}

#[test]
fn a_theme_is_registered_by_name() {
    let host = Host::default();
    unsafe {
        ech_set_platform(&host.platform());
        ech_register_theme(c("night").as_ptr(), c(r##"{"backgroundColor": "#123456"}"##).as_ptr());
    }
    let chart = host.create(Some(&c("night")));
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
            ech_chart_create(&host.chart_host(), 400.0, 300.0, 1.0, std::ptr::null(), c(locale).as_ptr())
        };
        set_option(chart, r#"{"aria": {}, "series": [{"type": "pie", "data": [1]}]}"#);
        let label = unsafe { ech_chart_get_aria_label(chart) };
        let text = string_of(label);
        unsafe {
            ech_string_free(label);
            ech_chart_destroy(chart);
        }
        text
    };
    let german = r#"{"series": {"typeNames": {"pie": "Tortendiagramm"}}}"#;
    assert!(label("De").contains("with type Pie chart"), "{}", label("De"));
    unsafe { ech_register_locale(c("dE").as_ptr(), c(german).as_ptr()) };
    assert!(label("De").contains("with type Tortendiagramm"), "{}", label("De"));
    assert!(label(german).contains("with type Tortendiagramm"), "{}", label(german));
}

/// The pixel of a region in the geo of the chart. `None` if there is no such region.
fn pixel_of_region(chart: *mut EchChart, name: &str) -> Option<[f64; 2]> {
    let name = format!("\"{name}\"");
    let json = unsafe { ech_chart_convert_to_pixel(chart, c(r#"{"geoIndex": 0}"#).as_ptr(), c(&name).as_ptr()) };
    let pixel = jsvalue::parse(&string_of(json)).ok()?;
    unsafe { ech_string_free(json) };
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
    events.iter().map(|(.., params)| jsvalue::parse(params).unwrap().get("name").to_js_string().to_string()).collect()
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
        ech_register_map(c("squares").as_ptr(), c(SQUARES).as_ptr());
        ech_chart_on(chart, c("click").as_ptr(), std::ptr::null(), 1.0);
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
    assert!(params.contains(r#""seriesType":"map""#) && params.contains(r#""value":3"#), "{params}");

    // Another map with the same name is for the next option.
    unsafe { ech_register_map(c("squares").as_ptr(), c(&SQUARES.replace("east", "north")).as_ptr()) };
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
    *host.answer.borrow_mut() = Some(|arguments| {
        let point = arguments.at(0);
        vec![point.at(0).to_number() * 2.0, -point.at(1).to_number()].into()
    });
    let chart = host.create(None);
    unsafe { ech_register_map(c("squares").as_ptr(), c(SQUARES).as_ptr()) };

    set_option(
        chart,
        r#"{"animation": false, "geo": {
            "map": "squares", "left": 0, "right": 0, "top": 0, "bottom": 0,
            "projection": {"project": {"$callback": 5}, "unproject": {"$callback": 6}}
        }}"#,
    );
    host.run_frames(chart);

    assert!(host.calls.borrow().iter().all(|(id, arguments)| *id == 5.0 && arguments.starts_with("[[")));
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
        ech_register_map(c("room").as_ptr(), c(&Value::from(map).to_json()).as_ptr());
        ech_chart_on(chart, c("geoselectchanged").as_ptr(), std::ptr::null(), 1.0);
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
    unsafe { ech_register_map(c("broken").as_ptr(), c("{").as_ptr()) };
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
