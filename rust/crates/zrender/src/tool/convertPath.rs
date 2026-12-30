// Ported from zrender/src/tool/convertPath.ts — keep in sync with upstream

use crate::core::curve::cubicSubdivide;
use crate::core::jsMath::{max as mathMax, min as mathMin};
use crate::core::Reader;
use crate::core::{PathProxy, CMD};
use std::f64::consts::PI;

fn aroundEqual(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-5
}

#[derive(Default)]
struct Subpaths {
    bezierArrayGroups: Vec<Vec<f64>>,
    currentSubpath: Option<Vec<f64>>,
}

impl Subpaths {
    fn push(&mut self, data: &[f64]) {
        if let Some(currentSubpath) = &mut self.currentSubpath {
            currentSubpath.extend_from_slice(data);
        }
    }

    fn finishSubpath(&mut self) {
        // More than one M command
        self.bezierArrayGroups.extend(self.currentSubpath.take().filter(|subpath| subpath.len() > 2));
    }

    fn createNewSubpath(&mut self, x: f64, y: f64) {
        self.finishSubpath();
        self.currentSubpath = Some(vec![x, y]);
    }

    fn addLine(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        if !(aroundEqual(x0, x1) && aroundEqual(y0, y1)) {
            self.push(&[x0, y0, x1, y1, x1, y1]);
        }
    }

    fn addArc(&mut self, startAngle: f64, endAngle: f64, cx: f64, cy: f64, rx: f64, ry: f64) {
        // https://stackoverflow.com/questions/1734745/how-to-create-circle-with-b%C3%A9zier-curves
        let delta = (endAngle - startAngle).abs();
        let len = (delta / 4.0).tan() * 4.0 / 3.0;
        let dir = if endAngle < startAngle { -1.0 } else { 1.0 };

        let c1 = startAngle.cos();
        let s1 = startAngle.sin();
        let c2 = endAngle.cos();
        let s2 = endAngle.sin();

        let x1 = c1 * rx + cx;
        let y1 = s1 * ry + cy;

        let x4 = c2 * rx + cx;
        let y4 = s2 * ry + cy;

        let hx = rx * len * dir;
        let hy = ry * len * dir;
        self.push(&[
            // Move control points on tangent.
            x1 - hx * s1, y1 + hy * c1,
            x4 + hx * s2, y4 - hy * c2,
            x4, y4,
        ]);
    }
}

pub fn pathToBezierCurves(path: &PathProxy) -> Vec<Vec<f64>> {
    let mut data = Reader::new(&path.data);

    let mut subpaths = Subpaths::default();

    let mut xi = 0.0;
    let mut yi = 0.0;
    let mut x0 = 0.0;
    let mut y0 = 0.0;

    while let Some(cmd) = data.command() {
        let isFirst = data.i == 1;

        if isFirst {
            // 如果第一个命令是 L, C, Q
            // 则 previous point 同绘制命令的第一个 point
            // 第一个命令为 Arc 的情况下会在后面特殊处理
            (xi, yi) = data.peek();

            x0 = xi;
            y0 = yi;

            if cmd == CMD::L || cmd == CMD::C || cmd == CMD::Q {
                // Start point
                subpaths.currentSubpath = Some(vec![x0, y0]);
            }
        }

        match cmd {
            CMD::M => {
                // moveTo 命令重新创建一个新的 subpath, 并且更新新的起点
                // 在 closePath 的时候使用
                [x0, y0] = data.take();
                xi = x0;
                yi = y0;

                subpaths.createNewSubpath(x0, y0);
            }
            CMD::L => {
                let [x1, y1] = data.take();
                subpaths.addLine(xi, yi, x1, y1);
                xi = x1;
                yi = y1;
            }
            CMD::C => {
                let curve = data.take::<6>();
                subpaths.push(&curve);
                [.., xi, yi] = curve;
            }
            CMD::Q => {
                let [x1, y1, x2, y2] = data.take();
                subpaths.push(&[
                    // Convert quadratic to cubic
                    xi + 2.0 / 3.0 * (x1 - xi), yi + 2.0 / 3.0 * (y1 - yi),
                    x2 + 2.0 / 3.0 * (x1 - x2), y2 + 2.0 / 3.0 * (y1 - y2),
                    x2, y2,
                ]);
                xi = x2;
                yi = y2;
            }
            CMD::A => {
                // TODO Arc rotation
                let [cx, cy, rx, ry, startAngle, sweep, _, clockwise] = data.take();
                let endAngle = sweep + startAngle;
                let anticlockwise = clockwise == 0.0 || clockwise.is_nan();

                let x1 = startAngle.cos() * rx + cx;
                let y1 = startAngle.sin() * ry + cy;
                if isFirst {
                    // 直接使用 arc 命令
                    // 第一个命令起点还未定义
                    x0 = x1;
                    y0 = y1;
                    subpaths.createNewSubpath(x0, y0);
                } else {
                    // Connect a line between current point to arc start point.
                    subpaths.addLine(xi, yi, x1, y1);
                }

                xi = endAngle.cos() * rx + cx;
                yi = endAngle.sin() * ry + cy;

                let step = if anticlockwise { -1.0 } else { 1.0 } * PI / 2.0;

                let mut angle = startAngle;
                while if anticlockwise { angle > endAngle } else { angle < endAngle } {
                    let nextAngle =
                        if anticlockwise { mathMax(angle + step, endAngle) } else { mathMin(angle + step, endAngle) };
                    subpaths.addArc(angle, nextAngle, cx, cy, rx, ry);
                    angle += step;
                }
            }
            CMD::R => {
                let [x, y, width, height] = data.take();
                (x0, xi) = (x, x);
                (y0, yi) = (y, y);
                let x1 = x0 + width;
                let y1 = y0 + height;

                // rect is an individual path.
                subpaths.createNewSubpath(x1, y0);
                subpaths.addLine(x1, y0, x1, y1);
                subpaths.addLine(x1, y1, x0, y1);
                subpaths.addLine(x0, y1, x0, y0);
                subpaths.addLine(x0, y0, x1, y0);
            }
            CMD::Z => {
                subpaths.addLine(xi, yi, x0, y0);
                xi = x0;
                yi = y0;
            }
            _ => {}
        }
    }

    subpaths.finishSubpath();

    subpaths.bezierArrayGroups
}

fn adpativeBezier(
    x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64, out: &mut Vec<f64>, scale: f64,
) {
    // This bezier is used to simulates a line when converting path to beziers.
    if aroundEqual(x0, x1) && aroundEqual(y0, y1) && aroundEqual(x2, x3) && aroundEqual(y2, y3) {
        out.extend([x3, y3]);
        return;
    }

    let PIXEL_DISTANCE = 2.0 / scale;
    let PIXEL_DISTANCE_SQR = PIXEL_DISTANCE * PIXEL_DISTANCE;

    // Determine if curve is straight enough
    let mut dx = x3 - x0;
    let mut dy = y3 - y0;
    let d = (dx * dx + dy * dy).sqrt();
    dx /= d;
    dy /= d;

    let dx1 = x1 - x0;
    let dy1 = y1 - y0;
    let dx2 = x2 - x3;
    let dy2 = y2 - y3;

    let cp1LenSqr = dx1 * dx1 + dy1 * dy1;
    let cp2LenSqr = dx2 * dx2 + dy2 * dy2;

    if cp1LenSqr < PIXEL_DISTANCE_SQR && cp2LenSqr < PIXEL_DISTANCE_SQR
        // Not in upstream, which divides a point that is no number until the stack is full.
        || !(cp1LenSqr + cp2LenSqr).is_finite()
    {
        // Add small segment
        out.extend([x3, y3]);
        return;
    }

    // Project length of cp1
    let projLen1 = dx * dx1 + dy * dy1;
    // Project length of cp2
    let projLen2 = -dx * dx2 - dy * dy2;

    // Distance from cp1 to start-end line.
    let d1Sqr = cp1LenSqr - projLen1 * projLen1;
    // Distance from cp2 to start-end line.
    let d2Sqr = cp2LenSqr - projLen2 * projLen2;

    // IF the cp1 and cp2 is near to the start-line enough
    // We treat it straight enough
    if d1Sqr < PIXEL_DISTANCE_SQR && projLen1 >= 0.0 && d2Sqr < PIXEL_DISTANCE_SQR && projLen2 >= 0.0 {
        out.extend([x3, y3]);
        return;
    }

    // Subdivide
    let tmpSegX = cubicSubdivide(x0, x1, x2, x3, 0.5);
    let tmpSegY = cubicSubdivide(y0, y1, y2, y3, 0.5);

    adpativeBezier(
        tmpSegX[0], tmpSegY[0], tmpSegX[1], tmpSegY[1], tmpSegX[2], tmpSegY[2], tmpSegX[3], tmpSegY[3], out, scale,
    );
    adpativeBezier(
        tmpSegX[4], tmpSegY[4], tmpSegX[5], tmpSegY[5], tmpSegX[6], tmpSegY[6], tmpSegX[7], tmpSegY[7], out, scale,
    );
}

/// `scale`: 0 or NaN is 1.
pub fn pathToPolygons(path: &PathProxy, scale: f64) -> Vec<Vec<f64>> {
    // TODO Optimize simple case like path is polygon and rect?
    let bezierArrayGroups = pathToBezierCurves(path);

    let scale = if scale == 0.0 || scale.is_nan() { 1.0 } else { scale };

    let polygonOf = |beziers: &Vec<f64>| {
        let mut x0 = beziers[0];
        let mut y0 = beziers[1];

        let mut polygon = vec![x0, y0];

        for curve in beziers[2..].chunks_exact(6) {
            let &[x1, y1, x2, y2, x3, y3] = curve else { break };

            adpativeBezier(x0, y0, x1, y1, x2, y2, x3, y3, &mut polygon, scale);

            x0 = x3;
            y0 = y3;
        }

        polygon
    };
    bezierArrayGroups.iter().map(polygonOf).collect()
}
