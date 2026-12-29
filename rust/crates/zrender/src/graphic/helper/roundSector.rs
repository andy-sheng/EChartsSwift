// Ported from zrender/src/graphic/helper/roundSector.ts — keep in sync with upstream

use crate::core::jsMath::{max as mathMax, min as mathMin};
use crate::core::PathProxy;
use crate::graphic::shape::SectorShape;
use jsvalue::Value;
use std::f64::consts::PI;

const PI2: f64 = PI * 2.0;
const e: f64 = 1e-4;

fn intersect(x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) -> Option<[f64; 2]> {
    let dx10 = x1 - x0;
    let dy10 = y1 - y0;
    let dx32 = x3 - x2;
    let dy32 = y3 - y2;
    let mut t = dy32 * dx10 - dx32 * dy10;
    if t * t < e {
        return None;
    }
    t = (dx32 * (y0 - y2) - dy32 * (x0 - x2)) / t;
    Some([x0 + t * dx10, y0 + t * dy10])
}

struct CornerTangents {
    cx: f64,
    cy: f64,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

// Compute perpendicular offset line of length rc.
fn computeCornerTangents(x0: f64, y0: f64, x1: f64, y1: f64, radius: f64, cr: f64, clockwise: bool) -> CornerTangents {
    let x01 = x0 - x1;
    let y01 = y0 - y1;
    let lo = (if clockwise { cr } else { -cr }) / (x01 * x01 + y01 * y01).sqrt();
    let ox = lo * y01;
    let oy = -lo * x01;
    let x11 = x0 + ox;
    let y11 = y0 + oy;
    let x10 = x1 + ox;
    let y10 = y1 + oy;
    let x00 = (x11 + x10) / 2.0;
    let y00 = (y11 + y10) / 2.0;
    let dx = x10 - x11;
    let dy = y10 - y11;
    let d2 = dx * dx + dy * dy;
    let r = radius - cr;
    let s = x11 * y10 - x10 * y11;
    let d = (if dy < 0.0 { -1.0 } else { 1.0 }) * mathMax(0.0, r * r * d2 - s * s).sqrt();
    let mut cx0 = (s * dy - dx * d) / d2;
    let mut cy0 = (-s * dx - dy * d) / d2;
    let cx1 = (s * dy + dx * d) / d2;
    let cy1 = (-s * dx + dy * d) / d2;
    let dx0 = cx0 - x00;
    let dy0 = cy0 - y00;
    let dx1 = cx1 - x00;
    let dy1 = cy1 - y00;

    // Pick the closer of the two intersection points
    // TODO: Is there a faster way to determine which intersection to use?
    if dx0 * dx0 + dy0 * dy0 > dx1 * dx1 + dy1 * dy1 {
        cx0 = cx1;
        cy0 = cy1;
    }

    CornerTangents {
        cx: cx0,
        cy: cy0,
        x0: -ox,
        y0: -oy,
        x1: cx0 * (radius / r - 1.0),
        y1: cy0 * (radius / r - 1.0),
    }
}

// For compatibility, don't use normalizeCssArray
// 5 represents [5, 5, 5, 5]
// [5] represents [5, 5, 0, 0]
// [5, 10] represents [5, 5, 10, 10]
// [5, 10, 15] represents [5, 10, 15, 15]
// [5, 10, 15, 20] represents [5, 10, 15, 20]
fn normalizeCornerRadius(cr: &Value) -> [f64; 4] {
    // NaN, where upstream has undefined: no comparison with it is true, so there is no corner.
    let number = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    match cr.as_array() {
        Some([]) => [f64::NAN; 4],
        Some([a]) => [number(a), number(a), 0.0, 0.0],
        Some([a, b]) => [number(a), number(a), number(b), number(b)],
        Some([a, b, c]) => [number(a), number(b), number(c), number(c)],
        Some([a, b, c, d, ..]) => [number(a), number(b), number(c), number(d)],
        None => [number(cr); 4],
    }
}

pub fn buildPath(ctx: &mut PathProxy, shape: &SectorShape) {
    let mut radius = mathMax(shape.r, 0.0);
    let mut innerRadius = if shape.r0.is_nan() { 0.0 } else { mathMax(shape.r0, 0.0) };
    let hasRadius = radius > 0.0;
    let hasInnerRadius = innerRadius > 0.0;

    if !hasRadius && !hasInnerRadius {
        return;
    }

    if !hasRadius {
        // use innerRadius as radius if no radius
        radius = innerRadius;
        innerRadius = 0.0;
    }

    if innerRadius > radius {
        // swap, ensure that radius is always larger than innerRadius
        std::mem::swap(&mut radius, &mut innerRadius);
    }

    let SectorShape { cx, cy, startAngle, endAngle, clockwise, .. } = *shape;
    if startAngle.is_nan() || endAngle.is_nan() {
        return;
    }

    let mut arc = (endAngle - startAngle).abs();
    if arc > PI2 && arc % PI2 > e {
        arc %= PI2;
    }

    // is a point
    if radius <= e {
        ctx.moveTo(cx, cy);
    }
    // is a circle or annulus
    else if arc > PI2 - e {
        ctx.moveTo(cx + radius * startAngle.cos(), cy + radius * startAngle.sin());
        ctx.arc(cx, cy, radius, startAngle, endAngle, !clockwise);

        if innerRadius > e {
            ctx.moveTo(cx + innerRadius * endAngle.cos(), cy + innerRadius * endAngle.sin());
            ctx.arc(cx, cy, innerRadius, endAngle, startAngle, clockwise);
        }
    }
    // is a circular or annular sector
    else {
        let mut icrStart = f64::NAN;
        let mut icrEnd = f64::NAN;
        let mut ocrStart = f64::NAN;
        let mut ocrEnd = f64::NAN;

        let mut ocrMax = f64::NAN;
        let mut icrMax = f64::NAN;
        let mut limitedOcrMax = f64::NAN;
        let mut limitedIcrMax = f64::NAN;

        let mut xre = f64::NAN;
        let mut yre = f64::NAN;
        let mut xirs = f64::NAN;
        let mut yirs = f64::NAN;

        let xrs = radius * startAngle.cos();
        let yrs = radius * startAngle.sin();
        let xire = innerRadius * endAngle.cos();
        let yire = innerRadius * endAngle.sin();

        let hasArc = arc > e;
        if hasArc {
            if shape.cornerRadius.truthy() {
                [icrStart, icrEnd, ocrStart, ocrEnd] = normalizeCornerRadius(&shape.cornerRadius);
            }

            let halfRd = (radius - innerRadius).abs() / 2.0;
            let ocrs = mathMin(halfRd, ocrStart);
            let ocre = mathMin(halfRd, ocrEnd);
            let icrs = mathMin(halfRd, icrStart);
            let icre = mathMin(halfRd, icrEnd);

            ocrMax = mathMax(ocrs, ocre);
            limitedOcrMax = ocrMax;
            icrMax = mathMax(icrs, icre);
            limitedIcrMax = icrMax;

            // draw corner radius
            if ocrMax > e || icrMax > e {
                xre = radius * endAngle.cos();
                yre = radius * endAngle.sin();
                xirs = innerRadius * startAngle.cos();
                yirs = innerRadius * startAngle.sin();

                // restrict the max value of corner radius
                if arc < PI {
                    if let Some(it) = intersect(xrs, yrs, xirs, yirs, xre, yre, xire, yire) {
                        let x0 = xrs - it[0];
                        let y0 = yrs - it[1];
                        let x1 = xre - it[0];
                        let y1 = yre - it[1];
                        let a = 1.0
                            / (((x0 * x1 + y0 * y1) / ((x0 * x0 + y0 * y0).sqrt() * (x1 * x1 + y1 * y1).sqrt())).acos()
                                / 2.0)
                                .sin();
                        let b = (it[0] * it[0] + it[1] * it[1]).sqrt();
                        limitedOcrMax = mathMin(ocrMax, (radius - b) / (a + 1.0));
                        limitedIcrMax = mathMin(icrMax, (innerRadius - b) / (a - 1.0));
                    }
                }
            }
        }

        // the sector is collapsed to a line
        if !hasArc {
            ctx.moveTo(cx + xrs, cy + yrs);
        }
        // the outer ring has corners
        else if limitedOcrMax > e {
            let crStart = mathMin(ocrStart, limitedOcrMax);
            let crEnd = mathMin(ocrEnd, limitedOcrMax);
            let ct0 = computeCornerTangents(xirs, yirs, xrs, yrs, radius, crStart, clockwise);
            let ct1 = computeCornerTangents(xre, yre, xire, yire, radius, crEnd, clockwise);

            ctx.moveTo(cx + ct0.cx + ct0.x0, cy + ct0.cy + ct0.y0);

            // Have the corners merged?
            if limitedOcrMax < ocrMax && crStart == crEnd {
                ctx.arc(
                    cx + ct0.cx, cy + ct0.cy, limitedOcrMax, ct0.y0.atan2(ct0.x0), ct1.y0.atan2(ct1.x0), !clockwise,
                );
            } else {
                // draw the two corners and the ring
                if crStart > 0.0 {
                    ctx.arc(
                        cx + ct0.cx, cy + ct0.cy, crStart, ct0.y0.atan2(ct0.x0), ct0.y1.atan2(ct0.x1), !clockwise,
                    );
                }
                ctx.arc(
                    cx, cy, radius, (ct0.cy + ct0.y1).atan2(ct0.cx + ct0.x1), (ct1.cy + ct1.y1).atan2(ct1.cx + ct1.x1),
                    !clockwise,
                );
                if crEnd > 0.0 {
                    ctx.arc(cx + ct1.cx, cy + ct1.cy, crEnd, ct1.y1.atan2(ct1.x1), ct1.y0.atan2(ct1.x0), !clockwise);
                }
            }
        }
        // the outer ring is a circular arc
        else {
            ctx.moveTo(cx + xrs, cy + yrs);
            ctx.arc(cx, cy, radius, startAngle, endAngle, !clockwise);
        }

        // no inner ring, is a circular sector
        if innerRadius <= e || !hasArc {
            ctx.lineTo(cx + xire, cy + yire);
        }
        // the inner ring has corners
        else if limitedIcrMax > e {
            let crStart = mathMin(icrStart, limitedIcrMax);
            let crEnd = mathMin(icrEnd, limitedIcrMax);
            let ct0 = computeCornerTangents(xire, yire, xre, yre, innerRadius, -crEnd, clockwise);
            let ct1 = computeCornerTangents(xrs, yrs, xirs, yirs, innerRadius, -crStart, clockwise);
            ctx.lineTo(cx + ct0.cx + ct0.x0, cy + ct0.cy + ct0.y0);

            // Have the corners merged?
            if limitedIcrMax < icrMax && crStart == crEnd {
                ctx.arc(
                    cx + ct0.cx, cy + ct0.cy, limitedIcrMax, ct0.y0.atan2(ct0.x0), ct1.y0.atan2(ct1.x0), !clockwise,
                );
            }
            // draw the two corners and the ring
            else {
                if crEnd > 0.0 {
                    ctx.arc(cx + ct0.cx, cy + ct0.cy, crEnd, ct0.y0.atan2(ct0.x0), ct0.y1.atan2(ct0.x1), !clockwise);
                }
                ctx.arc(
                    cx, cy, innerRadius, (ct0.cy + ct0.y1).atan2(ct0.cx + ct0.x1),
                    (ct1.cy + ct1.y1).atan2(ct1.cx + ct1.x1), clockwise,
                );
                if crStart > 0.0 {
                    ctx.arc(
                        cx + ct1.cx, cy + ct1.cy, crStart, ct1.y1.atan2(ct1.x1), ct1.y0.atan2(ct1.x0), !clockwise,
                    );
                }
            }
        }
        // the inner ring is just a circular arc
        else {
            // FIXME: if no lineTo, svg renderer will perform an abnormal drawing behavior.
            ctx.lineTo(cx + xire, cy + yire);

            ctx.arc(cx, cy, innerRadius, endAngle, startAngle, clockwise);
        }
    }

    ctx.closePath();
}
