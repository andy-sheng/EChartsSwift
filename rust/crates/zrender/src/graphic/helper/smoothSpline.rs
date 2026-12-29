// Ported from zrender/src/graphic/helper/smoothSpline.ts — keep in sync with upstream
//! Catmull-Rom spline 插值折线

use crate::core::vector::{distance as v2Distance, VectorArray};

fn interpolate(p0: f64, p1: f64, p2: f64, p3: f64, t: f64, t2: f64, t3: f64) -> f64 {
    let v0 = (p2 - p0) * 0.5;
    let v1 = (p3 - p1) * 0.5;
    (2.0 * (p1 - p2) + v0 + v1) * t3 + (-3.0 * (p1 - p2) - 2.0 * v0 - v1) * t2 + v0 * t + p1
}

pub fn smoothSpline(points: &[VectorArray], isLoop: bool) -> Vec<VectorArray> {
    let len = points.len();
    if len == 0 {
        return Vec::new();
    }

    let distance: f64 = points.windows(2).map(|p| v2Distance(p[0], p[1])).sum();
    let segs = (distance / 2.0).max(len as f64);

    let mut ret = Vec::new();
    let mut i = 0.0;
    while i < segs {
        let pos = i / (segs - 1.0) * if isLoop { len as f64 } else { len as f64 - 1.0 };
        // One point: 0 / 0. upstream reads points[NaN] and fails.
        let pos = if pos.is_nan() { 0.0 } else { pos };
        let idx = pos.floor() as usize;
        let w = pos - idx as f64;

        let p1 = points[idx % len];
        let (p0, p2, p3) = if !isLoop {
            (
                points[idx.saturating_sub(1).min(len - 1)],
                points[(idx + 1).min(len - 1)],
                points[(idx + 2).min(len - 1)],
            )
        } else {
            (points[(idx + len - 1) % len], points[(idx + 1) % len], points[(idx + 2) % len])
        };

        let w2 = w * w;
        let w3 = w * w2;
        ret.push([
            interpolate(p0[0], p1[0], p2[0], p3[0], w, w2, w3),
            interpolate(p0[1], p1[1], p2[1], p3[1], w, w2, w3),
        ]);
        i += 1.0;
    }
    ret
}
