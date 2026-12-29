// Ported from zrender/src/graphic/helper/image.ts — keep in sync with upstream
//! The host draws images and keeps them. The core only needs their sizes.

// TODO: upstream calls `onload` of the element and paints again when an image arrives. The host has to do that.

use crate::core::platform;
use crate::element::El;
use jsvalue::Value;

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

/// The width and the height of an image source, if they are known: a URL, or an object with these two members.
pub fn sizeOf(image: &Value) -> Option<[f64; 2]> {
    if let Some(src) = image.as_str() {
        return platform::imageSize(src);
    }
    if let Some(image) = image.native::<SceneImage>() {
        return Some([(image.width * image.dpr).round(), (image.height * image.dpr).round()]);
    }
    let size = [image.get("width").as_f64()?, image.get("height").as_f64()?];
    (size[0] > 0.0 && size[1] > 0.0).then_some(size)
}
