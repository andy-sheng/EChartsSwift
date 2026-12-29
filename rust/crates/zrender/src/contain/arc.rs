// Ported from zrender/src/contain/arc.ts — keep in sync with upstream

use super::util::normalizeRadian;
use std::f64::consts::PI;

const PI2: f64 = PI * 2.0;

/// 圆弧描边包含判断
pub fn containStroke(
    cx: f64, cy: f64, r: f64, mut startAngle: f64, mut endAngle: f64, anticlockwise: bool, lineWidth: f64, mut x: f64,
    mut y: f64,
) -> bool {
    if lineWidth == 0.0 {
        return false;
    }
    let _l = lineWidth;

    x -= cx;
    y -= cy;
    let d = (x * x + y * y).sqrt();

    if (d - _l > r) || (d + _l < r) {
        return false;
    }
    // TODO
    if (startAngle - endAngle).abs() % PI2 < 1e-4 {
        // Is a circle
        return true;
    }
    if anticlockwise {
        std::mem::swap(&mut startAngle, &mut endAngle);
    }
    startAngle = normalizeRadian(startAngle);
    endAngle = normalizeRadian(endAngle);
    if startAngle > endAngle {
        endAngle += PI2;
    }

    let mut angle = y.atan2(x);
    if angle < 0.0 {
        angle += PI2;
    }
    (angle >= startAngle && angle <= endAngle) || (angle + PI2 >= startAngle && angle + PI2 <= endAngle)
}
