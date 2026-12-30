// Ported from zrender/src/core/curve.ts — keep in sync with upstream
//! 曲线辅助模块

use super::vector::{distSquare as v2DistSquare, VectorArray};

const EPSILON: f64 = 1e-8;
const EPSILON_NUMERIC: f64 = 1e-4;

const ONE_THIRD: f64 = 1.0 / 3.0;

fn isAroundZero(val: f64) -> bool {
    val > -EPSILON && val < EPSILON
}
fn isNotAroundZero(val: f64) -> bool {
    !(-EPSILON..=EPSILON).contains(&val) && !val.is_nan()
}
fn isInUnit(t: f64) -> bool {
    (0.0..=1.0).contains(&t)
}

/// 计算三次贝塞尔值
pub fn cubicAt(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let onet = 1.0 - t;
    onet * onet * (onet * p0 + 3.0 * t * p1) + t * t * (t * p3 + 3.0 * onet * p2)
}

/// 计算三次贝塞尔导数值
pub fn cubicDerivativeAt(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let onet = 1.0 - t;
    3.0 * (((p1 - p0) * onet + 2.0 * (p2 - p1) * t) * onet + (p3 - p2) * t * t)
}

/// 计算三次贝塞尔方程根，使用盛金公式
///
/// Returns the number of the roots. As upstream, `roots[0]` can be written although the number is 0.
pub fn cubicRootAt(p0: f64, p1: f64, p2: f64, p3: f64, val: f64, roots: &mut [f64; 3]) -> usize {
    // Evaluate roots of cubic functions
    let a = p3 + 3.0 * (p1 - p2) - p0;
    let b = 3.0 * (p2 - p1 * 2.0 + p0);
    let c = 3.0 * (p1 - p0);
    let d = p0 - val;

    let A = b * b - 3.0 * a * c;
    let B = b * c - 9.0 * a * d;
    let C = c * c - 3.0 * b * d;

    let mut n = 0;
    let mut push = |t: f64| {
        if isInUnit(t) {
            roots[n] = t;
            n += 1;
        }
    };

    if isAroundZero(A) && isAroundZero(B) {
        if isAroundZero(b) {
            roots[0] = 0.0;
        } else {
            push(-c / b); //t1, t2, t3, b is not zero
        }
    } else {
        let disc = B * B - 4.0 * A * C;

        if isAroundZero(disc) {
            let K = B / A;
            push(-b / a + K); // t1, a is not zero
            push(-K / 2.0); // t2, t3
        } else if disc > 0.0 {
            let discSqrt = disc.sqrt();
            let mut Y1 = A * b + 1.5 * a * (-B + discSqrt);
            let mut Y2 = A * b + 1.5 * a * (-B - discSqrt);
            Y1 = if Y1 < 0.0 { -(-Y1).powf(ONE_THIRD) } else { Y1.powf(ONE_THIRD) };
            Y2 = if Y2 < 0.0 { -(-Y2).powf(ONE_THIRD) } else { Y2.powf(ONE_THIRD) };
            push((-b - (Y1 + Y2)) / (3.0 * a));
        } else {
            let T = (2.0 * A * b - 3.0 * a * B) / (2.0 * (A * A * A).sqrt());
            let theta = T.acos() / 3.0;
            let ASqrt = A.sqrt();
            let tmp = theta.cos();
            let THREE_SQRT = 3f64.sqrt();

            push((-b - 2.0 * ASqrt * tmp) / (3.0 * a));
            push((-b + ASqrt * (tmp + THREE_SQRT * theta.sin())) / (3.0 * a));
            push((-b + ASqrt * (tmp - THREE_SQRT * theta.sin())) / (3.0 * a));
        }
    }
    n
}

/// 计算三次贝塞尔方程极限值的位置
///
/// Returns 有效数目. As upstream, `extrema[0]` can be written although the number is 0.
pub fn cubicExtrema(p0: f64, p1: f64, p2: f64, p3: f64, extrema: &mut [f64; 2]) -> usize {
    let b = 6.0 * p2 - 12.0 * p1 + 6.0 * p0;
    let a = 9.0 * p1 + 3.0 * p3 - 3.0 * p0 - 9.0 * p2;
    let c = 3.0 * p1 - 3.0 * p0;

    let mut n = 0;
    let mut push = |t: f64| {
        if isInUnit(t) {
            extrema[n] = t;
            n += 1;
        }
    };
    if isAroundZero(a) {
        if isNotAroundZero(b) {
            push(-c / b);
        }
    } else {
        let disc = b * b - 4.0 * a * c;
        if isAroundZero(disc) {
            extrema[0] = -b / (2.0 * a);
        } else if disc > 0.0 {
            let discSqrt = disc.sqrt();
            push((-b + discSqrt) / (2.0 * a));
            push((-b - discSqrt) / (2.0 * a));
        }
    }
    n
}

/// 细分三次贝塞尔曲线
pub fn cubicSubdivide(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> [f64; 8] {
    let p01 = (p1 - p0) * t + p0;
    let p12 = (p2 - p1) * t + p1;
    let p23 = (p3 - p2) * t + p2;

    let p012 = (p12 - p01) * t + p01;
    let p123 = (p23 - p12) * t + p12;

    let p0123 = (p123 - p012) * t + p012;
    // Seg0, Seg1
    [p0, p01, p012, p0123, p0123, p123, p23, p3]
}

/// What `cubicProjectPoint` and `quadraticProjectPoint` have in common. Returns the distance and the `t` of the
/// nearest point.
fn projectPoint(at: impl Fn(f64) -> VectorArray, point: VectorArray) -> (f64, f64) {
    // http://pomax.github.io/bezierinfo/#projections
    // NaN if no distance is a number, where upstream has undefined.
    let mut t = f64::NAN;
    let mut interval = 0.005;
    let mut d = f64::INFINITY;

    // 先粗略估计一下可能的最小距离的 t 值
    // PENDING
    let mut _t = 0.0;
    while _t < 1.0 {
        let d1 = v2DistSquare(point, at(_t));
        if d1 < d {
            t = _t;
            d = d1;
        }
        _t += 0.05;
    }
    d = f64::INFINITY;

    // At most 32 iteration
    for _ in 0..32 {
        if interval < EPSILON_NUMERIC {
            break;
        }
        let prev = t - interval;
        let next = t + interval;
        // t - interval
        let d1 = v2DistSquare(at(prev), point);
        if prev >= 0.0 && d1 < d {
            t = prev;
            d = d1;
        } else {
            // t + interval
            let d2 = v2DistSquare(at(next), point);
            if next <= 1.0 && d2 < d {
                t = next;
                d = d2;
            } else {
                interval *= 0.5;
            }
        }
    }
    (d.sqrt(), t)
}

/// 投射点到三次贝塞尔曲线上，返回投射距离和投射点。
/// 投射点有可能会有一个或者多个，这里只返回其中距离最短的一个。
pub fn cubicProjectPoint(
    x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64, x: f64, y: f64,
) -> (f64, VectorArray) {
    let at = |t| [cubicAt(x0, x1, x2, x3, t), cubicAt(y0, y1, y2, y3, t)];
    let (d, t) = projectPoint(at, [x, y]);
    (d, at(t))
}

fn curveLength(at: impl Fn(f64) -> VectorArray, start: VectorArray, iteration: usize) -> f64 {
    let [mut px, mut py] = start;
    let mut d = 0.0;
    let step = 1.0 / iteration as f64;
    for i in 1..=iteration {
        let [x, y] = at(i as f64 * step);
        let dx = x - px;
        let dy = y - py;
        d += (dx * dx + dy * dy).sqrt();
        px = x;
        py = y;
    }
    d
}

/// 计算三次贝塞尔曲线长度
pub fn cubicLength(
    x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64, iteration: usize,
) -> f64 {
    curveLength(|t| [cubicAt(x0, x1, x2, x3, t), cubicAt(y0, y1, y2, y3, t)], [x0, y0], iteration)
}

/// 计算二次方贝塞尔值
pub fn quadraticAt(p0: f64, p1: f64, p2: f64, t: f64) -> f64 {
    let onet = 1.0 - t;
    onet * (onet * p0 + 2.0 * t * p1) + t * t * p2
}

/// 计算二次方贝塞尔导数值
pub fn quadraticDerivativeAt(p0: f64, p1: f64, p2: f64, t: f64) -> f64 {
    2.0 * ((1.0 - t) * (p1 - p0) + t * (p2 - p1))
}

/// 计算二次方贝塞尔方程根
///
/// Returns 有效根数目
pub fn quadraticRootAt(p0: f64, p1: f64, p2: f64, val: f64, roots: &mut [f64; 3]) -> usize {
    let a = p0 - 2.0 * p1 + p2;
    let b = 2.0 * (p1 - p0);
    let c = p0 - val;

    let mut n = 0;
    let mut push = |t: f64| {
        if isInUnit(t) {
            roots[n] = t;
            n += 1;
        }
    };
    if isAroundZero(a) {
        if isNotAroundZero(b) {
            push(-c / b);
        }
    } else {
        let disc = b * b - 4.0 * a * c;
        if isAroundZero(disc) {
            push(-b / (2.0 * a));
        } else if disc > 0.0 {
            let discSqrt = disc.sqrt();
            push((-b + discSqrt) / (2.0 * a));
            push((-b - discSqrt) / (2.0 * a));
        }
    }
    n
}

/// 计算二次贝塞尔方程极限值
pub fn quadraticExtremum(p0: f64, p1: f64, p2: f64) -> f64 {
    let divider = p0 + p2 - 2.0 * p1;
    if divider == 0.0 {
        // p1 is center of p0 and p2
        0.5
    } else {
        (p0 - p1) / divider
    }
}

/// 细分二次贝塞尔曲线
pub fn quadraticSubdivide(p0: f64, p1: f64, p2: f64, t: f64) -> [f64; 6] {
    let p01 = (p1 - p0) * t + p0;
    let p12 = (p2 - p1) * t + p1;
    let p012 = (p12 - p01) * t + p01;
    // Seg0, Seg1
    [p0, p01, p012, p012, p12, p2]
}

/// 投射点到二次贝塞尔曲线上，返回投射距离和投射点。
/// 投射点有可能会有一个或者多个，这里只返回其中距离最短的一个。
pub fn quadraticProjectPoint(
    x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64,
) -> (f64, VectorArray) {
    let at = |t| [quadraticAt(x0, x1, x2, t), quadraticAt(y0, y1, y2, t)];
    let (d, t) = projectPoint(at, [x, y]);
    (d, at(t))
}

/// 计算二次贝塞尔曲线长度
pub fn quadraticLength(x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, iteration: usize) -> f64 {
    curveLength(|t| [quadraticAt(x0, x1, x2, t), quadraticAt(y0, y1, y2, t)], [x0, y0], iteration)
}
