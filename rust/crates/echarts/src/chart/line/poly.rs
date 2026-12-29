// Ported from echarts/src/chart/line/poly.ts — keep in sync with upstream
//! Poly path support NaN point

use jsvalue::Value;
use zrender::core::curve::{cubicAt, cubicRootAt};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::{PathProxy, CMD};
use zrender::graphic::shape::{BuildOptions, FlatPoints};
use zrender::El;

use super::helper::isPointIllegal;

#[derive(Clone, Copy, PartialEq)]
enum Monotone {
    X,
    Y,
    None,
}

fn monotone(value: &Value) -> Monotone {
    match value.as_str() {
        Some("x") => Monotone::X,
        Some("y") => Monotone::Y,
        _ => Monotone::None,
    }
}

/// Draw smoothed line in non-monotone, in may cause undesired curve in extreme
/// situations. This should be used when points are non-monotone neither in x or
/// y dimension.
fn drawSegment(
    ctx: &mut PathProxy, points: &[f64], start: isize, segLen: usize, allLen: usize, dir: isize, smooth: f64,
    smoothMonotone: Monotone, connectNulls: bool,
) -> usize {
    // Undefined behind the ends, which is illegal, too.
    let pointAt = |idx: isize| {
        let at = |i: isize| usize::try_from(i).ok().and_then(|i| points.get(i)).copied().unwrap_or(f64::NAN);
        [at(idx * 2), at(idx * 2 + 1)]
    };
    let [mut prevX, mut prevY] = [f64::NAN; 2];
    let [mut cpx0, mut cpy0] = [f64::NAN; 2];
    let mut idx = start;
    let mut k = 0;
    while k < segLen {
        let [mut x, mut y] = pointAt(idx);

        if idx >= allLen as isize || idx < 0 {
            break;
        }
        if isPointIllegal(x, y) {
            if connectNulls {
                idx += dir;
                k += 1;
                continue;
            }
            break;
        }

        if idx == start {
            if dir > 0 {
                ctx.moveTo(x, y);
            } else {
                ctx.lineTo(x, y);
            }
            cpx0 = x;
            cpy0 = y;
        } else {
            let mut dx = x - prevX;
            let mut dy = y - prevY;

            // Ignore tiny segment.
            if (dx * dx + dy * dy) < 0.5 {
                idx += dir;
                k += 1;
                continue;
            }

            if smooth > 0.0 {
                let mut nextIdx = idx + dir;
                let [mut nextX, mut nextY] = pointAt(nextIdx);
                // Ignore duplicate point
                while nextX == x && nextY == y && k < segLen {
                    k += 1;
                    nextIdx += dir;
                    idx += dir;
                    [nextX, nextY] = pointAt(nextIdx);
                    [x, y] = pointAt(idx);
                    dx = x - prevX;
                    dy = y - prevY;
                }
                let _ = (dx, dy);

                let mut tmpK = k + 1;
                if connectNulls {
                    // Find next point not null
                    while isPointIllegal(nextX, nextY) && tmpK < segLen {
                        tmpK += 1;
                        nextIdx += dir;
                        [nextX, nextY] = pointAt(nextIdx);
                    }
                }

                let cpx1;
                let cpy1;
                let [mut nextCpx0, mut nextCpy0] = [f64::NAN; 2];
                // Is last point
                if tmpK >= segLen || isPointIllegal(nextX, nextY) {
                    cpx1 = x;
                    cpy1 = y;
                } else {
                    let vx = nextX - prevX;
                    let vy = nextY - prevY;

                    let dx0 = x - prevX;
                    let dx1 = nextX - x;
                    let dy0 = y - prevY;
                    let dy1 = nextY - y;
                    match smoothMonotone {
                        Monotone::X => {
                            let lenPrevSeg = dx0.abs();
                            let lenNextSeg = dx1.abs();
                            let dir = if vx > 0.0 { 1.0 } else { -1.0 };
                            cpx1 = x - dir * lenPrevSeg * smooth;
                            cpy1 = y;
                            nextCpx0 = x + dir * lenNextSeg * smooth;
                            nextCpy0 = y;
                        }
                        Monotone::Y => {
                            let lenPrevSeg = dy0.abs();
                            let lenNextSeg = dy1.abs();
                            let dir = if vy > 0.0 { 1.0 } else { -1.0 };
                            cpx1 = x;
                            cpy1 = y - dir * lenPrevSeg * smooth;
                            nextCpx0 = x;
                            nextCpy0 = y + dir * lenNextSeg * smooth;
                        }
                        Monotone::None => {
                            let lenPrevSeg = (dx0 * dx0 + dy0 * dy0).sqrt();
                            let lenNextSeg = (dx1 * dx1 + dy1 * dy1).sqrt();

                            // Use ratio of seg length
                            let ratioNextSeg = lenNextSeg / (lenNextSeg + lenPrevSeg);

                            // cp0 of next segment
                            nextCpx0 = x + vx * smooth * ratioNextSeg;
                            nextCpy0 = y + vy * smooth * ratioNextSeg;

                            // Smooth constraint between point and next point.
                            // Avoid exceeding extreme after smoothing.
                            nextCpx0 = mathMin(nextCpx0, mathMax(nextX, x));
                            nextCpy0 = mathMin(nextCpy0, mathMax(nextY, y));
                            nextCpx0 = mathMax(nextCpx0, mathMin(nextX, x));
                            nextCpy0 = mathMax(nextCpy0, mathMin(nextY, y));
                            // Reclaculate cp1 based on the adjusted cp0 of next seg.
                            let vx = nextCpx0 - x;
                            let vy = nextCpy0 - y;

                            let mut cp1 = [x - vx * lenPrevSeg / lenNextSeg, y - vy * lenPrevSeg / lenNextSeg];

                            // Smooth constraint between point and prev point.
                            // Avoid exceeding extreme after smoothing.
                            cp1 = [mathMin(cp1[0], mathMax(prevX, x)), mathMin(cp1[1], mathMax(prevY, y))];
                            cp1 = [mathMax(cp1[0], mathMin(prevX, x)), mathMax(cp1[1], mathMin(prevY, y))];
                            [cpx1, cpy1] = cp1;

                            // Adjust next cp0 again.
                            let vx = x - cpx1;
                            let vy = y - cpy1;
                            nextCpx0 = x + vx * lenNextSeg / lenPrevSeg;
                            nextCpy0 = y + vy * lenNextSeg / lenPrevSeg;
                        }
                    }
                }

                ctx.bezierCurveTo(cpx0, cpy0, cpx1, cpy1, x, y);

                cpx0 = nextCpx0;
                cpy0 = nextCpy0;
            } else {
                ctx.lineTo(x, y);
            }
        }

        prevX = x;
        prevY = y;
        idx += dir;
        k += 1;
    }

    k
}

/// The first point and the count of the points to draw
fn range(points: &[f64], connectNulls: bool) -> [usize; 2] {
    let mut i = 0;
    let mut len = points.len() / 2;
    if connectNulls {
        // Must remove first and last null values avoid draw error in polygon
        while len > 0 && isPointIllegal(points[len * 2 - 2], points[len * 2 - 1]) {
            len -= 1;
        }
        while i < len && isPointIllegal(points[i * 2], points[i * 2 + 1]) {
            i += 1;
        }
    }
    [i, len]
}

zrender::shape! {
    /// upstream: `ECPolyline`
    ECPolylineShape, "ec-polyline" {
        points: FlatPoints = FlatPoints::default(),
        smooth: f64 = 0.0,
        smoothConstraint: bool = true,
        /// 'x' | 'y' | 'none'
        smoothMonotone: Value = Value::Undefined,
        connectNulls: bool = false,
        /// The points before they are turned into steps, if this is a step line. Set by `LineView`.
        __points: Option<FlatPoints> = None,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let points = &self.points;
            let [mut i, len] = range(points, self.connectNulls);
            let smoothMonotone = monotone(&self.smoothMonotone);

            // const result = getBoundingBox(points, shape.smoothConstraint);

            while i < len {
                i += drawSegment(
                    ctx, points, i as isize, len, len,
                    1,
                    self.smooth,
                    smoothMonotone, self.connectNulls
                ) + 1;
            }
        }
    }
}

/// upstream: `ECPolyline['getPointOn']`. `isDimX`: `dim === 'x'`
pub fn getPointOn(polyline: &El, xOrY: f64, isDimX: bool) -> Option<[f64; 2]> {
    // Upstream uses the path as it has been built last.
    polyline.withPresentPath(|path| getPointOnPath(&path.data, xOrY, isDimX))?
}

fn getPointOnPath(data: &[f64], xOrY: f64, isDimX: bool) -> Option<[f64; 2]> {
    let [mut x0, mut y0] = [f64::NAN; 2];

    let mut i = 0;
    while i < data.len() {
        let cmd = data[i];
        i += 1;
        if cmd == CMD::M {
            [x0, y0] = [data[i], data[i + 1]];
            i += 2;
        } else if cmd == CMD::L {
            let [x, y] = [data[i], data[i + 1]];
            i += 2;
            let t = if isDimX { (xOrY - x0) / (x - x0) } else { (xOrY - y0) / (y - y0) };
            if (0.0..=1.0).contains(&t) {
                let val = if isDimX { (y - y0) * t + y0 } else { (x - x0) * t + x0 };
                return Some(if isDimX { [xOrY, val] } else { [val, xOrY] });
            }
            [x0, y0] = [x, y];
        } else if cmd == CMD::C {
            let [x, y, x2, y2, x3, y3] = std::array::from_fn(|j| data[i + j]);
            i += 6;

            let mut roots = [0.0; 3];
            let nRoot = if isDimX {
                cubicRootAt(x0, x, x2, x3, xOrY, &mut roots)
            } else {
                cubicRootAt(y0, y, y2, y3, xOrY, &mut roots)
            };
            if let Some(t) = roots[..nRoot].iter().copied().find(|t| (0.0..=1.0).contains(t)) {
                let val = if isDimX { cubicAt(y0, y, y2, y3, t) } else { cubicAt(x0, x, x2, x3, t) };
                return Some(if isDimX { [xOrY, val] } else { [val, xOrY] });
            }

            [x0, y0] = [x3, y3];
        }
    }
    None
}

zrender::shape! {
    /// upstream: `ECPolygon`
    ECPolygonShape, "ec-polygon" {
        points: FlatPoints = FlatPoints::default(),
        smooth: f64 = 0.0,
        smoothConstraint: bool = true,
        /// 'x' | 'y' | 'none'
        smoothMonotone: Value = Value::Undefined,
        connectNulls: bool = false,
        // Offset between stacked base points and points
        stackedOnPoints: FlatPoints = FlatPoints::default(),
        stackedOnSmooth: f64 = 0.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let points = &self.points;
            let stackedOnPoints = &self.stackedOnPoints;

            let [mut i, len] = range(points, self.connectNulls);
            let smoothMonotone = monotone(&self.smoothMonotone);

            while i < len {
                let k = drawSegment(
                    ctx, points, i as isize, len, len,
                    1,
                    self.smooth,
                    smoothMonotone, self.connectNulls
                );
                drawSegment(
                    ctx, stackedOnPoints, (i + k) as isize - 1, k, len,
                    -1,
                    self.stackedOnSmooth,
                    smoothMonotone, self.connectNulls
                );
                i += k + 1;

                ctx.closePath();
            }
        }
    }
}
