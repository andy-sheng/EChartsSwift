// Ported from zrender/src/contain/polygon.ts — keep in sync with upstream

use super::windingLine;
use crate::core::vector::VectorArray;

const EPSILON: f64 = 1e-8;

fn isAroundEqual(a: f64, b: f64) -> bool {
    (a - b).abs() < EPSILON
}

pub fn contain(points: &[VectorArray], x: f64, y: f64) -> bool {
    let Some(&p0) = points.first() else { return false };
    let mut w = 0.0;
    let mut p = p0;

    for &p2 in &points[1..] {
        w += windingLine(p[0], p[1], p2[0], p2[1], x, y);
        p = p2;
    }

    // Close polygon
    if !isAroundEqual(p[0], p0[0]) || !isAroundEqual(p[1], p0[1]) {
        w += windingLine(p[0], p[1], p0[0], p0[1], x, y);
    }

    w != 0.0
}
