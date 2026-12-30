// Ported from zrender/src/contain/line.ts — keep in sync with upstream

/// 线段包含判断
pub fn containStroke(x0: f64, y0: f64, x1: f64, y1: f64, lineWidth: f64, x: f64, y: f64) -> bool {
    if lineWidth == 0.0 {
        return false;
    }
    let _l = lineWidth;
    // Quick reject
    if (y > y0 + _l && y > y1 + _l)
        || (y < y0 - _l && y < y1 - _l)
        || (x > x0 + _l && x > x1 + _l)
        || (x < x0 - _l && x < x1 - _l)
    {
        return false;
    }

    if x0 == x1 {
        return (x - x0).abs() <= _l / 2.0;
    }
    let _a = (y0 - y1) / (x0 - x1);
    let _b = (x0 * y1 - x1 * y0) / (x0 - x1);
    let tmp = _a * x - y + _b;
    let _s = tmp * tmp / (_a * _a + 1.0);
    _s <= _l / 2.0 * _l / 2.0
}
