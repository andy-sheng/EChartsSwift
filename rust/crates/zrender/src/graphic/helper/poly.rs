// Ported from zrender/src/graphic/helper/poly.ts — keep in sync with upstream

use super::smoothBezier;
use crate::core::vector::VectorArray;
use crate::core::PathProxy;

pub fn buildPath(
    ctx: &mut PathProxy, points: &[VectorArray], smooth: f64, smoothConstraint: Option<[VectorArray; 2]>,
    closePath: bool,
) {
    if points.len() < 2 {
        return;
    }
    ctx.moveTo(points[0][0], points[0][1]);
    if smooth != 0.0 && !smooth.is_nan() {
        let controlPoints = smoothBezier(points, smooth, closePath, smoothConstraint);
        let len = points.len();
        for i in 0..(if closePath { len } else { len - 1 }) {
            let cp1 = controlPoints[i * 2];
            let cp2 = controlPoints[i * 2 + 1];
            let p = points[(i + 1) % len];
            ctx.bezierCurveTo(cp1[0], cp1[1], cp2[0], cp2[1], p[0], p[1]);
        }
    } else {
        for p in &points[1..] {
            ctx.lineTo(p[0], p[1]);
        }
    }

    if closePath {
        ctx.closePath();
    }
}
