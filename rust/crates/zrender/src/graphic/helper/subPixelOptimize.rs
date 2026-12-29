// Ported from zrender/src/graphic/helper/subPixelOptimize.ts — keep in sync with upstream
//! Sub-pixel optimize for canvas rendering, prevent from blur
//! when rendering a thin vertical/horizontal line.

use crate::core::jsMath::{max as mathMax, round};
use crate::core::BoundingRect;

/// Sub pixel optimize line for canvas
///
/// Takes and returns `[x1, y1, x2, y2]`. DO not optimize when lineWidth is 0
pub fn subPixelOptimizeLine(line: [f64; 4], lineWidth: f64) -> [f64; 4] {
    let [mut x1, mut y1, mut x2, mut y2] = line;
    if lineWidth == 0.0 || lineWidth.is_nan() {
        return line;
    }

    if round(x1 * 2.0) == round(x2 * 2.0) {
        x1 = subPixelOptimize(x1, lineWidth, true);
        x2 = x1;
    }
    if round(y1 * 2.0) == round(y2 * 2.0) {
        y1 = subPixelOptimize(y1, lineWidth, true);
        y2 = y1;
    }
    [x1, y1, x2, y2]
}

/// Sub pixel optimize rect for canvas. DO not optimize when lineWidth is 0
pub fn subPixelOptimizeRect(rect: BoundingRect, lineWidth: f64) -> BoundingRect {
    if lineWidth == 0.0 || lineWidth.is_nan() {
        return rect;
    }

    let x = subPixelOptimize(rect.x, lineWidth, true);
    let y = subPixelOptimize(rect.y, lineWidth, true);
    BoundingRect {
        x,
        y,
        width: mathMax(
            subPixelOptimize(rect.x + rect.width, lineWidth, false) - x,
            if rect.width == 0.0 { 0.0 } else { 1.0 },
        ),
        height: mathMax(
            subPixelOptimize(rect.y + rect.height, lineWidth, false) - y,
            if rect.height == 0.0 { 0.0 } else { 1.0 },
        ),
    }
}

/// Sub pixel optimize for canvas
///
/// `position`: Coordinate, such as x, y. `lineWidth`: if 0 or NaN, do not optimize.
/// `positiveOrNegative`: upstream's default is false (negative). Returns the optimized position.
pub fn subPixelOptimize(position: f64, lineWidth: f64, positiveOrNegative: bool) -> f64 {
    if lineWidth == 0.0 || lineWidth.is_nan() {
        return position;
    }
    // Assure that (position + lineWidth / 2) is near integer edge,
    // otherwise line will be fuzzy in canvas.
    let doubledPosition = round(position * 2.0);
    if (doubledPosition + round(lineWidth)) % 2.0 == 0.0 {
        doubledPosition / 2.0
    } else {
        (doubledPosition + if positiveOrNegative { 1.0 } else { -1.0 }) / 2.0
    }
}
