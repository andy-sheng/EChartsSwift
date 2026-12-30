// Ported from zrender/src/contain/quadratic.ts — keep in sync with upstream

use crate::core::curve::quadraticProjectPoint;

/// 二次贝塞尔曲线描边包含判断
pub fn containStroke(
    x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, lineWidth: f64, x: f64, y: f64,
) -> bool {
    if lineWidth == 0.0 {
        return false;
    }
    let _l = lineWidth;
    // Quick reject
    if (y > y0 + _l && y > y1 + _l && y > y2 + _l)
        || (y < y0 - _l && y < y1 - _l && y < y2 - _l)
        || (x > x0 + _l && x > x1 + _l && x > x2 + _l)
        || (x < x0 - _l && x < x1 - _l && x < x2 - _l)
    {
        return false;
    }
    let (d, _) = quadraticProjectPoint(x0, y0, x1, y1, x2, y2, x, y);
    d <= _l / 2.0
}
