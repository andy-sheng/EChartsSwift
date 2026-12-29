// Ported from zrender/src/core/PathProxy.ts — keep in sync with upstream
//! Path 代理，可以在`buildPath`中用于替代`ctx`, 会保存每个path操作的命令到pathCommands属性中
//! 可以用于 isInsidePath 判断以及获取boundingRect
//!
//! upstream can also forward each command to a canvas while the path is built (`setContext`). Nothing draws directly
//! here: `rebuildPath` is the only way out of the data, so that part and its pending points are left out, and with
//! them `_saveData`, `fill`, `stroke` and `toStatic`.

// TODO getTotalLength, getPointAtLength, arcTo

use super::bbox::{fromArc, fromCubic, fromLine, fromQuadratic};
use super::curve::{cubicLength, cubicSubdivide, quadraticLength, quadraticSubdivide};
use super::jsMath::{max as mathMax, min as mathMin, round as mathRound};
use super::vector as vec2;
use super::BoundingRect;
use std::f64::consts::PI;

pub mod CMD {
    pub const M: f64 = 1.0;
    pub const L: f64 = 2.0;
    pub const C: f64 = 3.0;
    pub const Q: f64 = 4.0;
    pub const A: f64 = 5.0;
    pub const Z: f64 = 6.0;
    // Rect
    pub const R: f64 = 7.0;
}

const PI2: f64 = PI * 2.0;

fn modPI2(radian: f64) -> f64 {
    // It's much more stable to mod N instedof PI
    let n = mathRound(radian / PI * 1e8) / 1e8;
    (n % 2.0) * PI
}

/// Normalize start and end angles.
/// startAngle will be normalized to 0 ~ PI*2
/// sweepAngle(endAngle - startAngle) will be normalized to 0 ~ PI*2 if clockwise.
/// -PI*2 ~ 0 if anticlockwise.
pub fn normalizeArcAngles(startAngle: f64, endAngle: f64, anticlockwise: bool) -> (f64, f64) {
    let mut newStartAngle = modPI2(startAngle);
    if newStartAngle < 0.0 {
        // Normlize to 0 - PI2
        newStartAngle += PI2;
    }

    let delta = newStartAngle - startAngle;
    let mut newEndAngle = endAngle;
    newEndAngle += delta;

    // https://github.com/chromium/chromium/blob/c20d681c9c067c4e15bb1408f17114b9e8cba294/third_party/blink/renderer/modules/canvas/canvas2d/canvas_path.cc#L184
    // Is circle
    if !anticlockwise && newEndAngle - newStartAngle >= PI2 {
        newEndAngle = newStartAngle + PI2;
    } else if anticlockwise && newStartAngle - newEndAngle >= PI2 {
        newEndAngle = newStartAngle - PI2;
    }
    // Make startAngle < endAngle when clockwise, otherwise endAngle < startAngle.
    // The sweep angle can never been larger than P2.
    else if !anticlockwise && newStartAngle > newEndAngle {
        newEndAngle = newStartAngle + (PI2 - modPI2(newStartAngle - newEndAngle));
    } else if anticlockwise && newStartAngle < newEndAngle {
        newEndAngle = newStartAngle - (PI2 - modPI2(newEndAngle - newStartAngle));
    }

    (newStartAngle, newEndAngle)
}

#[derive(Debug, Clone)]
pub struct PathProxy {
    pub dpr: f64,

    /// upstream turns it into a `Float32Array` when the path is complete. Here it stays in double precision.
    pub data: Vec<f64>,

    /// Version is for tracking if the path has been changed.
    _version: u32,

    // Calculating path len and seg len.
    _pathSegLen: Option<Vec<f64>>,
    _pathLen: f64,
    // Unit x, Unit y. Provide for avoiding drawing that too short line segment
    _ux: f64,
    _uy: f64,
}

impl Default for PathProxy {
    fn default() -> PathProxy {
        PathProxy { dpr: 1.0, data: Vec::new(), _version: 0, _pathSegLen: None, _pathLen: 0.0, _ux: 0.0, _uy: 0.0 }
    }
}

impl PathProxy {
    pub fn new() -> PathProxy {
        PathProxy::default()
    }

    pub fn increaseVersion(&mut self) {
        self._version = self._version.wrapping_add(1);
    }

    /// Version can be used outside for compare if the path is changed.
    /// For example to determine if need to update svg d str in svg renderer.
    pub fn getVersion(&self) -> u32 {
        self._version
    }

    pub fn setScale(&mut self, sx: f64, sy: f64, segmentIgnoreThreshold: f64) {
        if segmentIgnoreThreshold > 0.0 {
            let dpr = if self.dpr == 0.0 || self.dpr.is_nan() { 1.0 } else { self.dpr };
            let unit = |s: f64| {
                let u = (segmentIgnoreThreshold / dpr / s).abs();
                if u.is_nan() { 0.0 } else { u }
            };
            self._ux = unit(sx);
            self._uy = unit(sy);
        }
    }

    /// The scales that decide which short segments `rebuildPath` leaves out
    pub fn getRebuildPathThreshold(&self) -> [f64; 2] {
        [self._ux, self._uy]
    }

    pub fn setDPR(&mut self, dpr: f64) {
        self.dpr = dpr;
    }

    pub fn beginPath(&mut self) -> &mut Self {
        self.reset();
        self
    }

    /// Reset path data.
    pub fn reset(&mut self) {
        self.data.clear();
        self._pathSegLen = None;
        self._pathLen = 0.0;
        // Update version
        self.increaseVersion();
    }

    pub fn moveTo(&mut self, x: f64, y: f64) -> &mut Self {
        self.addData(&[CMD::M, x, y])
    }

    pub fn lineTo(&mut self, x: f64, y: f64) -> &mut Self {
        self.addData(&[CMD::L, x, y])
    }

    pub fn bezierCurveTo(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) -> &mut Self {
        self.addData(&[CMD::C, x1, y1, x2, y2, x3, y3])
    }

    pub fn quadraticCurveTo(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) -> &mut Self {
        self.addData(&[CMD::Q, x1, y1, x2, y2])
    }

    pub fn arc(&mut self, cx: f64, cy: f64, r: f64, startAngle: f64, endAngle: f64, anticlockwise: bool) -> &mut Self {
        let (startAngle, endAngle) = normalizeArcAngles(startAngle, endAngle, anticlockwise);
        let delta = endAngle - startAngle;
        self.addData(&[CMD::A, cx, cy, r, r, startAngle, delta, 0.0, if anticlockwise { 0.0 } else { 1.0 }])
    }

    // TODO: arcTo. upstream does not save it either.

    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) -> &mut Self {
        self.addData(&[CMD::R, x, y, w, h])
    }

    pub fn closePath(&mut self) -> &mut Self {
        self.addData(&[CMD::Z])
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn setData(&mut self, data: &[f64]) {
        self.data.clear();
        self.data.extend_from_slice(data);
    }

    pub fn appendPath(&mut self, path: &PathProxy) {
        self.data.extend_from_slice(&path.data);
    }

    /// 填充 Path 数据。
    /// 尽量复用而不申明新的数组。大部分图形重绘的指令数据长度都是不变的。
    pub fn addData(&mut self, data: &[f64]) -> &mut Self {
        self.data.extend_from_slice(data);
        self
    }

    /// How many `moveTo` a renderer gets, also those of `rect`. (Not in upstream)
    pub fn countSubpaths(&mut self) -> u32 {
        #[derive(Default)]
        struct Count(u32);
        impl PathRebuilder for Count {
            fn moveTo(&mut self, _: f64, _: f64) {
                self.0 += 1;
            }
            fn rect(&mut self, _: f64, _: f64, _: f64, _: f64) {
                self.0 += 1;
            }
            fn lineTo(&mut self, _: f64, _: f64) {}
            fn bezierCurveTo(&mut self, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64) {}
            fn quadraticCurveTo(&mut self, _: f64, _: f64, _: f64, _: f64) {}
            fn arc(&mut self, _: f64, _: f64, _: f64, _: f64, _: f64, _: bool) {}
            fn ellipse(&mut self, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64, _: bool) {}
            fn closePath(&mut self) {}
        }
        let mut count = Count::default();
        self.rebuildPath(&mut count, 1.0);
        count.0
    }

    pub fn getBoundingRect(&self) -> BoundingRect {
        let mut min = [f64::MAX; 2];
        let mut max = [-f64::MAX; 2];
        let mut min2 = min;
        let mut max2 = max;

        // No data
        if self.data.is_empty() {
            return BoundingRect::default();
        }

        let mut d = Reader::new(&self.data);
        let (mut xi, mut yi, mut x0, mut y0) = (0.0, 0.0, 0.0, 0.0);

        while let Some(cmd) = d.command() {
            let isFirst = d.i == 1;
            if isFirst {
                // 如果第一个命令是 L, C, Q
                // 则 previous point 同绘制命令的第一个 point
                // 第一个命令为 Arc 的情况下会在后面特殊处理
                (xi, yi) = d.peek();
                (x0, y0) = (xi, yi);
            }

            if cmd == CMD::M {
                // moveTo 命令重新创建一个新的 subpath, 并且更新新的起点
                // 在 closePath 的时候使用
                [x0, y0] = d.take();
                (xi, yi) = (x0, y0);
                min2 = [x0, y0];
                max2 = [x0, y0];
            } else if cmd == CMD::L {
                let [x, y] = d.take();
                (min2, max2) = fromLine(xi, yi, x, y);
                (xi, yi) = (x, y);
            } else if cmd == CMD::C {
                let [x1, y1, x2, y2, x3, y3] = d.take();
                (min2, max2) = fromCubic(xi, yi, x1, y1, x2, y2, x3, y3);
                (xi, yi) = (x3, y3);
            } else if cmd == CMD::Q {
                let [x1, y1, x2, y2] = d.take();
                (min2, max2) = fromQuadratic(xi, yi, x1, y1, x2, y2);
                (xi, yi) = (x2, y2);
            } else if cmd == CMD::A {
                // TODO Arc 旋转
                let [cx, cy, rx, ry, startAngle, delta, _, clockwise] = d.take();
                let endAngle = delta + startAngle;
                let anticlockwise = clockwise == 0.0;

                if isFirst {
                    // 直接使用 arc 命令
                    // 第一个命令起点还未定义
                    x0 = startAngle.cos() * rx + cx;
                    y0 = startAngle.sin() * ry + cy;
                }

                (min2, max2) = fromArc(cx, cy, rx, ry, startAngle, endAngle, anticlockwise);

                xi = endAngle.cos() * rx + cx;
                yi = endAngle.sin() * ry + cy;
            } else if cmd == CMD::R {
                let [x, y, width, height] = d.take();
                (x0, y0, xi, yi) = (x, y, x, y);
                // Use fromLine
                (min2, max2) = fromLine(x0, y0, x0 + width, y0 + height);
            } else if cmd == CMD::Z {
                (xi, yi) = (x0, y0);
            }

            // Union
            min = vec2::min(min, min2);
            max = vec2::max(max, max2);
        }

        BoundingRect::new(min[0], min[1], max[0] - min[0], max[1] - min[1])
    }

    fn _calculateLength(&mut self) {
        let (ux, uy) = (self._ux, self._uy);
        let len = self.data.len();
        let mut d = Reader::new(&self.data);
        let (mut xi, mut yi, mut x0, mut y0) = (0.0, 0.0, 0.0, 0.0);
        let mut pathSegLen = Vec::new();
        let mut pathTotalLen = 0.0;

        while let Some(cmd) = d.command() {
            let isFirst = d.i == 1;
            if isFirst {
                // 如果第一个命令是 L, C, Q
                // 则 previous point 同绘制命令的第一个 point
                // 第一个命令为 Arc 的情况下会在后面特殊处理
                (xi, yi) = d.peek();
                (x0, y0) = (xi, yi);
            }

            let mut l = -1.0;

            if cmd == CMD::M {
                // moveTo 命令重新创建一个新的 subpath, 并且更新新的起点
                // 在 closePath 的时候使用
                [x0, y0] = d.take();
                (xi, yi) = (x0, y0);
            } else if cmd == CMD::L {
                let [x2, y2] = d.take();
                let dx: f64 = x2 - xi;
                let dy: f64 = y2 - yi;
                if dx.abs() > ux || dy.abs() > uy || d.i + 1 == len {
                    l = (dx * dx + dy * dy).sqrt();
                    (xi, yi) = (x2, y2);
                }
            } else if cmd == CMD::C {
                let [x1, y1, x2, y2, x3, y3] = d.take();
                // TODO adaptive iteration
                l = cubicLength(xi, yi, x1, y1, x2, y2, x3, y3, 10);
                (xi, yi) = (x3, y3);
            } else if cmd == CMD::Q {
                let [x1, y1, x2, y2] = d.take();
                l = quadraticLength(xi, yi, x1, y1, x2, y2, 10);
                (xi, yi) = (x2, y2);
            } else if cmd == CMD::A {
                // TODO Arc 判断的开销比较大
                // TODO Arc 旋转
                let [cx, cy, rx, ry, startAngle, delta, _, _] = d.take();
                let endAngle = delta + startAngle;
                if isFirst {
                    // 直接使用 arc 命令
                    // 第一个命令起点还未定义
                    x0 = startAngle.cos() * rx + cx;
                    y0 = startAngle.sin() * ry + cy;
                }

                // TODO Ellipse
                l = mathMax(rx, ry) * mathMin(PI2, delta.abs());

                xi = endAngle.cos() * rx + cx;
                yi = endAngle.sin() * ry + cy;
            } else if cmd == CMD::R {
                let [x, y, width, height] = d.take();
                (x0, y0, xi, yi) = (x, y, x, y);
                l = width * 2.0 + height * 2.0;
            } else if cmd == CMD::Z {
                let dx: f64 = x0 - xi;
                let dy: f64 = y0 - yi;
                l = (dx * dx + dy * dy).sqrt();
                (xi, yi) = (x0, y0);
            }

            if l >= 0.0 {
                pathSegLen.push(l);
                pathTotalLen += l;
            }
        }

        // TODO Optimize memory cost.
        self._pathSegLen = Some(pathSegLen);
        self._pathLen = pathTotalLen;
    }

    /// Rebuild path from current data
    /// Rebuild path will not consider javascript implemented line dash.
    ///
    /// Takes `&mut self` because it keeps the lengths of the segments for the next frame when `percent` is below 1.
    pub fn rebuildPath(&mut self, ctx: &mut dyn PathRebuilder, percent: f64) {
        let drawPart = percent < 1.0;
        let mut displayedLength = 0.0;
        if drawPart {
            if self._pathSegLen.is_none() {
                self._calculateLength();
            }
            displayedLength = percent * self._pathLen;
            if displayedLength == 0.0 || displayedLength.is_nan() {
                return;
            }
        }

        let (ux, uy) = (self._ux, self._uy);
        let mut d = Reader::new(&self.data);
        let (mut xi, mut yi, mut x0, mut y0) = (0.0, 0.0, 0.0, 0.0);

        let pathSegLen = self._pathSegLen.as_deref().unwrap_or(&[]);
        let mut accumLength = 0.0;
        let mut segCount = 0;
        // If the path ends inside of the next segment: the length to draw of it, and its whole length.
        let mut endsInside = || -> Option<(f64, f64)> {
            if !drawPart {
                return None;
            }
            let l = pathSegLen.get(segCount).copied().unwrap_or(f64::NAN);
            segCount += 1;
            if accumLength + l > displayedLength {
                let rest = displayedLength - accumLength;
                return Some((rest, l));
            }
            accumLength += l;
            None
        };

        let mut pendingPtDist = 0.0;
        let (mut pendingPtX, mut pendingPtY) = (0.0, 0.0);

        while let Some(cmd) = d.command() {
            let isFirst = d.i == 1;
            if isFirst {
                // 如果第一个命令是 L, C, Q
                // 则 previous point 同绘制命令的第一个 point
                // 第一个命令为 Arc 的情况下会在后面特殊处理
                (xi, yi) = d.peek();
                (x0, y0) = (xi, yi);
            }
            // Only lineTo support ignoring small segments.
            // Otherwise if the pending point should always been flushed.
            if cmd != CMD::L && pendingPtDist > 0.0 {
                ctx.lineTo(pendingPtX, pendingPtY);
                pendingPtDist = 0.0;
            }
            if cmd == CMD::M {
                [x0, y0] = d.take();
                (xi, yi) = (x0, y0);
                ctx.moveTo(xi, yi);
            } else if cmd == CMD::L {
                let [x, y] = d.take();
                let dx: f64 = (x - xi).abs();
                let dy: f64 = (y - yi).abs();
                // Not draw too small seg between
                if dx > ux || dy > uy {
                    if let Some((rest, l)) = endsInside() {
                        let t = rest / l;
                        ctx.lineTo(xi * (1.0 - t) + x * t, yi * (1.0 - t) + y * t);
                        return;
                    }
                    ctx.lineTo(x, y);
                    (xi, yi) = (x, y);
                    pendingPtDist = 0.0;
                } else {
                    let d2 = dx * dx + dy * dy;
                    // Only use the farthest pending point.
                    if d2 > pendingPtDist {
                        (pendingPtX, pendingPtY) = (x, y);
                        pendingPtDist = d2;
                    }
                }
            } else if cmd == CMD::C {
                let [x1, y1, x2, y2, x3, y3] = d.take();
                if let Some((rest, l)) = endsInside() {
                    let t = rest / l;
                    let outX = cubicSubdivide(xi, x1, x2, x3, t);
                    let outY = cubicSubdivide(yi, y1, y2, y3, t);
                    ctx.bezierCurveTo(outX[1], outY[1], outX[2], outY[2], outX[3], outY[3]);
                    return;
                }
                ctx.bezierCurveTo(x1, y1, x2, y2, x3, y3);
                (xi, yi) = (x3, y3);
            } else if cmd == CMD::Q {
                let [x1, y1, x2, y2] = d.take();
                if let Some((rest, l)) = endsInside() {
                    let t = rest / l;
                    let outX = quadraticSubdivide(xi, x1, x2, t);
                    let outY = quadraticSubdivide(yi, y1, y2, t);
                    ctx.quadraticCurveTo(outX[1], outY[1], outX[2], outY[2]);
                    return;
                }
                ctx.quadraticCurveTo(x1, y1, x2, y2);
                (xi, yi) = (x2, y2);
            } else if cmd == CMD::A {
                let [cx, cy, rx, ry, startAngle, delta, psi, clockwise] = d.take();
                let anticlockwise = clockwise == 0.0;
                let r = if rx > ry { rx } else { ry };
                let isEllipse = (rx - ry).abs() > 1e-3;
                let mut endAngle = startAngle + delta;
                let ends = endsInside();
                if let Some((rest, l)) = ends {
                    endAngle = startAngle + delta * rest / l;
                }
                if isEllipse {
                    ctx.ellipse(cx, cy, rx, ry, psi, startAngle, endAngle, anticlockwise);
                } else {
                    ctx.arc(cx, cy, r, startAngle, endAngle, anticlockwise);
                }
                if ends.is_some() {
                    return;
                }

                if isFirst {
                    // 直接使用 arc 命令
                    // 第一个命令起点还未定义
                    x0 = startAngle.cos() * rx + cx;
                    y0 = startAngle.sin() * ry + cy;
                }
                xi = endAngle.cos() * rx + cx;
                yi = endAngle.sin() * ry + cy;
            } else if cmd == CMD::R {
                let [x, y, width, height] = d.take();
                (x0, y0, xi, yi) = (x, y, x, y);
                if let Some((mut d, _)) = endsInside() {
                    ctx.moveTo(x, y);
                    ctx.lineTo(x + mathMin(d, width), y);
                    d -= width;
                    if d > 0.0 {
                        ctx.lineTo(x + width, y + mathMin(d, height));
                    }
                    d -= height;
                    if d > 0.0 {
                        ctx.lineTo(x + mathMax(width - d, 0.0), y + height);
                    }
                    d -= width;
                    if d > 0.0 {
                        ctx.lineTo(x, y + mathMax(height - d, 0.0));
                    }
                    return;
                }
                ctx.rect(x, y, width, height);
            } else if cmd == CMD::Z {
                if let Some((rest, l)) = endsInside() {
                    let t = rest / l;
                    ctx.lineTo(xi * (1.0 - t) + x0 * t, yi * (1.0 - t) + y0 * t);
                    return;
                }
                ctx.closePath();
                (xi, yi) = (x0, y0);
            }
        }
    }
}

/// Reads the commands and their arguments. Data that ends too early gives NaN, like an array of JavaScript gives
/// undefined.
pub(crate) struct Reader<'a> {
    data: &'a [f64],
    pub i: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [f64]) -> Reader<'a> {
        Reader { data, i: 0 }
    }

    pub fn command(&mut self) -> Option<f64> {
        let cmd = self.data.get(self.i).copied();
        self.i += 1;
        cmd
    }

    /// The next two numbers, without moving on.
    pub fn peek(&self) -> (f64, f64) {
        let at = |i: usize| self.data.get(i).copied().unwrap_or(f64::NAN);
        (at(self.i), at(self.i + 1))
    }

    pub fn take<const N: usize>(&mut self) -> [f64; N] {
        let start = self.i;
        self.i += N;
        std::array::from_fn(|k| self.data.get(start + k).copied().unwrap_or(f64::NAN))
    }
}

pub trait PathRebuilder {
    fn moveTo(&mut self, x: f64, y: f64);
    fn lineTo(&mut self, x: f64, y: f64);
    fn bezierCurveTo(&mut self, x: f64, y: f64, x2: f64, y2: f64, x3: f64, y3: f64);
    fn quadraticCurveTo(&mut self, x: f64, y: f64, x2: f64, y2: f64);
    fn arc(&mut self, cx: f64, cy: f64, r: f64, startAngle: f64, endAngle: f64, anticlockwise: bool);
    fn ellipse(
        &mut self, cx: f64, cy: f64, radiusX: f64, radiusY: f64, rotation: f64, startAngle: f64, endAngle: f64,
        anticlockwise: bool,
    );
    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64);
    fn closePath(&mut self);
}
