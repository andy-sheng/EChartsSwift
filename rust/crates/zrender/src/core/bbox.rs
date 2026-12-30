// Ported from zrender/src/core/bbox.ts — keep in sync with upstream
//! Every function returns `(min, max)`.

use super::curve;
use super::jsMath::{max as mathMax, min as mathMin};
use super::vector::{self as vec2, VectorArray};
use std::f64::consts::PI;

const PI2: f64 = PI * 2.0;

type MinMax = (VectorArray, VectorArray);

/// 从顶点数组中计算出最小包围盒
pub fn fromPoints(points: &[VectorArray]) -> Option<MinMax> {
    let first = *points.first()?;
    Some(points[1..].iter().fold((first, first), |(min, max), p| (vec2::min(min, *p), vec2::max(max, *p))))
}

pub fn fromLine(x0: f64, y0: f64, x1: f64, y1: f64) -> MinMax {
    ([mathMin(x0, x1), mathMin(y0, y1)], [mathMax(x0, x1), mathMax(y0, y1)])
}

/// 从三阶贝塞尔曲线(p0, p1, p2, p3)中计算出最小包围盒
pub fn fromCubic(x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) -> MinMax {
    let dim = |p0: f64, p1: f64, p2: f64, p3: f64| {
        let mut extrema = [0.0; 2];
        let n = curve::cubicExtrema(p0, p1, p2, p3, &mut extrema);
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for t in &extrema[..n] {
            let x = curve::cubicAt(p0, p1, p2, p3, *t);
            min = mathMin(x, min);
            max = mathMax(x, max);
        }
        (mathMin(p3, mathMin(p0, min)), mathMax(p3, mathMax(p0, max)))
    };
    let (minX, maxX) = dim(x0, x1, x2, x3);
    let (minY, maxY) = dim(y0, y1, y2, y3);
    ([minX, minY], [maxX, maxY])
}

/// 从二阶贝塞尔曲线(p0, p1, p2)中计算出最小包围盒
pub fn fromQuadratic(x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> MinMax {
    // Find extremities, where derivative in x dim or y dim is zero
    let tx = mathMax(mathMin(curve::quadraticExtremum(x0, x1, x2), 1.0), 0.0);
    let ty = mathMax(mathMin(curve::quadraticExtremum(y0, y1, y2), 1.0), 0.0);

    let x = curve::quadraticAt(x0, x1, x2, tx);
    let y = curve::quadraticAt(y0, y1, y2, ty);

    (
        [mathMin(mathMin(x0, x2), x), mathMin(mathMin(y0, y2), y)],
        [mathMax(mathMax(x0, x2), x), mathMax(mathMax(y0, y2), y)],
    )
}

/// 从圆弧中计算出最小包围盒
pub fn fromArc(
    x: f64, y: f64, rx: f64, ry: f64, mut startAngle: f64, mut endAngle: f64, anticlockwise: bool,
) -> MinMax {
    let diff = (startAngle - endAngle).abs();

    if diff % PI2 < 1e-4 && diff > 1e-4 {
        // Is a circle
        return ([x - rx, y - ry], [x + rx, y + ry]);
    }

    let at = |angle: f64| [angle.cos() * rx + x, angle.sin() * ry + y];
    let start = at(startAngle);
    let end = at(endAngle);

    let mut min = vec2::min(start, end);
    let mut max = vec2::max(start, end);

    // Thresh to [0, Math.PI * 2]
    startAngle %= PI2;
    if startAngle < 0.0 {
        startAngle += PI2;
    }
    endAngle %= PI2;
    if endAngle < 0.0 {
        endAngle += PI2;
    }

    if startAngle > endAngle && !anticlockwise {
        endAngle += PI2;
    } else if startAngle < endAngle && anticlockwise {
        startAngle += PI2;
    }
    if anticlockwise {
        std::mem::swap(&mut startAngle, &mut endAngle);
    }

    // const number = 0;
    // const step = (anticlockwise ? -Math.PI : Math.PI) / 2;
    let mut angle = 0.0;
    while angle < endAngle {
        if angle > startAngle {
            let extremity = at(angle);
            min = vec2::min(extremity, min);
            max = vec2::max(extremity, max);
        }
        angle += PI / 2.0;
    }
    (min, max)
}
