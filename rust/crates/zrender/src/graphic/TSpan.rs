// Ported from zrender/src/graphic/TSpan.ts — keep in sync with upstream

use super::constants::*;
use super::helper::parseText::{formatText, tSpanCreateBoundingRect2};
use super::path::pathDefaultStyle;
use crate::contain::text::{ensureFontMeasureInfo, getLineHeight, measureWidth};
use crate::core::platform::DEFAULT_FONT;
use crate::core::BoundingRect;
use crate::element::{El, Element, Kind};
use jsvalue::{Object, Value};

/// upstream: `DEFAULT_TSPAN_STYLE`
pub fn tspanDefaultStyle(key: &str) -> Option<Value> {
    Some(match key {
        "strokeFirst" => true.into(),
        "font" => DEFAULT_FONT.into(),
        "x" | "y" => 0.0.into(),
        "textAlign" => "left".into(),
        "textBaseline" => "top".into(),
        "miterLimit" => 2.0.into(),
        _ => return pathDefaultStyle(key),
    })
}

pub struct TSpan;

impl TSpan {
    pub fn new(style: Object) -> El {
        let el = Element::create("tspan", Kind::TSpan, REDRAW_BIT | STYLE_CHANGED_BIT);
        *el.style.borrow_mut() = style;
        // TODO Calculate tolerance smarter
        el.dirtyRectTolerance.set(10.0);
        el
    }
}

impl Element {
    /// Set bounding rect calculated from Text
    /// For reducing time of calculating bounding rect.
    pub(crate) fn setBoundingRect(&self, rect: BoundingRect) {
        self._rect.set(Some(rect));
    }

    pub(crate) fn _tspanBoundingRect(&self) -> BoundingRect {
        self._rect.get().unwrap_or_else(|| {
            // Should follow the same way as `parsePlainText` to guarantee the consistency of the result.
            let text = formatText(&self.styleValue("text"));
            let font = self.styleValue("font");
            let font = font.as_str().unwrap_or("");
            let contentWidth = measureWidth(&ensureFontMeasureInfo(font), &text);
            let rect = tSpanCreateBoundingRect2(self, contentWidth, getLineHeight(font), None);
            self._rect.set(Some(rect));
            rect
        })
    }
}
