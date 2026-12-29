// Ported from zrender/src/graphic/helper/image.ts — keep in sync with upstream
//! The host draws images and keeps them. The core only needs their sizes: an element whose image the host
//! does not have yet is registered, and `imageLoaded` lays it out and paints it again, like `onload` upstream.

use crate::core::platform;
use crate::element::{El, Element};
use jsvalue::{Str, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Weak;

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

thread_local! {
    /// The elements that asked for an image before the host had it
    static pendingImages: RefCell<HashMap<Str, Vec<Weak<Element>>>> = RefCell::default();
}

/// `sizeOf`, and when the size is not known yet, `hostEl` is laid out and painted again by `imageLoaded`.
///
/// upstream: `createOrUpdateImage` with its `pendingWrap`
pub fn sizeOfLoading(image: &Value, hostEl: &Element) -> Option<[f64; 2]> {
    let size = sizeOf(image);
    if size.is_none() {
        if let Some(src) = image.as_str() {
            pendingImages.with_borrow_mut(|pending| {
                let list = pending.entry(Str::new(src)).or_default();
                if !list.iter().any(|el| el.upgrade().is_some_and(|el| el.id == hostEl.id)) {
                    list.push(std::rc::Rc::downgrade(&hostEl.el()));
                }
            });
        }
    }
    size
}

/// The host has the size of `src` now: the elements that asked for it lay their contents out and are
/// painted again. Returns whether anything waited for it.
///
/// upstream: `imageOnLoad`
pub fn imageLoaded(src: &str) -> bool {
    let waiting = pendingImages.with_borrow_mut(|pending| pending.remove(src));
    let mut any = false;
    for el in waiting.into_iter().flatten().filter_map(|weak| weak.upgrade()) {
        el._rect.set(None);
        el.dirty();
        any = true;
    }
    any
}
