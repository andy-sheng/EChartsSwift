// Ported from zrender/src/graphic/helper/roundRect.ts — keep in sync with upstream

use crate::core::PathProxy;
use jsvalue::Value;
use std::f64::consts::PI;

/// `r` is a number or an array of up to 4 numbers. What is missing or not a number is 0, also in an empty array, where
/// upstream computes with undefined.
pub fn buildPath(ctx: &mut PathProxy, mut x: f64, mut y: f64, mut width: f64, mut height: f64, r: &Value) {
    // Convert width and height to positive for better borderRadius
    if width < 0.0 {
        x += width;
        width = -width;
    }
    if height < 0.0 {
        y += height;
        height = -height;
    }

    let (mut r1, mut r2, mut r3, mut r4);
    if let Some(r) = r.as_array() {
        let at = |i: usize| r.get(i).and_then(Value::as_f64).unwrap_or(0.0);
        (r1, r2, r3, r4) = match r.len() {
            1 => (at(0), at(0), at(0), at(0)),
            2 => (at(0), at(1), at(0), at(1)),
            3 => (at(0), at(1), at(2), at(1)),
            _ => (at(0), at(1), at(2), at(3)),
        };
    } else {
        r1 = r.as_f64().unwrap_or(0.0);
        (r2, r3, r4) = (r1, r1, r1);
    }

    let fit = |a: &mut f64, b: &mut f64, size: f64| {
        let total = *a + *b;
        if total > size {
            *a *= size / total;
            *b *= size / total;
        }
    };
    fit(&mut r1, &mut r2, width);
    fit(&mut r3, &mut r4, width);
    fit(&mut r2, &mut r3, height);
    fit(&mut r1, &mut r4, height);

    ctx.moveTo(x + r1, y);
    ctx.lineTo(x + width - r2, y);
    if r2 != 0.0 {
        ctx.arc(x + width - r2, y + r2, r2, -PI / 2.0, 0.0, false);
    }
    ctx.lineTo(x + width, y + height - r3);
    if r3 != 0.0 {
        ctx.arc(x + width - r3, y + height - r3, r3, 0.0, PI / 2.0, false);
    }
    ctx.lineTo(x + r4, y + height);
    if r4 != 0.0 {
        ctx.arc(x + r4, y + height - r4, r4, PI / 2.0, PI, false);
    }
    ctx.lineTo(x, y + r1);
    if r1 != 0.0 {
        ctx.arc(x + r1, y + r1, r1, PI, PI * 1.5, false);
    }
    ctx.closePath();
}
