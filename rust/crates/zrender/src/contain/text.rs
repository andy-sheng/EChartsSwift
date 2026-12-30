// Ported from zrender/src/contain/text.ts — keep in sync with upstream

use crate::core::platform::{self, DEFAULT_FONT};
use crate::core::{BoundingRect, LRU};
use crate::tool::color::parseFloat;
use jsvalue::Value;
use std::cell::RefCell;
use std::rc::Rc;

pub fn getWidth(text: &str, font: &str) -> f64 {
    measureWidth(&ensureFontMeasureInfo(font), text)
}

pub struct FontMeasureInfo {
    pub font: String,
    strWidthCache: RefCell<LRU<f64>>,
    // Key: char code, index: 0~127 (include 127)
    asciiWidthMap: RefCell<Option<Rc<[f64]>>>,
    // Default width char width used both in non-ascii and line height.
    pub stWideCharWidth: f64,
    // Default asc char width
    pub asciiCharWidth: f64,
}

thread_local!(static _fontMeasureInfoCache: RefCell<LRU<Rc<FontMeasureInfo>>> = RefCell::new(LRU::new(100)));

pub fn ensureFontMeasureInfo(font: &str) -> Rc<FontMeasureInfo> {
    let font = if font.is_empty() { DEFAULT_FONT } else { font };
    if let Some(info) = _fontMeasureInfoCache.with(|c| c.borrow_mut().get(font)) {
        return info;
    }
    let info = Rc::new(FontMeasureInfo {
        font: font.to_string(),
        strWidthCache: RefCell::new(LRU::new(500)),
        asciiWidthMap: RefCell::new(None), // Init lazily for performance.
        // FIXME
        // Other languages?
        // FIXME
        // Consider proportional font?
        stWideCharWidth: platform::measureText("国", font),
        asciiCharWidth: platform::measureText("a", font),
    });
    _fontMeasureInfoCache.with(|c| c.borrow_mut().put(font, info.clone()));
    info
}

/// Forgets all widths, for a host whose fonts have changed.
pub fn clearCache() {
    _fontMeasureInfoCache.with(|c| c.borrow_mut().clear());
}

/// Hot path, performance sensitive.
///
/// upstream does not measure single characters anymore if that was slow several times. The platforms here are fast.
pub fn measureCharWidth(fontMeasureInfo: &FontMeasureInfo, charCode: u32) -> f64 {
    if charCode > 127 {
        // A character outside of the BMP is two characters for upstream.
        return fontMeasureInfo.stWideCharWidth * if charCode > 0xffff { 2.0 } else { 1.0 };
    }
    let mut map = fontMeasureInfo.asciiWidthMap.borrow_mut();
    let map = map.get_or_insert_with(|| {
        // 0~31 and 127 may also have width, and may vary in some fonts.
        (0..=127u8).map(|code| platform::measureText((code as char).encode_utf8(&mut [0; 4]), &fontMeasureInfo.font)).collect()
    });
    map[charCode as usize]
}

pub fn measureWidth(fontMeasureInfo: &FontMeasureInfo, text: &str) -> f64 {
    if let Some(width) = fontMeasureInfo.strWidthCache.borrow_mut().get(text) {
        return width;
    }
    let width = platform::measureText(text, &fontMeasureInfo.font);
    fontMeasureInfo.strWidthCache.borrow_mut().put(text, width);
    width
}

/// Get bounding rect for inner usage(TSpan)
/// Which not include text newline.
pub fn innerGetBoundingRect(text: &str, font: &str, textAlign: Option<&str>, textBaseline: Option<&str>) -> BoundingRect {
    let width = measureWidth(&ensureFontMeasureInfo(font), text);
    let height = getLineHeight(font);

    let x = adjustTextX(0.0, width, textAlign, false);
    let y = adjustTextY(0.0, height, textBaseline, false);

    BoundingRect::new(x, y, width, height)
}

/// Get bounding rect for outer usage. Compatitable with old implementation
/// Which includes text newline.
pub fn getBoundingRect(text: &str, font: &str, textAlign: Option<&str>, textBaseline: Option<&str>) -> BoundingRect {
    let mut rects = text.split('\n').map(|line| innerGetBoundingRect(line, font, textAlign, textBaseline));
    let mut uniondRect = rects.next().unwrap_or_default();
    for rect in rects {
        uniondRect.union(&rect);
    }
    uniondRect
}

pub fn adjustTextX(x: f64, width: f64, textAlign: Option<&str>, inverse: bool) -> f64 {
    // TODO Right to left language
    let sign = if inverse { 1.0 } else { -1.0 };
    match textAlign {
        Some("right") => x + sign * width,
        Some("center") => x + sign * width / 2.0,
        _ => x,
    }
}

pub fn adjustTextY(y: f64, height: f64, verticalAlign: Option<&str>, inverse: bool) -> f64 {
    let sign = if inverse { 1.0 } else { -1.0 };
    match verticalAlign {
        Some("middle") => y + sign * height / 2.0,
        Some("bottom") => y + sign * height,
        _ => y,
    }
}

pub fn getLineHeight(font: &str) -> f64 {
    // FIXME A rough approach.
    ensureFontMeasureInfo(font).stWideCharWidth
}

/// NaN if the value is neither a number nor starts with one.
pub fn parsePercent(value: &Value, maxValue: f64) -> f64 {
    match value.as_str() {
        Some(value) if value.contains('%') => parseFloat(value) / 100.0 * maxValue,
        Some(value) => parseFloat(value),
        None => value.as_f64().unwrap_or(f64::NAN),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextPositionCalculationResult {
    pub x: f64,
    pub y: f64,
    pub align: Option<&'static str>,
    pub verticalAlign: Option<&'static str>,
}

/// `textPosition`: a name or two numbers, `inside` if it is missing. `distance`: 5 if it is missing.
/// `rect`: Rect of the host elment, according to which the text positioned.
pub fn calculateTextPosition(textPosition: &Value, distance: Option<f64>, rect: &BoundingRect) -> TextPositionCalculationResult {
    let distance = distance.unwrap_or(5.0);

    let height = rect.height;
    let width = rect.width;
    let halfHeight = height / 2.0;

    let mut x = rect.x;
    let mut y = rect.y;

    if textPosition.is_array() {
        x += parsePercent(textPosition.at(0), rect.width);
        y += parsePercent(textPosition.at(1), rect.height);
        // Not use textAlign / textVerticalAlign
        return TextPositionCalculationResult { x, y, align: None, verticalAlign: None };
    }

    let mut textAlign = "left";
    let mut textVerticalAlign = "top";
    match textPosition.as_str().filter(|p| !p.is_empty()).unwrap_or("inside") {
        "left" => {
            x -= distance;
            y += halfHeight;
            textAlign = "right";
            textVerticalAlign = "middle";
        }
        "right" => {
            x += distance + width;
            y += halfHeight;
            textVerticalAlign = "middle";
        }
        "top" => {
            x += width / 2.0;
            y -= distance;
            textAlign = "center";
            textVerticalAlign = "bottom";
        }
        "bottom" => {
            x += width / 2.0;
            y += height + distance;
            textAlign = "center";
        }
        "inside" => {
            x += width / 2.0;
            y += halfHeight;
            textAlign = "center";
            textVerticalAlign = "middle";
        }
        "insideLeft" => {
            x += distance;
            y += halfHeight;
            textVerticalAlign = "middle";
        }
        "insideRight" => {
            x += width - distance;
            y += halfHeight;
            textAlign = "right";
            textVerticalAlign = "middle";
        }
        "insideTop" => {
            x += width / 2.0;
            y += distance;
            textAlign = "center";
        }
        "insideBottom" => {
            x += width / 2.0;
            y += height - distance;
            textAlign = "center";
            textVerticalAlign = "bottom";
        }
        "insideTopLeft" => {
            x += distance;
            y += distance;
        }
        "insideTopRight" => {
            x += width - distance;
            y += distance;
            textAlign = "right";
        }
        "insideBottomLeft" => {
            x += distance;
            y += height - distance;
            textVerticalAlign = "bottom";
        }
        "insideBottomRight" => {
            x += width - distance;
            y += height - distance;
            textAlign = "right";
            textVerticalAlign = "bottom";
        }
        _ => {}
    }
    TextPositionCalculationResult { x, y, align: Some(textAlign), verticalAlign: Some(textVerticalAlign) }
}
