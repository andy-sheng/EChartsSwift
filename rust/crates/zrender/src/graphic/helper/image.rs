// Ported from zrender/src/graphic/helper/image.ts — keep in sync with upstream
//! The host draws images and keeps them. The core only needs their sizes: an element whose image the host
//! does not have yet is registered, and `imageLoaded` lays it out and paints it again, like `onload` upstream.

use crate::core::platform;
use crate::element::{El, Element, ElementEvent};
use crate::zrender::ZRender;
use jsvalue::{Str, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::{Rc, Weak};

/// An image that the host draws from elements, once. As a value it is `Value::Native(Rc<SceneImage>)`.
///
/// upstream draws such an image on a canvas of its own: `platformApi.createCanvas`
pub struct SceneImage {
    pub scene: El,
    /// The size in units of the scene. The image has `dpr` pixels per unit.
    pub width: f64,
    pub height: f64,
    pub dpr: f64,
}

/// An image whose pixels are computed, like those of the canvas that upstream gives to a `ZRImage`.
/// As a value it is `Value::Native(Rc<PixelImage>)`.
pub struct PixelImage {
    pub width: usize,
    pub height: usize,
    /// `0xAARRGGBB`, not premultiplied, row by row from the top
    pub pixels: Vec<u32>,
}

/// The width and the height of an image source, if they are known: a URL, or an object with these two members.
pub fn sizeOf(image: &Value) -> Option<[f64; 2]> {
    if let Some(src) = image.as_str() {
        return platform::imageSize(src);
    }
    if let Some(image) = image.native::<SceneImage>() {
        return Some([(image.width * image.dpr).round(), (image.height * image.dpr).round()]);
    }
    if let Some(image) = image.native::<PixelImage>() {
        return Some([image.width as f64, image.height as f64]);
    }
    let size = [image.get("width").as_f64()?, image.get("height").as_f64()?];
    (size[0] > 0.0 && size[1] > 0.0).then_some(size)
}

/// What is done with the element when its image is there. It is painted again in any case.
type OnLoad = Rc<dyn Fn(&El, [f64; 2])>;

/// What waits for an image
///
/// upstream: `PendingWrap`
enum Pending {
    El {
        el: Weak<Element>,
        /// The size of the image is a part of the layout, so the whole chart has to be laid out again.
        layout: bool,
        onload: Option<OnLoad>,
    },
    /// The image is in the background of the chart.
    Background(Weak<ZRender>),
}

impl Pending {
    fn isAlive(&self) -> bool {
        match self {
            Pending::El { el, .. } => el.strong_count() > 0,
            Pending::Background(zr) => zr.strong_count() > 0,
        }
    }
}

struct Loading {
    /// When the host was asked for the image. Many elements can have the same one, and all ask in each frame.
    asked: f64,
    /// By the kind and the id of what waits
    pending: BTreeMap<(u8, u32), Pending>,
    /// Those that do not exist any more are removed when there are so many.
    limit: usize,
}

/// The host is asked again for an image that does not arrive, but not more often. In milliseconds.
const ASK_AGAIN: f64 = 1000.0;

thread_local! {
    static loadingImages: RefCell<HashMap<Str, Loading>> = RefCell::default();
}

fn sizeOrWait(image: &Value, key: (u8, u32), pending: impl FnOnce() -> Pending) -> Option<[f64; 2]> {
    let Some(src) = image.as_str().or_else(|| image.get("src").as_str()).filter(|src| !src.is_empty()) else {
        return sizeOf(image);
    };
    let now = platform::getTime();
    let asked = loadingImages.with_borrow(|images| images.get(src).map(|loading| loading.asked));
    if asked.is_none_or(|asked| (now - asked).abs() >= ASK_AGAIN) {
        if let Some(size) = platform::imageSize(src) {
            return Some(size);
        }
        loadingImages.with_borrow_mut(|images| {
            images
                .entry(Str::new(src))
                .or_insert_with(|| Loading { asked: now, pending: BTreeMap::new(), limit: 64 })
                .asked = now;
        });
    }
    loadingImages.with_borrow_mut(|images| {
        let loading = images.get_mut(src)?;
        let pending = pending();
        match loading.pending.get_mut(&key) {
            Some(Pending::El { layout, onload, .. }) => {
                if let Pending::El { layout: newLayout, onload: newOnload, .. } = pending {
                    *layout |= newLayout;
                    *onload = newOnload.or(onload.take());
                }
            }
            Some(_) => {}
            None => {
                loading.pending.insert(key, pending);
            }
        }
        if loading.pending.len() > loading.limit {
            loading.pending.retain(|_, pending| pending.isAlive());
            loading.limit = (loading.pending.len() * 2).max(64);
        }
        None
    })
}

/// `sizeOf`, for an element that is painted with the image. If the size is not known yet, there is nothing to paint, and
/// `hostEl` is painted again by `imageLoaded`.
///
/// upstream: `createOrUpdateImage` and `isImageReady`
pub fn sizeOfLoading(image: &Value, hostEl: &Element) -> Option<[f64; 2]> {
    sizeOrWait(image, (0, hostEl.id), || Pending::El { el: Rc::downgrade(&hostEl.el()), layout: false, onload: None })
}

/// `sizeOfLoading`, for an element whose own size comes from the image. Its chart is laid out again by `imageLoaded`.
///
/// upstream does not do this: the element gets its size, and what is around it stays.
pub fn sizeOfForLayout(image: &Value, hostEl: &Element) -> Option<[f64; 2]> {
    sizeOrWait(image, (0, hostEl.id), || Pending::El { el: Rc::downgrade(&hostEl.el()), layout: true, onload: None })
}

/// Calls `onload` with the size of the image, now or by `imageLoaded`.
///
/// upstream: `onload` of `ZRImage`
pub fn onImageLoad(image: &Value, hostEl: &El, onload: impl Fn(&El, [f64; 2]) + 'static) {
    let onload: OnLoad = Rc::new(onload);
    let size = sizeOrWait(image, (0, hostEl.id), || Pending::El {
        el: Rc::downgrade(hostEl),
        layout: false,
        onload: Some(onload.clone()),
    });
    if let Some(size) = size {
        onload(hostEl, size);
    }
}

/// The chart is painted again when the image of its background is there.
pub fn waitForBackground(image: &Value, zr: &Rc<ZRender>) {
    sizeOrWait(image, (1, zr.id), || Pending::Background(Rc::downgrade(zr)));
}

/// The host has the image `src` now: the elements that asked for it are laid out and painted again. A chart gets the
/// event `imageloaded` if its layout depends on the size. Returns whether anything waited for the image.
///
/// upstream: `imageOnLoad`
pub fn imageLoaded(src: &str) -> bool {
    let Some(loading) = loadingImages.with_borrow_mut(|images| images.remove(src)) else { return false };
    let size = platform::imageSize(src);
    let mut any = false;
    let mut charts: Vec<Rc<ZRender>> = Vec::new();
    for pending in loading.pending.values() {
        match pending {
            Pending::El { el, layout, onload } => {
                let Some(el) = el.upgrade() else { continue };
                if let (Some(onload), Some(size)) = (onload, size) {
                    onload(&el, size);
                }
                el._rect.set(None);
                el.dirty();
                if let Some(zr) = el.zr().filter(|_| *layout && size.is_some()) {
                    if !charts.iter().any(|chart| chart.id == zr.id) {
                        charts.push(zr);
                    }
                }
            }
            Pending::Background(zr) => {
                let Some(zr) = zr.upgrade() else { continue };
                zr.refresh();
            }
        }
        any = true;
    }
    for zr in charts {
        zr.trigger(&ElementEvent { type_: "imageloaded".into(), ..Default::default() });
    }
    any
}
