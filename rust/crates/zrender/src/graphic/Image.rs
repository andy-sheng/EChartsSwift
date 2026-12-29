// Ported from zrender/src/graphic/Image.ts — keep in sync with upstream

use super::constants::*;
use super::helper::image;
use super::displayable::{commonAnimationStyleProp, commonDefaultStyle};
use crate::core::BoundingRect;
use crate::element::{El, Element, Kind};
use jsvalue::{Object, Value};

/// upstream: `DEFAULT_IMAGE_STYLE`
pub fn imageDefaultStyle(key: &str) -> Option<Value> {
    match key {
        "x" | "y" => Some(0.0.into()),
        _ => commonDefaultStyle(key),
    }
}

/// upstream: `DEFAULT_IMAGE_ANIMATION_PROPS.style`
pub fn imageAnimationStyleProp(key: &str) -> bool {
    matches!(key, "x" | "y" | "width" | "height" | "sx" | "sy" | "sWidth" | "sHeight") || commonAnimationStyleProp(key)
}

/// The members of an image that other elements do not have.
// TODO: `onload`
#[derive(Default)]
pub struct ImageData {}

pub struct ZRImage;

impl ZRImage {
    pub fn new(style: Object) -> El {
        let el = Element::create("image", Kind::Image(ImageData::default()), REDRAW_BIT | STYLE_CHANGED_BIT);
        *el.style.borrow_mut() = style;
        el
    }
}

impl Element {
    /// The width and the height of an image: those of the style, and what is missing from the image itself.
    pub fn getImageSize(&self) -> [f64; 2] {
        let style = [self.styleValue("width"), self.styleValue("height")];
        std::array::from_fn(|dim| {
            if !style[dim].is_nullish() {
                return style[dim].to_number();
            }
            let Some(source) = image::sizeOf(&self.styleValue("image")) else { return 0.0 };
            let otherDimSize = &style[1 - dim];
            if otherDimSize.is_nullish() {
                source[dim]
            } else {
                source[dim] / source[1 - dim] * otherDimSize.to_number()
            }
        })
    }

    pub(crate) fn _imageBoundingRect(&self) -> BoundingRect {
        self._rect.get().unwrap_or_else(|| {
            let number = |key: &str| self.styleValue(key).or_falsy(0.0).to_number();
            let [width, height] = self.getImageSize();
            let rect = BoundingRect::new(number("x"), number("y"), width, height);
            self._rect.set(Some(rect));
            rect
        })
    }
}
