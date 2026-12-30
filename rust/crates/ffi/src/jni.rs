//! The JNI face of the C interface, for Android. Hand-written, not a translation.
//!
//! The Kotlin side is `io.github.andy_sheng.echarts.Native`: one `external fun` per `ech_*` function, a
//! `Platform` interface for `ech_platform` and a `ChartHost` interface for `ech_chart_host`. A value is a
//! `ByteArray`, null for nothing. A frame goes over as one direct `ByteBuffer` around the words of the core — no
//! copy; it is valid only during `present`. Everything stays on the thread that created the chart, normally the main
//! looper.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};

use jni::objects::{GlobalRef, JByteArray, JClass, JDoubleArray, JIntArray, JMethodID, JObject, JString, JValue};
use jni::signature::ReturnType;
use jni::sys::{jboolean, jbyteArray, jdouble, jint, jintArray, jlong};
use jni::{JNIEnv, JavaVM};

use crate::api::*;
use crate::chart::*;
use crate::platform::{ech_function_call, ech_image_loaded, ech_return_value, ech_set_platform, ech_timer_fired, EchPlatform};
use crate::value::EchValue;
use crate::{c_str, guarded};

/// The `ctx` behind the C function pointers: one Java object and the VM to reach it.
struct JavaHost {
    vm: JavaVM,
    obj: GlobalRef,
    /// The methods that were called, by name. Looking one up takes longer than calling it.
    methods: RefCell<HashMap<&'static str, JMethodID>>,
}

impl JavaHost {
    /// Calls a method that returns an object or nothing.
    fn call<'a>(
        &self, env: &mut JNIEnv<'a>, name: &'static str, signature: &'static str, arguments: &[JValue],
    ) -> jni::errors::Result<JObject<'a>> {
        let known = self.methods.borrow().get(name).copied();
        let method = match known {
            Some(method) => method,
            None => {
                let class = env.get_object_class(self.obj.as_obj())?;
                let method = env.get_method_id(class, name, signature)?;
                self.methods.borrow_mut().insert(name, method);
                method
            }
        };
        let is_void = signature.ends_with('V');
        let returns = if is_void { ReturnType::Primitive(jni::signature::Primitive::Void) } else { ReturnType::Object };
        let arguments: Vec<_> = arguments.iter().map(JValue::as_jni).collect();
        // SAFETY: the method is one of the class of the object, and the signature is that of the arguments.
        let result = unsafe { env.call_method_unchecked(self.obj.as_obj(), method, returns, &arguments) }?;
        if is_void { Ok(JObject::null()) } else { result.l() }
    }
}

/// Runs `f` with the env of the current thread and the object, in its own local frame so that the
/// references of a trampoline that is called thousands of times inside one native call do not pile up.
/// A Java exception is logged and swallowed: a callback must not break the core mid-update.
fn with_env<T>(
    ctx: *mut c_void, default: T, f: impl for<'a> FnOnce(&mut JNIEnv<'a>, &JavaHost) -> jni::errors::Result<T>,
) -> T {
    // SAFETY: `ctx` is the `JavaHost` this module leaked for the struct that carries the trampoline.
    let host = unsafe { &*ctx.cast::<JavaHost>() };
    let Ok(mut env) = host.vm.get_env() else { return default };
    let result = env.with_local_frame(16, |env| f(env, host));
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

/// The bytes of a value of the host, to pass on as `EchValue::of`. Empty, which is nothing, for null.
fn bytes_of(env: &JNIEnv, value: &JByteArray) -> Vec<u8> {
    if value.is_null() {
        return Vec::new();
    }
    env.convert_byte_array(value).unwrap_or_default()
}

/// The bytes of a value of the core, null for nothing
fn java_value<'a>(env: &JNIEnv<'a>, value: EchValue) -> jni::errors::Result<JByteArray<'a>> {
    if value.bytes.is_null() {
        return Ok(JObject::null().into());
    }
    // SAFETY: the bytes live until the next call of the interface.
    env.byte_array_from_slice(unsafe { std::slice::from_raw_parts(value.bytes, value.length) })
}

fn return_value(env: &JNIEnv, value: EchValue) -> jbyteArray {
    java_value(env, value).map_or(std::ptr::null_mut(), JByteArray::into_raw)
}

// ------------------------------------------------------------------ Platform trampolines

unsafe extern "C" fn measure_text(ctx: *mut c_void, text: *const u16, length: isize, font: *const c_char) -> f64 {
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length as usize) });
    with_env(ctx, 0.0, |env, host| {
        let text = java_string(env, &text)?;
        let font = unsafe { java_c_string(env, font) }?;
        env.call_method(
            host.obj.as_obj(),
            "measureText",
            "(Ljava/lang/String;Ljava/lang/String;)D",
            &[JValue::Object(&text), JValue::Object(&font)],
        )?
        .d()
    })
}

unsafe extern "C" fn image_size(ctx: *mut c_void, src: *const c_char, size: *mut f64) -> bool {
    with_env(ctx, false, |env, host| {
        let src = unsafe { java_c_string(env, src) }?;
        let result = host.call(env, "imageSize", "(Ljava/lang/String;)[D", &[JValue::Object(&src)])?;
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
    with_env(ctx, (), |env, host| {
        let message = unsafe { java_c_string(env, message) }?;
        host.call(env, "log", "(Ljava/lang/String;)V", &[JValue::Object(&message)]).map(drop)
    })
}

unsafe extern "C" fn open_link(ctx: *mut c_void, link: *const c_char, target: *const c_char) {
    with_env(ctx, (), |env, host| {
        let link = unsafe { java_c_string(env, link) }?;
        let target = unsafe { java_c_string(env, target) }?;
        let arguments = [JValue::Object(&link), JValue::Object(&target)];
        host.call(env, "openLink", "(Ljava/lang/String;Ljava/lang/String;)V", &arguments).map(drop)
    })
}

unsafe extern "C" fn schedule_timer(ctx: *mut c_void, id: f64, delay: f64) {
    with_env(ctx, (), |env, host| {
        host.call(env, "scheduleTimer", "(DD)V", &[JValue::Double(id), JValue::Double(delay)]).map(drop)
    })
}

unsafe extern "C" fn cancel_timer(ctx: *mut c_void, id: f64) {
    with_env(ctx, (), |env, host| host.call(env, "cancelTimer", "(D)V", &[JValue::Double(id)]).map(drop))
}

unsafe extern "C" fn call(ctx: *mut c_void, id: f64, arguments: EchValue, result: *mut c_void) {
    let returned = with_env(ctx, Vec::new(), |env, host| {
        let arguments = java_value(env, arguments)?;
        let returned = host.call(env, "call", "(D[B)[B", &[JValue::Double(id), JValue::Object(&arguments)])?;
        Ok(bytes_of(env, &returned.into()))
    });
    if !returned.is_empty() {
        unsafe { ech_return_value(result, EchValue::of(&returned)) };
    }
}

unsafe extern "C" fn release(ctx: *mut c_void, id: f64) {
    with_env(ctx, (), |env, host| host.call(env, "release", "(D)V", &[JValue::Double(id)]).map(drop))
}

// ------------------------------------------------------------------ Chart host trampolines

unsafe extern "C" fn present(ctx: *mut c_void, words: *const u32, count: usize) {
    with_env(ctx, (), |env, host| {
        // SAFETY: the buffer wraps the words only for this call; the Kotlin reader does not keep or
        // write it. A direct buffer is the one JNI handover without a copy.
        let buffer = unsafe { env.new_direct_byte_buffer(words.cast_mut().cast::<u8>(), count * 4) }?;
        host.call(env, "present", "(Ljava/nio/ByteBuffer;)V", &[JValue::Object(&buffer)]).map(drop)
    })
}

unsafe extern "C" fn wants_frames(ctx: *mut c_void, wanted: bool) {
    with_env(ctx, (), |env, host| {
        host.call(env, "wantsFrames", "(Z)V", &[JValue::Bool(wanted as u8)]).map(drop)
    })
}

unsafe extern "C" fn set_cursor(ctx: *mut c_void, cursor: *const c_char) {
    with_env(ctx, (), |env, host| {
        let cursor = unsafe { java_c_string(env, cursor) }?;
        host.call(env, "setCursor", "(Ljava/lang/String;)V", &[JValue::Object(&cursor)]).map(drop)
    })
}

unsafe extern "C" fn event(ctx: *mut c_void, id: f64, name: *const c_char, params: EchValue) {
    with_env(ctx, (), |env, host| {
        let name = unsafe { java_c_string(env, name) }?;
        let params = java_value(env, params)?;
        let arguments = [JValue::Double(id), JValue::Object(&name), JValue::Object(&params)];
        host.call(env, "onEvent", "(DLjava/lang/String;[B)V", &arguments).map(drop)
    })
}

unsafe extern "C" fn place(ctx: *mut c_void, at: *mut f64) {
    with_env(ctx, (), |env, host| {
        let place = host.call(env, "place", "()[D", &[])?;
        let mut both = [0.0; 2];
        env.get_double_array_region(&JDoubleArray::from(place), 0, &mut both)?;
        unsafe { std::ptr::copy_nonoverlapping(both.as_ptr(), at, 2) };
        Ok(())
    })
}

unsafe extern "C" fn save_as_image(
    ctx: *mut c_void, name: *const c_char, r#type: *const c_char, words: *const u32, count: usize,
) {
    with_env(ctx, (), |env, host| {
        let name = unsafe { java_c_string(env, name) }?;
        let r#type = unsafe { java_c_string(env, r#type) }?;
        // SAFETY: as in `present`
        let buffer = unsafe { env.new_direct_byte_buffer(words.cast_mut().cast::<u8>(), count * 4) }?;
        let arguments = [JValue::Object(&name), JValue::Object(&r#type), JValue::Object(&buffer)];
        host.call(env, "saveAsImage", "(Ljava/lang/String;Ljava/lang/String;Ljava/nio/ByteBuffer;)V", &arguments).map(drop)
    })
}

unsafe extern "C" fn show_data_view(ctx: *mut c_void, id: f64, view: EchValue) {
    with_env(ctx, (), |env, host| {
        let view = java_value(env, view)?;
        host.call(env, "showDataView", "(D[B)V", &[JValue::Double(id), JValue::Object(&view)]).map(drop)
    })
}

unsafe extern "C" fn hide_data_view(ctx: *mut c_void, id: f64) {
    with_env(ctx, (), |env, host| host.call(env, "hideDataView", "(D)V", &[JValue::Double(id)]).map(drop))
}

// ------------------------------------------------------------------ io.github.andy_sheng.echarts.Native

fn leak_host(env: &mut JNIEnv, obj: &JObject) -> Option<*mut c_void> {
    let vm = env.get_java_vm().ok()?;
    let obj = env.new_global_ref(obj).ok()?;
    Some(Box::into_raw(Box::new(JavaHost { vm, obj, methods: RefCell::default() })).cast())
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
            release: Some(release),
        };
        unsafe { ech_set_platform(&host) };
    })
}

thread_local! {
    /// The `JavaHost` behind each chart, freed on destroy.
    static chartHosts: RefCell<HashMap<jlong, *mut c_void>> = RefCell::default();
}

/// `Native.create(host: ChartHost, width, height, scale, theme: ByteArray?, locale: ByteArray?): Long`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_create(
    mut env: JNIEnv, _class: JClass, host: JObject, width: jdouble, height: jdouble, scale: jdouble,
    theme: JByteArray, locale: JByteArray,
) -> jlong {
    guarded(0, || {
        let Some(ctx) = leak_host(&mut env, &host) else { return 0 };
        let host = EchChartHost {
            ctx,
            present: Some(present),
            wants_frames: Some(wants_frames),
            set_cursor: Some(set_cursor),
            event: Some(event),
            place: Some(place),
            save_as_image: Some(save_as_image),
            show_data_view: Some(show_data_view),
            hide_data_view: Some(hide_data_view),
        };
        let (theme, locale) = (bytes_of(&env, &theme), bytes_of(&env, &locale));
        let chart = unsafe {
            ech_chart_create(&host, width, height, scale, EchValue::of(&theme), EchValue::of(&locale))
        };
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

/// `Native.setOption(chart: Long, option: ByteArray?, flags: Int, replaceMerge: String?)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_setOption(
    mut env: JNIEnv, _class: JClass, chart: jlong, option: JByteArray, flags: jint, replace_merge: JString,
) {
    guarded((), || {
        let option = bytes_of(&env, &option);
        let replace_merge = c_string(&mut env, &replace_merge);
        let option = EchValue::of(&option);
        unsafe { ech_chart_set_option(chart as *mut EchChart, option, flags as u32, ptr_of(&replace_merge)) };
    })
}

/// `Native.getAriaLabel(chart: Long): ByteArray?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_getAriaLabel(
    env: JNIEnv, _class: JClass, chart: jlong,
) -> jbyteArray {
    return_value(&env, unsafe { ech_chart_get_aria_label(chart as *mut EchChart) })
}

/// `Native.getOption(chart: Long): ByteArray?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_getOption(
    env: JNIEnv, _class: JClass, chart: jlong,
) -> jbyteArray {
    return_value(&env, unsafe { ech_chart_get_option(chart as *mut EchChart) })
}

/// `Native.clear(chart: Long)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_clear(_env: JNIEnv, _class: JClass, chart: jlong) {
    unsafe { ech_chart_clear(chart as *mut EchChart) }
}

/// `Native.getWidth(chart: Long): Double`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_getWidth(
    _env: JNIEnv, _class: JClass, chart: jlong,
) -> jdouble {
    unsafe { ech_chart_get_width(chart as *mut EchChart) }
}

/// `Native.getHeight(chart: Long): Double`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_getHeight(
    _env: JNIEnv, _class: JClass, chart: jlong,
) -> jdouble {
    unsafe { ech_chart_get_height(chart as *mut EchChart) }
}

/// `Native.getDevicePixelRatio(chart: Long): Double`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_getDevicePixelRatio(
    _env: JNIEnv, _class: JClass, chart: jlong,
) -> jdouble {
    unsafe { ech_chart_get_device_pixel_ratio(chart as *mut EchChart) }
}

/// `Native.resize(chart: Long, width: Double, height: Double, scale: Double, opts: ByteArray?)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_resize(
    env: JNIEnv, _class: JClass, chart: jlong, width: jdouble, height: jdouble, scale: jdouble, opts: JByteArray,
) {
    guarded((), || {
        let opts = bytes_of(&env, &opts);
        unsafe { ech_chart_resize(chart as *mut EchChart, width, height, scale, EchValue::of(&opts)) }
    })
}

/// `Native.getImage(chart: Long, opts: ByteArray?, connected: Boolean): IntArray?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_getImage(
    env: JNIEnv, _class: JClass, chart: jlong, opts: JByteArray, connected: jboolean,
) -> jintArray {
    guarded(std::ptr::null_mut(), || {
        let opts = bytes_of(&env, &opts);
        let mut count = 0;
        let opts = EchValue::of(&opts);
        let words = unsafe { ech_chart_get_image(chart as *mut EchChart, opts, connected != 0, &mut count) };
        if words.is_null() {
            return std::ptr::null_mut();
        }
        // SAFETY: the words live until the next image.
        let words = unsafe { std::slice::from_raw_parts(words.cast::<jint>(), count) };
        let array = env.new_int_array(count as jint).and_then(|array| {
            env.set_int_array_region(&array, 0, words)?;
            Ok(array)
        });
        array.map_or(std::ptr::null_mut(), JIntArray::into_raw)
    })
}

/// `Native.refreshDataView(id: Double, content: String)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_refreshDataView(
    mut env: JNIEnv, _class: JClass, id: jdouble, content: JString,
) {
    guarded((), || {
        let content = c_string(&mut env, &content);
        unsafe { ech_data_view_refresh(id, ptr_of(&content)) };
    })
}

/// `Native.closeDataView(id: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_closeDataView(_env: JNIEnv, _class: JClass, id: jdouble) {
    ech_data_view_close(id);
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

/// `Native.appendData(chart: Long, seriesIndex: Int, data: ByteArray?)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_appendData(
    env: JNIEnv, _class: JClass, chart: jlong, series_index: jint, data: JByteArray,
) {
    guarded((), || {
        let data = bytes_of(&env, &data);
        unsafe { ech_chart_append_data(chart as *mut EchChart, series_index as u32, EchValue::of(&data)) };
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

/// `Native.dispatchAction(chart: Long, payload: ByteArray?, silent: Boolean, flush: Boolean)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_dispatchAction(
    env: JNIEnv, _class: JClass, chart: jlong, payload: JByteArray, silent: jboolean, flush: jboolean,
) {
    guarded((), || {
        let payload = bytes_of(&env, &payload);
        let payload = EchValue::of(&payload);
        unsafe { ech_chart_dispatch_action(chart as *mut EchChart, payload, silent != 0, flush != 0) };
    })
}

/// `Native.on(chart: Long, name: String, query: ByteArray?, id: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_on(
    mut env: JNIEnv, _class: JClass, chart: jlong, name: JString, query: JByteArray, id: jdouble,
) {
    guarded((), || {
        let name = c_string(&mut env, &name);
        let query = bytes_of(&env, &query);
        unsafe { ech_chart_on(chart as *mut EchChart, ptr_of(&name), EchValue::of(&query), id) };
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

/// `Native.zrOn(chart: Long, name: String, id: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_zrOn(
    mut env: JNIEnv, _class: JClass, chart: jlong, name: JString, id: jdouble,
) {
    guarded((), || {
        let name = c_string(&mut env, &name);
        unsafe { ech_chart_zr_on(chart as *mut EchChart, ptr_of(&name), id) };
    })
}

/// `Native.zrOff(chart: Long, name: String?, id: Double)` — a negative id means every handler of the name.
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_zrOff(
    mut env: JNIEnv, _class: JClass, chart: jlong, name: JString, id: jdouble,
) {
    guarded((), || {
        let name = c_string(&mut env, &name);
        unsafe { ech_chart_zr_off(chart as *mut EchChart, ptr_of(&name), id) };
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

/// `Native.pinch(chart: Long, x: Double, y: Double, scale: Double): Boolean`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_pinch(
    _env: JNIEnv, _class: JClass, chart: jlong, x: jdouble, y: jdouble, scale: jdouble,
) -> jboolean {
    unsafe { ech_chart_pinch(chart as *mut EchChart, x, y, scale) as jboolean }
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

type Convert = unsafe extern "C" fn(*mut EchChart, EchValue, EchValue, EchValue) -> EchValue;

fn convert(env: &JNIEnv, chart: jlong, arguments: [JByteArray; 3], convert: Convert) -> jbyteArray {
    let [finder, value, opt] = arguments.map(|argument| bytes_of(env, &argument));
    return_value(env, unsafe {
        convert(chart as *mut EchChart, EchValue::of(&finder), EchValue::of(&value), EchValue::of(&opt))
    })
}

/// `Native.convertToPixel(chart: Long, finder: ByteArray, value: ByteArray, opt: ByteArray?): ByteArray?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_convertToPixel(
    env: JNIEnv, _class: JClass, chart: jlong, finder: JByteArray, value: JByteArray, opt: JByteArray,
) -> jbyteArray {
    convert(&env, chart, [finder, value, opt], ech_chart_convert_to_pixel)
}

/// `Native.convertToLayout(chart: Long, finder: ByteArray, value: ByteArray, opt: ByteArray?): ByteArray?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_convertToLayout(
    env: JNIEnv, _class: JClass, chart: jlong, finder: JByteArray, value: JByteArray, opt: JByteArray,
) -> jbyteArray {
    convert(&env, chart, [finder, value, opt], ech_chart_convert_to_layout)
}

/// `Native.convertFromPixel(chart: Long, finder: ByteArray, value: ByteArray, opt: ByteArray?): ByteArray?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_convertFromPixel(
    env: JNIEnv, _class: JClass, chart: jlong, finder: JByteArray, value: JByteArray, opt: JByteArray,
) -> jbyteArray {
    convert(&env, chart, [finder, value, opt], ech_chart_convert_from_pixel)
}

/// `Native.getVisual(chart: Long, finder: ByteArray, visualType: String): ByteArray?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_getVisual(
    mut env: JNIEnv, _class: JClass, chart: jlong, finder: JByteArray, visual_type: JString,
) -> jbyteArray {
    let finder = bytes_of(&env, &finder);
    let Some(visual_type) = c_string(&mut env, &visual_type) else { return std::ptr::null_mut() };
    return_value(&env, unsafe {
        ech_chart_get_visual(chart as *mut EchChart, EchValue::of(&finder), visual_type.as_ptr())
    })
}

/// `Native.makeActionFromEvent(chart: Long, event: ByteArray): ByteArray?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_makeActionFromEvent(
    env: JNIEnv, _class: JClass, chart: jlong, event: JByteArray,
) -> jbyteArray {
    let event = bytes_of(&env, &event);
    return_value(&env, unsafe { ech_chart_make_action_from_event(chart as *mut EchChart, EchValue::of(&event)) })
}

/// `Native.call(name: String, arguments: ByteArray): ByteArray?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_call(
    mut env: JNIEnv, _class: JClass, name: JString, arguments: JByteArray,
) -> jbyteArray {
    let Some(name) = c_string(&mut env, &name) else { return std::ptr::null_mut() };
    let arguments = bytes_of(&env, &arguments);
    return_value(&env, unsafe { ech_call(name.as_ptr(), EchValue::of(&arguments)) })
}

/// `Native.setPointerSize(chart: Long, size: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_setPointerSize(
    _env: JNIEnv, _class: JClass, chart: jlong, size: jdouble,
) {
    unsafe { ech_chart_set_pointer_size(chart as *mut EchChart, size) };
}

/// `Native.callFunction(number: Double, arguments: ByteArray): ByteArray?`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_callFunction(
    env: JNIEnv, _class: JClass, number: jdouble, arguments: JByteArray,
) -> jbyteArray {
    let arguments = bytes_of(&env, &arguments);
    return_value(&env, unsafe { ech_function_call(number, EchValue::of(&arguments)) })
}

/// `Native.containPixel(chart: Long, finder: ByteArray, x: Double, y: Double): Boolean`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_containPixel(
    env: JNIEnv, _class: JClass, chart: jlong, finder: JByteArray, x: jdouble, y: jdouble,
) -> jboolean {
    guarded(0, || {
        let finder = bytes_of(&env, &finder);
        unsafe { ech_chart_contain_pixel(chart as *mut EchChart, EchValue::of(&finder), x, y) as jboolean }
    })
}

/// `Native.showLoading(chart: Long, name: String?, cfg: ByteArray?)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_showLoading(
    mut env: JNIEnv, _class: JClass, chart: jlong, name: JString, cfg: JByteArray,
) {
    guarded((), || {
        let name = c_string(&mut env, &name);
        let cfg = bytes_of(&env, &cfg);
        unsafe { ech_chart_show_loading(chart as *mut EchChart, ptr_of(&name), EchValue::of(&cfg)) };
    })
}

/// `Native.hideLoading(chart: Long)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_hideLoading(_env: JNIEnv, _class: JClass, chart: jlong) {
    unsafe { ech_chart_hide_loading(chart as *mut EchChart) }
}

/// `Native.setTheme(chart: Long, theme: ByteArray?, opts: ByteArray?)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_setTheme(
    env: JNIEnv, _class: JClass, chart: jlong, theme: JByteArray, opts: JByteArray,
) {
    guarded((), || {
        let (theme, opts) = (bytes_of(&env, &theme), bytes_of(&env, &opts));
        unsafe { ech_chart_set_theme(chart as *mut EchChart, EchValue::of(&theme), EchValue::of(&opts)) };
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

/// `Native.registerTheme(name: String, theme: ByteArray)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_registerTheme(
    mut env: JNIEnv, _class: JClass, name: JString, theme: JByteArray,
) {
    guarded((), || {
        let Some(name) = c_string(&mut env, &name) else { return };
        let theme = bytes_of(&env, &theme);
        unsafe { ech_register_theme(name.as_ptr(), EchValue::of(&theme)) };
    })
}

/// `Native.registerLocale(name: String, locale: ByteArray)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_registerLocale(
    mut env: JNIEnv, _class: JClass, name: JString, locale: JByteArray,
) {
    guarded((), || {
        let Some(name) = c_string(&mut env, &name) else { return };
        let locale = bytes_of(&env, &locale);
        unsafe { ech_register_locale(name.as_ptr(), EchValue::of(&locale)) };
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

/// `Native.registerCustomSeries(type: String, id: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_registerCustomSeries(
    mut env: JNIEnv, _class: JClass, type_: JString, id: jdouble,
) {
    guarded((), || {
        let Some(type_) = c_string(&mut env, &type_) else { return };
        unsafe { ech_register_custom_series(type_.as_ptr(), id) };
    })
}

/// `Native.registerShape(name: String, shape: ByteArray, id: Double)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_registerShape(
    mut env: JNIEnv, _class: JClass, name: JString, shape: JByteArray, id: jdouble,
) {
    guarded((), || {
        let Some(name) = c_string(&mut env, &name) else { return };
        let shape = bytes_of(&env, &shape);
        unsafe { ech_register_shape(name.as_ptr(), EchValue::of(&shape), id) };
    })
}

/// `Native.registerMap(name: String, map: ByteArray)`
#[no_mangle]
pub extern "system" fn Java_io_github_andy_1sheng_echarts_Native_registerMap(
    mut env: JNIEnv, _class: JClass, name: JString, map: JByteArray,
) {
    guarded((), || {
        let Some(name) = c_string(&mut env, &name) else { return };
        let map = bytes_of(&env, &map);
        unsafe { ech_register_map(name.as_ptr(), EchValue::of(&map)) };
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
