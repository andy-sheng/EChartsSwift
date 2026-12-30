// Ported from zrender/src/contain/windingLine.ts — keep in sync with upstream

pub fn windingLine(x0: f64, y0: f64, x1: f64, y1: f64, x: f64, y: f64) -> f64 {
    if (y > y0 && y > y1) || (y < y0 && y < y1) {
        return 0.0;
    }
    // Ignore horizontal line
    if y1 == y0 {
        return 0.0;
    }
    let t = (y - y0) / (y1 - y0);

    let mut dir = if y1 < y0 { 1.0 } else { -1.0 };
    // Avoid winding error when intersection point is the connect point of two line of polygon
    if t == 1.0 || t == 0.0 {
        dir = if y1 < y0 { 0.5 } else { -0.5 };
    }

    let x_ = t * (x1 - x0) + x0;

    // If (x, y) on the line, considered as "contain".
    if x_ == x {
        f64::INFINITY
    } else if x_ > x {
        dir
    } else {
        0.0
    }
}
