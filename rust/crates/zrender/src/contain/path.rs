// Ported from zrender/src/contain/path.ts — keep in sync with upstream

use super::{arc, cubic, line, quadratic, windingLine};
use crate::core::{curve, PathProxy, Reader, CMD};
use std::f64::consts::PI;

const PI2: f64 = PI * 2.0;

const EPSILON: f64 = 1e-4;

fn isAroundEqual(a: f64, b: f64) -> bool {
    (a - b).abs() < EPSILON
}

/// `value || 0`
fn orZero(value: f64) -> f64 {
    if value.is_nan() { 0.0 } else { value }
}

fn windingCubic(
    x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64, x: f64, y: f64,
) -> f64 {
    // Quick reject
    if (y > y0 && y > y1 && y > y2 && y > y3) || (y < y0 && y < y1 && y < y2 && y < y3) {
        return 0.0;
    }
    let mut roots = [-1.0; 3];
    let nRoots = curve::cubicRootAt(y0, y1, y2, y3, y, &mut roots);
    let mut w = 0.0;
    // Without an extremum the first member is used all the same. Upstream keeps the array for all curves, so it has the
    // extremum of an earlier one then. Any value in the unit interval gives the direction of a monotone curve, but not
    // the initial -1 of upstream.
    let mut extrema = [0.5; 2];
    let mut nExtrema = None;
    let mut y0_ = f64::NAN;
    let mut y1_ = f64::NAN;
    for &t in &roots[..nRoots] {
        // Avoid winding error when intersection point is the connect point of two line of polygon
        let unit = if t == 0.0 || t == 1.0 { 0.5 } else { 1.0 };

        let x_ = curve::cubicAt(x0, x1, x2, x3, t);
        if x_ < x {
            // Quick reject
            continue;
        }
        let n = *nExtrema.get_or_insert_with(|| {
            let n = curve::cubicExtrema(y0, y1, y2, y3, &mut extrema);
            if extrema[1] < extrema[0] && n > 1 {
                extrema.swap(0, 1);
            }
            y0_ = curve::cubicAt(y0, y1, y2, y3, extrema[0]);
            if n > 1 {
                y1_ = curve::cubicAt(y0, y1, y2, y3, extrema[1]);
            }
            n
        });
        let up = if n == 2 {
            // 分成三段单调函数
            if t < extrema[0] {
                y0_ < y0
            } else if t < extrema[1] {
                y1_ < y0_
            } else {
                y3 < y1_
            }
        }
        // 分成两段单调函数
        else if t < extrema[0] {
            y0_ < y0
        } else {
            y3 < y0_
        };
        w += if up { unit } else { -unit };
    }
    w
}

fn windingQuadratic(x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) -> f64 {
    // Quick reject
    if (y > y0 && y > y1 && y > y2) || (y < y0 && y < y1 && y < y2) {
        return 0.0;
    }
    let mut roots = [-1.0; 3];
    let nRoots = curve::quadraticRootAt(y0, y1, y2, y, &mut roots);
    if nRoots == 0 {
        return 0.0;
    }
    // Remove one endpoint.
    let unitOf = |root: f64| if root == 0.0 || root == 1.0 { 0.5 } else { 1.0 };
    let t = curve::quadraticExtremum(y0, y1, y2);
    if (0.0..=1.0).contains(&t) {
        let mut w = 0.0;
        let y_ = curve::quadraticAt(y0, y1, y2, t);
        for &root in &roots[..nRoots] {
            let unit = unitOf(root);
            let x_ = curve::quadraticAt(x0, x1, x2, root);
            if x_ < x {
                // Quick reject
                continue;
            }
            let up = if root < t { y_ < y0 } else { y2 < y_ };
            w += if up { unit } else { -unit };
        }
        w
    } else {
        let unit = unitOf(roots[0]);
        let x_ = curve::quadraticAt(x0, x1, x2, roots[0]);
        if x_ < x {
            // Quick reject
            return 0.0;
        }
        if y2 < y0 { unit } else { -unit }
    }
}

// TODO
// Arc 旋转
// startAngle, endAngle has been normalized by normalizeArcAngles
fn windingArc(
    cx: f64, cy: f64, r: f64, mut startAngle: f64, mut endAngle: f64, anticlockwise: bool, x: f64, mut y: f64,
) -> f64 {
    y -= cy;
    if y > r || y < -r {
        return 0.0;
    }
    let tmp = (r * r - y * y).sqrt();
    let roots = [-tmp, tmp];

    let dTheta = (startAngle - endAngle).abs();
    if dTheta < 1e-4 {
        return 0.0;
    }
    let dir = if anticlockwise { 1.0 } else { -1.0 };
    if dTheta >= PI2 - 1e-4 {
        // Is a circle
        return if x >= roots[0] + cx && x <= roots[1] + cx { dir } else { 0.0 };
    }

    if startAngle > endAngle {
        // Swap, make sure startAngle is smaller than endAngle.
        std::mem::swap(&mut startAngle, &mut endAngle);
    }
    // endAngle - startAngle is normalized to 0 - 2*PI.
    // So following will normalize them to 0 - 4*PI
    if startAngle < 0.0 {
        startAngle += PI2;
        endAngle += PI2;
    }

    let mut w = 0.0;
    for x_ in roots {
        if x_ + cx > x {
            let mut angle = y.atan2(x_);
            if angle < 0.0 {
                angle += PI2;
            }
            if (angle >= startAngle && angle <= endAngle) || (angle + PI2 >= startAngle && angle + PI2 <= endAngle) {
                w += if angle > PI / 2.0 && angle < PI * 1.5 { -dir } else { dir };
            }
        }
    }
    w
}

fn containPath(path: &PathProxy, lineWidth: f64, isStroke: bool, x: f64, y: f64) -> bool {
    let mut d = Reader::new(&path.data);
    let mut w = 0.0;
    let (mut xi, mut yi, mut x0, mut y0) = (0.0, 0.0, 0.0, 0.0);

    while let Some(cmd) = d.command() {
        let isFirst = d.i == 1;
        // Begin a new subpath
        if cmd == CMD::M && !isFirst {
            // Close previous subpath
            if !isStroke {
                w += windingLine(xi, yi, x0, y0, x, y);
            }
            // 如果被任何一个 subpath 包含
            // if (w !== 0) {
            //     return true;
            // }
        }

        if isFirst {
            // 如果第一个命令是 L, C, Q
            // 则 previous point 同绘制命令的第一个 point
            //
            // 第一个命令为 Arc 的情况下会在后面特殊处理
            (xi, yi) = d.peek();
            (x0, y0) = (xi, yi);
        }

        if cmd == CMD::M {
            // moveTo 命令重新创建一个新的 subpath, 并且更新新的起点
            // 在 closePath 的时候使用
            [x0, y0] = d.take();
            (xi, yi) = (x0, y0);
        } else if cmd == CMD::L {
            let [x1, y1] = d.take();
            if isStroke {
                if line::containStroke(xi, yi, x1, y1, lineWidth, x, y) {
                    return true;
                }
            } else {
                // NOTE 在第一个命令为 L, C, Q 的时候会计算出 NaN
                w += orZero(windingLine(xi, yi, x1, y1, x, y));
            }
            (xi, yi) = (x1, y1);
        } else if cmd == CMD::C {
            let [x1, y1, x2, y2, x3, y3] = d.take();
            if isStroke {
                if cubic::containStroke(xi, yi, x1, y1, x2, y2, x3, y3, lineWidth, x, y) {
                    return true;
                }
            } else {
                w += orZero(windingCubic(xi, yi, x1, y1, x2, y2, x3, y3, x, y));
            }
            (xi, yi) = (x3, y3);
        } else if cmd == CMD::Q {
            let [x1, y1, x2, y2] = d.take();
            if isStroke {
                if quadratic::containStroke(xi, yi, x1, y1, x2, y2, lineWidth, x, y) {
                    return true;
                }
            } else {
                w += orZero(windingQuadratic(xi, yi, x1, y1, x2, y2, x, y));
            }
            (xi, yi) = (x2, y2);
        } else if cmd == CMD::A {
            // TODO Arc 判断的开销比较大
            // TODO Arc 旋转
            let [cx, cy, rx, ry, theta, dTheta, _, clockwise] = d.take();
            let anticlockwise = clockwise != 1.0;
            let x1 = theta.cos() * rx + cx;
            let y1 = theta.sin() * ry + cy;
            // 不是直接使用 arc 命令
            if !isFirst {
                w += windingLine(xi, yi, x1, y1, x, y);
            } else {
                // 第一个命令起点还未定义
                (x0, y0) = (x1, y1);
            }
            // zr 使用scale来模拟椭圆, 这里也对x做一定的缩放
            let _x = (x - cx) * ry / rx + cx;
            if isStroke {
                if arc::containStroke(cx, cy, ry, theta, theta + dTheta, anticlockwise, lineWidth, _x, y) {
                    return true;
                }
            } else {
                w += windingArc(cx, cy, ry, theta, theta + dTheta, anticlockwise, _x, y);
            }
            xi = (theta + dTheta).cos() * rx + cx;
            yi = (theta + dTheta).sin() * ry + cy;
        } else if cmd == CMD::R {
            let [rectX, rectY, width, height] = d.take();
            (x0, y0, xi, yi) = (rectX, rectY, rectX, rectY);
            let x1 = x0 + width;
            let y1 = y0 + height;
            if isStroke {
                if line::containStroke(x0, y0, x1, y0, lineWidth, x, y)
                    || line::containStroke(x1, y0, x1, y1, lineWidth, x, y)
                    || line::containStroke(x1, y1, x0, y1, lineWidth, x, y)
                    || line::containStroke(x0, y1, x0, y0, lineWidth, x, y)
                {
                    return true;
                }
            } else {
                // FIXME Clockwise ?
                w += windingLine(x1, y0, x1, y1, x, y);
                w += windingLine(x0, y1, x0, y0, x, y);
            }
        } else if cmd == CMD::Z {
            if isStroke {
                if line::containStroke(xi, yi, x0, y0, lineWidth, x, y) {
                    return true;
                }
            } else {
                // Close a subpath
                w += windingLine(xi, yi, x0, y0, x, y);
                // 如果被任何一个 subpath 包含
                // FIXME subpaths may overlap
                // if (w !== 0) {
                //     return true;
                // }
            }
            (xi, yi) = (x0, y0);
        }
    }
    if !isStroke && !isAroundEqual(yi, y0) {
        w += orZero(windingLine(xi, yi, x0, y0, x, y));
    }
    w != 0.0
}

pub fn contain(pathProxy: &PathProxy, x: f64, y: f64) -> bool {
    containPath(pathProxy, 0.0, false, x, y)
}

pub fn containStroke(pathProxy: &PathProxy, lineWidth: f64, x: f64, y: f64) -> bool {
    containPath(pathProxy, lineWidth, true, x, y)
}
