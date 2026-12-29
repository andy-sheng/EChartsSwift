// Ported from zrender/src/core/platform.ts — keep in sync with upstream
//! What the core needs from the system it runs on. A host replaces the functions it can do better.

// TODO: createCanvas

use std::cell::RefCell;
use std::rc::Rc;

pub const DEFAULT_FONT_SIZE: f64 = 12.0;
pub const DEFAULT_FONT_FAMILY: &str = "sans-serif";
pub const DEFAULT_FONT: &str = "12px sans-serif";

#[derive(Clone)]
pub struct Platform {
    /// Milliseconds. Only differences matter.
    pub getTime: Rc<dyn Fn() -> f64>,
    /// How many minutes the local time is behind UTC at this time, like `Date.getTimezoneOffset` in JavaScript.
    pub getTimezoneOffset: Rc<dyn Fn(f64) -> f64>,
    /// The width of a text in a CSS font.
    pub measureText: Rc<dyn Fn(&str, &str) -> f64>,
    /// The width and the height of an image, once they are known. The host calls `imageLoaded` when it has them later.
    ///
    /// upstream: `loadImage`
    pub imageSize: Rc<dyn Fn(&str) -> Option<[f64; 2]>>,
    /// A message for the developer, like a wrong option.
    ///
    /// upstream: `logError` of `core/util.ts`, `util/log.ts` of ECharts
    pub log: Rc<dyn Fn(&str)>,
    /// Opens a link that the user has clicked, in a target like `_blank` or `_self`. Does nothing by default.
    ///
    /// upstream: `windowOpen` of `util/format.ts` of ECharts
    pub openLink: Rc<dyn Fn(&str, &str)>,
    /// A random number in `[0, 1)`, like `Math.random` in JavaScript. The default is a Lehmer generator with a fixed
    /// seed, so a chart is the same every time it is rendered. A test can replace it.
    pub random: Rc<dyn Fn() -> f64>,
}

impl Default for Platform {
    fn default() -> Platform {
        Platform {
            getTime: Rc::new(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
            }),
            getTimezoneOffset: Rc::new(systemTimezoneOffset),
            measureText: Rc::new(estimateTextWidth),
            imageSize: Rc::new(|_| None),
            log: Rc::new(|message| eprintln!("[ECharts] {message}")),
            openLink: Rc::new(|_, _| {}),
            random: Rc::new(lehmerRandom),
        }
    }
}

fn lehmerRandom() -> f64 {
    thread_local!(static SEED: std::cell::Cell<u64> = const { std::cell::Cell::new(1) });
    SEED.with(|seed| {
        let next = seed.get() * 48271 % 2147483647;
        seed.set(next);
        next as f64 / 2147483647.0
    })
}

#[cfg(unix)]
fn systemTimezoneOffset(time: f64) -> f64 {
    use std::ffi::{c_char, c_int, c_long};
    /// `struct tm`, which is the same on Apple platforms, Linux and Android
    #[repr(C)]
    struct Tm {
        fields: [c_int; 9],
        tm_gmtoff: c_long,
        tm_zone: *const c_char,
    }
    extern "C" {
        fn localtime_r(time: *const c_long, result: *mut Tm) -> *mut Tm;
    }
    let mut tm = Tm { fields: [0; 9], tm_gmtoff: 0, tm_zone: std::ptr::null() };
    let seconds = (time / 1000.0).floor() as c_long;
    // SAFETY: both pointers are valid during the call, and `Tm` has the layout of `struct tm`.
    if unsafe { localtime_r(&seconds, &mut tm) }.is_null() {
        return 0.0;
    }
    -(tm.tm_gmtoff as f64) / 60.0
}

#[cfg(not(unix))]
fn systemTimezoneOffset(_time: f64) -> f64 {
    0.0
}

// Text width map used for environment there is no canvas
// Only common ascii is used for size concern.
const OFFSET: f64 = 20.0;
const SCALE: f64 = 100.0;
const defaultWidthMapStr: &[u8; 95] =
    b"007LLmW'55;N0500LLLLLLLLLL00NNNLzWW\\\\WQb\\0FWLg\\bWb\\WQ\\WrWWQ000CL5LLFLL0LL**F*gLLLL5F0LF\\FFF5.5N";

/// What upstream does without a canvas.
fn estimateTextWidth(text: &str, font: &str) -> f64 {
    let font = if font.is_empty() { DEFAULT_FONT } else { font };
    // Use font size if there is no other method can be used.
    let fontSize = fontSizeOf(font).filter(|s| *s != 0.0).unwrap_or(DEFAULT_FONT_SIZE);
    let units = text.encode_utf16();
    if font.contains("mono") {
        // is monospace
        return fontSize * units.count() as f64;
    }
    units.fold(0.0, |width, unit| {
        let size = (unit as usize).checked_sub(32).and_then(|i| defaultWidthMapStr.get(i));
        width + size.map_or(fontSize, |c| (*c as f64 - OFFSET) / SCALE * fontSize)
    })
}

/// The number in front of the first `px`.
fn fontSizeOf(font: &str) -> Option<f64> {
    let before = &font[..font.find("px")?];
    let start = before.rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |i| i + 1);
    before[start..].parse().ok()
}

thread_local!(static PLATFORM: RefCell<Platform> = RefCell::default());

/// The functions are those of the current thread.
pub fn setPlatformAPI(change: impl FnOnce(&mut Platform)) {
    PLATFORM.with(|p| change(&mut p.borrow_mut()));
}

pub fn getTime() -> f64 {
    let f = PLATFORM.with(|p| p.borrow().getTime.clone());
    f()
}

pub fn getTimezoneOffset(time: f64) -> f64 {
    let f = PLATFORM.with(|p| p.borrow().getTimezoneOffset.clone());
    f(time)
}

pub fn measureText(text: &str, font: &str) -> f64 {
    let f = PLATFORM.with(|p| p.borrow().measureText.clone());
    f(text, font)
}

pub fn imageSize(src: &str) -> Option<[f64; 2]> {
    let f = PLATFORM.with(|p| p.borrow().imageSize.clone());
    f(src)
}

pub fn log(message: &str) {
    let f = PLATFORM.with(|p| p.borrow().log.clone());
    f(message);
}

pub fn openLink(link: &str, target: &str) {
    let f = PLATFORM.with(|p| p.borrow().openLink.clone());
    f(link, target);
}

/// `Math.random()`
pub fn random() -> f64 {
    let f = PLATFORM.with(|p| p.borrow().random.clone());
    f()
}
