// Ported from zrender/src/contain/util.ts — keep in sync with upstream

use std::f64::consts::PI;

const PI2: f64 = PI * 2.0;

pub fn normalizeRadian(mut angle: f64) -> f64 {
    angle %= PI2;
    if angle < 0.0 {
        angle += PI2;
    }
    angle
}
