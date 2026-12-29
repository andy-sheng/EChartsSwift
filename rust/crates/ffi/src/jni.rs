//! The JNI face of the C interface, for Android. Hand-written, not a translation.
//!
//! The Kotlin side is `io.github.andy_sheng.echarts.Native`: one `external fun` per `ech_*` function, a
//! `Platform` interface for `ech_platform` and a `ChartHost` interface for `ech_chart_host`. A frame
//! goes over as one direct `ByteBuffer` around the words of the core — no copy; it is valid only during
//! `present`. Everything stays on the thread that created the chart, normally the main looper.

use std::ffi::{c_char, c_void, CStr, CString};

use jni::objects::{GlobalRef, JClass, JDoubleArray, JObject, JString, JValue};
use jni::sys::{jboolean, jdouble, jint, jlong, jstring};
use jni::{JNIEnv, JavaVM};

use crate::chart::{
    ech_chart_append_data, ech_chart_append_numbers, ech_chart_contain_pixel, ech_chart_convert_from_pixel, ech_chart_convert_to_pixel, ech_chart_create,
    ech_chart_destroy, ech_chart_dispatch_action, ech_chart_frame, ech_chart_get_aria_label,
    ech_chart_get_option, ech_chart_hide_loading,
    ech_chart_mouse_down, ech_chart_mouse_exit, ech_chart_mouse_move, ech_chart_mouse_up, ech_chart_off,
    ech_chart_on, ech_chart_pinch, ech_chart_resize, ech_chart_set_group, ech_chart_set_host_recognizes_pinches,
    ech_chart_set_option, ech_chart_set_theme, ech_chart_set_visible, ech_chart_show_loading, ech_chart_touch,
    ech_chart_wheel, ech_connect, ech_disconnect, ech_register_locale, ech_register_map, ech_register_theme,
    ech_register_transform, EchChart, EchChartHost,
};
use crate::platform::{ech_image_loaded, ech_return_string, ech_set_platform, ech_timer_fired, EchPlatform};
use crate::{c_str, guarded};

/// The `ctx` behind the C function pointers: one Java object and the VM to reach it.
struct JavaHost {
    vm: JavaVM,
    obj: GlobalRef,
}

/// Runs `f` with the env of the current thread and the object, in its own local frame so that the
/// references of a trampoline that is called thousands of times inside one native call do not pile up.
/// A Java exception is logged and swallowed: a callback must not break the core mid-update.
fn with_env<T>(
    ctx: *mut c_void, default: T, f: impl for<'a> FnOnce(&mut JNIEnv<'a>, &JObject<'a>) -> jni::errors::Result<T>,
) -> T {
    // SAFETY: `ctx` is the `JavaHost` this module leaked for the struct that carries the trampoline.
    let host = unsafe { &*ctx.cast::<JavaHost>() };
    let Ok(mut env) = host.vm.get_env() else { return default };
    let result = env.with_local_frame(16, |env| f(env, host.obj.as_obj()));
    match result {
        Ok(value) => value,
        Err(_) => {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
            default
        }
    }
}

fn java_string<'a>(env: &mut JNIEnv<'a>, text: &str) -> jni::errors::Result<JObject<'a>> {
    Ok(env.new_string(text)?.into())
}

unsafe fn java_c_string<'a>(env: &mut JNIEnv<'a>, text: *const c_char) -> jni::errors::Result<JObject<'a>> {
    if text.is_null() {
        return Ok(JObject::null());
    }
    java_string(env, &unsafe { CStr::from_ptr(text) }.to_string_lossy())
}

/// A `CString` of a Java string, or `None` for null, to pass on to the C interface.
fn c_string(env: &mut JNIEnv, text: &JString) -> Option<CString> {
    if text.is_null() {
        return None;
    }
    let text: String = env.get_string(text).ok()?.into();
    Some(c_str(&text))
}

fn ptr_of(text: &Option<CString>) -> *const c_char {
    text.as_ref().map_or(std::ptr::null(), |text| text.as_ptr())
}

/// A Java string of a malloc'd result of the C interface, which is freed here.
fn return_string(env: &mut JNIEnv, text: *mut c_char) -> jstring {
    if text.is_null() {
        return std::ptr::null_mut();
    }
    let result = env.new_string(unsafe { CStr::from_ptr(text) }.to_string_lossy()).map_or(
        std::ptr::null_mut(),
        |string| string.into_raw(),
    );
    unsafe { crate::ech_string_free(text) };
    result
}

// ------------------------------------------------------------------ Platform trampolines

unsafe extern "C" fn measure_text(ctx: *mut c_void, text: *const u16, length: isize, font: *const c_char) -> f64 {
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length as usize) });
    with_env(ctx, 0.0, |env, obj| {
        let text = java_string(env, &text)?;
        let font = unsafe { java_c_string(env, font) }?;
        env.call_method(
            obj,
            "measureText",
            "(Ljava/lang/String;Ljava/lang/String;)D",
            &[JValue::Object(&text), JValue::Object(&font)],
        )?
        .d()
    })
}

unsafe extern "C" fn image_size(ctx: *mut c_void, src: *const c_char, size: *mut f64) -> bool {
    with_env(ctx, false, |env, obj| {
        let src = unsafe { java_c_string(env, src) }?;
        let result =
            env.call_method(obj, "imageSize", "(Ljava/lang/String;)[D", &[JValue::Object(&src)])?.l()?;
        if result.is_null() {
            return Ok(false);
        }
        let array = JDoubleArray::from(result);
        let mut both = [0.0; 2];
        env.get_double_array_region(&array, 0, &mut both)?;
        unsafe { std::ptr::copy_nonoverlapping(both.as_ptr(), size, 2) };
        Ok(true)
    })
}

unsafe extern "C" fn log_message(ctx: *mut c_void, message: *const c_char) {
    with_env(ctx, (), |env, obj| {
        let message = unsafe { java_c_string(env, message) }?;
        env.call_method(obj, "log", "(Ljava/lang/String;)V", &[JValue::Object(&message)])?.v()
    })
}

unsafe extern "C" fn open_link(ctx: *mut c_void, link: *const c_char, target: *const c_char) {
    with_env(ctx, (), |env, obj| {
        let link = unsafe { java_c_string(env, link) }?;
        let target = unsafe { java_c_string(env, target) }?;
        env.call_method(
            obj,
            "openLink",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&link), JValue::Object(&target)],
        )?
        .v()
    })
}

unsafe extern "C" fn schedule_timer(ctx: *mut c_void, id: f64, delay: f64) {
    with_env(ctx, (), |env, obj| {
        env.call_method(obj, "scheduleTimer", "(DD)V", &[JValue::Double(id), JValue::Double(delay)])?.v()
    })
}

unsafe extern "C" fn cancel_timer(ctx: *mut c_void, id: f64) {
    with_env(ctx, (), |env, obj| env.call_method(obj, "cancelTimer", "(D)V", &[JValue::Double(id)])?.v())
}

unsafe extern "C" fn call(ctx: *mut c_void, id: f64, arguments_json: *const c_char, result: *mut c_void) {
    let returned = with_env(ctx, None, |env, obj| {
        let arguments = unsafe { java_c_string(env, arguments_json) }?;
        let value = env
            .call_method(
                obj,
                "call",
                "(DLjava/lang/String;)Ljava/lang/String;",
                &[JValue::Double(id), JValue::Object(&arguments)],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        let value: String = env.get_string(&JString::from(value))?.into();
        Ok(Some(value))
    });
    if let Some(json) = returned {
        let json = c_str(&json);
        unsafe { ech_return_string(result, json.as_ptr()) };
    }
}

// ------------------------------------------------------------------ Chart host trampolines

unsafe extern "C" fn present(ctx: *mut c_void, words: *const u32, count: usize) {
    with_env(ctx, (), |env, obj| {
        // SAFETY: the buffer wraps the words only for this call; the Kotlin reader does not keep or
        // write it. A direct buffer is the one JNI handover without a copy.
        let buffer = unsafe { env.new_direct_byte_buffer(words.cast_mut().cast::<u8>(), count * 4) }?;
        env.call_method(obj, "present", "(Ljava/nio/ByteBuffer;)V", &[JValue::Object(&buffer)])?.v()
    })
}

unsafe extern "C" fn wants_frames(ctx: *mut c_void, wanted: bool) {
    with_env(ctx, (), |env, obj| {
        env.call_method(obj, "wantsFrames", "(Z)V", &[JValue::Bool(wanted as u8)])?.v()
    })
}

unsafe extern "C" fn set_cursor(ctx: *mut c_void, cursor: *const c_char) {
    with_env(ctx, (), |env, obj| {
        let cursor = unsafe { java_c_string(env, cursor) }?;
        env.call_method(obj, "setCursor", "(Ljava/lang/String;)V", &[JValue::Object(&cursor)])?.v()
    })
}

unsafe extern "C" fn event(ctx: *mut c_void, id: f64, name: *const c_char, params_json: *const c_char) {
    with_env(ctx, (), |env, obj| {
        let name = unsafe { java_c_string(env, name) }?;
        let params = unsafe { java_c_string(env, params_json) }?;
        env.call_method(
            obj,
            "onEvent",
            "(DLjava/lang/String;Ljava/lang/String;)V",
            &[JValue::Double(id), JValue::Object(&name), JValue::Object(&params)],
        )?
        .v()
    })
}

// ------------------------------------------------------------------ io.github.andy_sheng.echarts.Native

fn leak_host(env: &mut JNIEnv, obj: &JObject) -> Option<*mut c_void> {
    let vm = env.get_java_vm().ok()?;
    let obj = env.new_global_ref(obj).ok()?;
    Some(Box::into_raw(Box::new(JavaHost { vm, obj })).cast())
}

/// `Native.setPlatform(platform: Platform?)`. Call it once per thread, before the first chart; null
/// restores the defaults. The platform object lives as long as the thread.
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_setPlatform(
    mut env: JNIEnv, _class: JClass, platform: JObject,
) {
    guarded((), || {
        if platform.is_null() {
            unsafe { ech_set_platform(std::ptr::null()) };
            return;
        }
        let Some(ctx) = leak_host(&mut env, &platform) else { return };
        let host = EchPlatform {
            ctx,
            get_time: None,
            measure_text: Some(measure_text),
            image_size: Some(image_size),
            log_message: Some(log_message),
            open_link: Some(open_link),
            schedule_timer: Some(schedule_timer),
            cancel_timer: Some(cancel_timer),
            call: Some(call),
        };
        unsafe { ech_set_platform(&host) };
    })
}

thread_local! {
    /// The `JavaHost` behind each chart, freed on destroy.
    static chartHosts: std::cell::RefCell<std::collections::HashMap<jlong, *mut c_void>> =
        std::cell::RefCell::default();
}

/// `Native.create(host: ChartHost, width, height, scale, theme: String?, locale: String?): Long`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_create(
    mut env: JNIEnv, _class: JClass, host: JObject, width: jdouble, height: jdouble, scale: jdouble, theme: JString,
    locale: JString,
) -> jlong {
    guarded(0, || {
        let Some(ctx) = leak_host(&mut env, &host) else { return 0 };
        let host = EchChartHost {
            ctx,
            present: Some(present),
            wants_frames: Some(wants_frames),
            set_cursor: Some(set_cursor),
            event: Some(event),
        };
        let theme = c_string(&mut env, &theme);
        let locale = c_string(&mut env, &locale);
        let chart = unsafe { ech_chart_create(&host, width, height, scale, ptr_of(&theme), ptr_of(&locale)) };
        if chart.is_null() {
            drop(unsafe { Box::from_raw(ctx.cast::<JavaHost>()) });
            return 0;
        }
        let chart = chart as jlong;
        chartHosts.with_borrow_mut(|hosts| hosts.insert(chart, ctx));
        chart
    })
}

/// `Native.destroy(chart: Long)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_destroy(_env: JNIEnv, _class: JClass, chart: jlong) {
    guarded((), || {
        unsafe { ech_chart_destroy(chart as *mut EchChart) };
        if let Some(ctx) = chartHosts.with_borrow_mut(|hosts| hosts.remove(&chart)) {
            drop(unsafe { Box::from_raw(ctx.cast::<JavaHost>()) });
        }
    })
}

/// `Native.setOption(chart: Long, json: String, flags: Int, replaceMerge: String?)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_setOption(
    mut env: JNIEnv, _class: JClass, chart: jlong, json: JString, flags: jint, replace_merge: JString,
) {
    guarded((), || {
        let json = c_string(&mut env, &json);
        let replace_merge = c_string(&mut env, &replace_merge);
        unsafe { ech_chart_set_option(chart as *mut EchChart, ptr_of(&json), flags as u32, ptr_of(&replace_merge)) };
    })
}

/// `Native.getAriaLabel(chart: Long): String?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_getAriaLabel(
    mut env: JNIEnv, _class: JClass, chart: jlong,
) -> jstring {
    guarded(std::ptr::null_mut(), || {
        let label = unsafe { ech_chart_get_aria_label(chart as *mut EchChart) };
        return_string(&mut env, label)
    })
}

/// `Native.getOption(chart: Long): String?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_getOption(
    mut env: JNIEnv, _class: JClass, chart: jlong,
) -> jstring {
    guarded(std::ptr::null_mut(), || {
        let option = unsafe { ech_chart_get_option(chart as *mut EchChart) };
        return_string(&mut env, option)
    })
}

/// `Native.resize(chart: Long, width: Double, height: Double, scale: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_resize(
    _env: JNIEnv, _class: JClass, chart: jlong, width: jdouble, height: jdouble, scale: jdouble,
) {
    unsafe { ech_chart_resize(chart as *mut EchChart, width, height, scale) }
}

/// `Native.frame(chart: Long)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_frame(_env: JNIEnv, _class: JClass, chart: jlong) {
    unsafe { ech_chart_frame(chart as *mut EchChart) }
}

/// `Native.setVisible(chart: Long, visible: Boolean)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_setVisible(
    _env: JNIEnv, _class: JClass, chart: jlong, visible: jboolean,
) {
    unsafe { ech_chart_set_visible(chart as *mut EchChart, visible != 0) }
}

/// `Native.appendData(chart: Long, seriesIndex: Int, dataJson: String)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_appendData(
    mut env: JNIEnv, _class: JClass, chart: jlong, series_index: jint, data_json: JString,
) {
    guarded((), || {
        let data = c_string(&mut env, &data_json);
        unsafe { ech_chart_append_data(chart as *mut EchChart, series_index as u32, ptr_of(&data)) };
    })
}

/// `Native.appendNumbers(chart: Long, seriesIndex: Int, numbers: DoubleArray)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_appendNumbers(
    env: JNIEnv, _class: JClass, chart: jlong, series_index: jint, numbers: JDoubleArray,
) {
    guarded((), || {
        let Ok(length) = env.get_array_length(&numbers) else { return };
        let mut values = vec![0.0; length as usize];
        if env.get_double_array_region(&numbers, 0, &mut values).is_err() {
            return;
        }
        unsafe {
            ech_chart_append_numbers(chart as *mut EchChart, series_index as u32, values.as_ptr(), values.len())
        };
    })
}

/// `Native.dispatchAction(chart: Long, json: String, silent: Boolean, flush: Boolean)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_dispatchAction(
    mut env: JNIEnv, _class: JClass, chart: jlong, json: JString, silent: jboolean, flush: jboolean,
) {
    guarded((), || {
        let json = c_string(&mut env, &json);
        unsafe { ech_chart_dispatch_action(chart as *mut EchChart, ptr_of(&json), silent != 0, flush != 0) };
    })
}

/// `Native.on(chart: Long, name: String, queryJson: String?, id: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_on(
    mut env: JNIEnv, _class: JClass, chart: jlong, name: JString, query_json: JString, id: jdouble,
) {
    guarded((), || {
        let name = c_string(&mut env, &name);
        let query = c_string(&mut env, &query_json);
        unsafe { ech_chart_on(chart as *mut EchChart, ptr_of(&name), ptr_of(&query), id) };
    })
}

/// `Native.off(chart: Long, name: String?, id: Double)` — a negative id means every handler of the name.
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_off(
    mut env: JNIEnv, _class: JClass, chart: jlong, name: JString, id: jdouble,
) {
    guarded((), || {
        let name = c_string(&mut env, &name);
        unsafe { ech_chart_off(chart as *mut EchChart, ptr_of(&name), id) };
    })
}

/// `Native.mouseMove(chart: Long, x: Double, y: Double, which: Int, modifiers: Int)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_mouseMove(
    _env: JNIEnv, _class: JClass, chart: jlong, x: jdouble, y: jdouble, which: jint, modifiers: jint,
) {
    unsafe { ech_chart_mouse_move(chart as *mut EchChart, x, y, which as u32, modifiers as u32) }
}

/// `Native.mouseDown(chart: Long, x: Double, y: Double, which: Int, modifiers: Int): Boolean`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_mouseDown(
    _env: JNIEnv, _class: JClass, chart: jlong, x: jdouble, y: jdouble, which: jint, modifiers: jint,
) -> jboolean {
    unsafe { ech_chart_mouse_down(chart as *mut EchChart, x, y, which as u32, modifiers as u32) as jboolean }
}

/// `Native.mouseUp(chart: Long, x: Double, y: Double, which: Int, modifiers: Int, clickCount: Int)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_mouseUp(
    _env: JNIEnv, _class: JClass, chart: jlong, x: jdouble, y: jdouble, which: jint, modifiers: jint,
    click_count: jint,
) {
    unsafe { ech_chart_mouse_up(chart as *mut EchChart, x, y, which as u32, modifiers as u32, click_count as u32) }
}

/// `Native.mouseExit(chart: Long, x: Double, y: Double, buttonHeld: Boolean)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_mouseExit(
    _env: JNIEnv, _class: JClass, chart: jlong, x: jdouble, y: jdouble, button_held: jboolean,
) {
    unsafe { ech_chart_mouse_exit(chart as *mut EchChart, x, y, button_held != 0) }
}

/// `Native.wheel(chart: Long, x, y, dx, dy: Double, precise: Boolean, modifiers: Int): Boolean`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_wheel(
    _env: JNIEnv, _class: JClass, chart: jlong, x: jdouble, y: jdouble, dx: jdouble, dy: jdouble,
    precise: jboolean, modifiers: jint,
) -> jboolean {
    unsafe { ech_chart_wheel(chart as *mut EchChart, x, y, dx, dy, precise != 0, modifiers as u32) as jboolean }
}

/// `Native.pinch(chart: Long, x: Double, y: Double, scale: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_pinch(
    _env: JNIEnv, _class: JClass, chart: jlong, x: jdouble, y: jdouble, scale: jdouble,
) {
    unsafe { ech_chart_pinch(chart as *mut EchChart, x, y, scale) }
}

/// `Native.setHostRecognizesPinches(chart: Long, hostDoes: Boolean)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_setHostRecognizesPinches(
    _env: JNIEnv, _class: JClass, chart: jlong, host_does: jboolean,
) {
    unsafe { ech_chart_set_host_recognizes_pinches(chart as *mut EchChart, host_does != 0) }
}

/// `Native.touch(chart: Long, phase: Int, touches: DoubleArray, clickCount: Int, which: Int,
/// modifiers: Int): Boolean` — `touches` holds `id, x, y` triples of the changed touches.
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_touch(
    env: JNIEnv, _class: JClass, chart: jlong, phase: jint, touches: JDoubleArray, click_count: jint,
    which: jint, modifiers: jint,
) -> jboolean {
    guarded(0, || {
        let Ok(length) = env.get_array_length(&touches) else { return 0 };
        let mut values = vec![0.0; length as usize];
        if env.get_double_array_region(&touches, 0, &mut values).is_err() {
            return 0;
        }
        unsafe {
            ech_chart_touch(
                chart as *mut EchChart,
                phase as u32,
                values.as_ptr(),
                values.len() / 3,
                click_count as u32,
                which as u32,
                modifiers as u32,
            ) as jboolean
        }
    })
}

/// `Native.convertToPixel(chart: Long, finderJson: String, valueJson: String): String?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_convertToPixel(
    mut env: JNIEnv, _class: JClass, chart: jlong, finder_json: JString, value_json: JString,
) -> jstring {
    guarded(std::ptr::null_mut(), || {
        let finder = c_string(&mut env, &finder_json);
        let value = c_string(&mut env, &value_json);
        let result = unsafe { ech_chart_convert_to_pixel(chart as *mut EchChart, ptr_of(&finder), ptr_of(&value)) };
        return_string(&mut env, result)
    })
}

/// `Native.convertFromPixel(chart: Long, finderJson: String, valueJson: String): String?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_convertFromPixel(
    mut env: JNIEnv, _class: JClass, chart: jlong, finder_json: JString, value_json: JString,
) -> jstring {
    guarded(std::ptr::null_mut(), || {
        let finder = c_string(&mut env, &finder_json);
        let value = c_string(&mut env, &value_json);
        let result =
            unsafe { ech_chart_convert_from_pixel(chart as *mut EchChart, ptr_of(&finder), ptr_of(&value)) };
        return_string(&mut env, result)
    })
}

/// `Native.containPixel(chart: Long, finderJson: String, x: Double, y: Double): Boolean`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_containPixel(
    mut env: JNIEnv, _class: JClass, chart: jlong, finder_json: JString, x: jdouble, y: jdouble,
) -> jboolean {
    guarded(0, || {
        let finder = c_string(&mut env, &finder_json);
        unsafe { ech_chart_contain_pixel(chart as *mut EchChart, ptr_of(&finder), x, y) as jboolean }
    })
}

/// `Native.showLoading(chart: Long, cfgJson: String?)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_showLoading(
    mut env: JNIEnv, _class: JClass, chart: jlong, cfg_json: JString,
) {
    guarded((), || {
        let cfg = c_string(&mut env, &cfg_json);
        unsafe { ech_chart_show_loading(chart as *mut EchChart, ptr_of(&cfg)) };
    })
}

/// `Native.hideLoading(chart: Long)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_hideLoading(_env: JNIEnv, _class: JClass, chart: jlong) {
    unsafe { ech_chart_hide_loading(chart as *mut EchChart) }
}

/// `Native.setTheme(chart: Long, theme: String?)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_setTheme(
    mut env: JNIEnv, _class: JClass, chart: jlong, theme: JString,
) {
    guarded((), || {
        let theme = c_string(&mut env, &theme);
        unsafe { ech_chart_set_theme(chart as *mut EchChart, ptr_of(&theme)) };
    })
}

/// `Native.setGroup(chart: Long, group: String?)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_setGroup(
    mut env: JNIEnv, _class: JClass, chart: jlong, group: JString,
) {
    guarded((), || {
        let group = c_string(&mut env, &group);
        unsafe { ech_chart_set_group(chart as *mut EchChart, ptr_of(&group)) };
    })
}

/// `Native.connect(group: String)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_connect(mut env: JNIEnv, _class: JClass, group: JString) {
    guarded((), || {
        if let Some(group) = c_string(&mut env, &group) {
            unsafe { ech_connect(group.as_ptr()) };
        }
    })
}

/// `Native.disconnect(group: String)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_disconnect(
    mut env: JNIEnv, _class: JClass, group: JString,
) {
    guarded((), || {
        if let Some(group) = c_string(&mut env, &group) {
            unsafe { ech_disconnect(group.as_ptr()) };
        }
    })
}

/// `Native.registerTheme(name: String, themeJson: String)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_registerTheme(
    mut env: JNIEnv, _class: JClass, name: JString, theme_json: JString,
) {
    guarded((), || {
        let (Some(name), Some(theme)) = (c_string(&mut env, &name), c_string(&mut env, &theme_json)) else {
            return;
        };
        unsafe { ech_register_theme(name.as_ptr(), theme.as_ptr()) };
    })
}

/// `Native.registerLocale(name: String, localeJson: String)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_registerLocale(
    mut env: JNIEnv, _class: JClass, name: JString, locale_json: JString,
) {
    guarded((), || {
        let (Some(name), Some(locale)) = (c_string(&mut env, &name), c_string(&mut env, &locale_json)) else {
            return;
        };
        unsafe { ech_register_locale(name.as_ptr(), locale.as_ptr()) };
    })
}

/// `Native.registerTransform(type: String, id: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_registerTransform(
    mut env: JNIEnv, _class: JClass, type_: JString, id: jdouble,
) {
    guarded((), || {
        let Some(type_) = c_string(&mut env, &type_) else { return };
        unsafe { ech_register_transform(type_.as_ptr(), id) };
    })
}

/// `Native.registerMap(name: String, mapJson: String)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_registerMap(
    mut env: JNIEnv, _class: JClass, name: JString, map_json: JString,
) {
    guarded((), || {
        let (Some(name), Some(map)) = (c_string(&mut env, &name), c_string(&mut env, &map_json)) else { return };
        unsafe { ech_register_map(name.as_ptr(), map.as_ptr()) };
    })
}

/// `Native.timerFired(id: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_timerFired(_env: JNIEnv, _class: JClass, id: jdouble) {
    ech_timer_fired(id);
}

/// `Native.imageLoaded(src: String): Boolean`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_imageLoaded(
    mut env: JNIEnv, _class: JClass, src: JString,
) -> jboolean {
    guarded(0, || match c_string(&mut env, &src) {
        Some(src) => unsafe { ech_image_loaded(src.as_ptr()) as jboolean },
        None => 0,
    })
}
