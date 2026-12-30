// Ported from zrender/src/core/BoundingRect.ts — keep in sync with upstream

use super::jsMath::{max as mathMax, min as mathMin};
use super::matrix::{self, MatrixArray};
use super::Point;

/// A value here, where upstream has a class and `RectLike`. The fields can be set to a negative size; `new` moves the
/// origin instead.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BoundingRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl BoundingRect {
    pub fn new(mut x: f64, mut y: f64, mut width: f64, mut height: f64) -> BoundingRect {
        if width < 0.0 {
            x += width;
            width = -width;
        }
        if height < 0.0 {
            y += height;
            height = -height;
        }
        BoundingRect { x, y, width, height }
    }

    pub fn union(&mut self, other: &BoundingRect) {
        let x = mathMin(other.x, self.x);
        let y = mathMin(other.y, self.y);

        // If x is -Infinity and width is Infinity (like in the case of
        // IncrementalDisplayable), x + width would be NaN
        if self.x.is_finite() && self.width.is_finite() {
            self.width = mathMax(other.x + other.width, self.x + self.width) - x;
        } else {
            self.width = other.width;
        }

        if self.y.is_finite() && self.height.is_finite() {
            self.height = mathMax(other.y + other.height, self.y + self.height) - y;
        } else {
            self.height = other.height;
        }

        self.x = x;
        self.y = y;
    }

    /// upstream: `BoundingRect.applyTransform(target, source, m)`, where `m` may be missing.
    pub fn applyTransform(&mut self, m: Option<&MatrixArray>) {
        // In case usage like this
        // el.getBoundingRect().applyTransform(el.transform)
        // And element has no transform
        let Some(m) = m else { return };
        // Fast path when there is no rotation in matrix.
        if m[1] < 1e-5 && m[1] > -1e-5 && m[2] < 1e-5 && m[2] > -1e-5 {
            let [sx, _, _, sy, tx, ty] = *m;
            *self = BoundingRect::new(self.x * sx + tx, self.y * sy + ty, self.width * sx, self.height * sy);
            return;
        }

        let lt = Point::new(self.x, self.y).transform(m);
        let rt = Point::new(self.x + self.width, self.y).transform(m);
        let rb = Point::new(self.x + self.width, self.y + self.height).transform(m);
        let lb = Point::new(self.x, self.y + self.height).transform(m);

        self.x = mathMin(mathMin(lt.x, rb.x), mathMin(lb.x, rt.x));
        self.y = mathMin(mathMin(lt.y, rb.y), mathMin(lb.y, rt.y));
        let maxX = mathMax(mathMax(lt.x, rb.x), mathMax(lb.x, rt.x));
        let maxY = mathMax(mathMax(lt.y, rb.y), mathMax(lb.y, rt.y));
        self.width = maxX - self.x;
        self.height = maxY - self.y;
    }

    pub fn calculateTransform(&self, b: &BoundingRect) -> MatrixArray {
        let sx = b.width / self.width;
        let sy = b.height / self.height;

        let out = matrix::translate(&matrix::create(), [-self.x, -self.y]);
        let out = matrix::scale(&out, [sx, sy]);
        matrix::translate(&out, [b.x, b.y])
    }

    /// [NOTICE]
    ///  Touching the edge is considered an intersection.
    ///  zero-width/height can still cause intersection if `touchThreshold` is 0.
    ///  See more in `BoundingRectIntersectOpt['touchThreshold']`
    ///
    /// `mtv`:
    ///  If it's not overlapped. it means needs to move `b` rect with Maximum Translation Vector to be overlapped.
    ///  Else it means needs to move `b` rect with Minimum Translation Vector to be not overlapped.
    ///
    /// `outIntersectRect` (upstream: a member of `opt`):
    /// - If an intersection occur, set the intersection rect to it.
    /// - Otherwise,
    ///   - If `clamp: true`, `outIntersectRect` is set with a clamped rect that is on the edge or corner
    ///     of the first rect input to `intersect` method.
    ///   - Otherwise, set to all NaN (it will not pass `contain` and `intersect`).
    pub fn intersect(
        a: &BoundingRect,
        b: &BoundingRect,
        mut mtv: Option<&mut Point>,
        opt: &BoundingRectIntersectOpt,
        mut outIntersectRect: Option<&mut BoundingRect>,
    ) -> bool {
        if let Some(mtv) = &mut mtv {
            mtv.set(0.0, 0.0);
        }
        if let Some(out) = &mut outIntersectRect {
            **out = BoundingRect { x: f64::NAN, y: f64::NAN, width: f64::NAN, height: f64::NAN };
        }

        // Normalize negative width/height.
        let a = BoundingRect::new(a.x, a.y, a.width, a.height);
        let b = BoundingRect::new(b.x, b.y, b.width, b.height);

        let useMTV = mtv.is_some();
        let mut ctx = IntersectContext::new(opt, useMTV);
        let touchThreshold = ctx.touchThreshold;

        let ax0 = a.x + touchThreshold;
        let ax1 = a.x + a.width - touchThreshold;
        let ay0 = a.y + touchThreshold;
        let ay1 = a.y + a.height - touchThreshold;

        let bx0 = b.x + touchThreshold;
        let bx1 = b.x + b.width - touchThreshold;
        let by0 = b.y + touchThreshold;
        let by1 = b.y + b.height - touchThreshold;

        if ax0 > ax1 || ay0 > ay1 || bx0 > bx1 || by0 > by1 {
            return false;
        }

        let overlap = !(ax1 < bx0 || bx1 < ax0 || ay1 < by0 || by1 < ay0);

        if useMTV || outIntersectRect.is_some() {
            let mut lenMin = f64::INFINITY;
            let x = intersectOneDim(ax0, ax1, bx0, bx1, Dim::X, useMTV, opt.clamp, &mut ctx, &mut lenMin);
            let y = intersectOneDim(ay0, ay1, by0, by1, Dim::Y, useMTV, opt.clamp, &mut ctx, &mut lenMin);

            if let Some(out) = outIntersectRect {
                if let Some((start, size)) = x {
                    out.x = start;
                    out.width = size;
                }
                if let Some((start, size)) = y {
                    out.y = start;
                    out.height = size;
                }
            }
            if let Some(mtv) = mtv {
                *mtv = match (overlap, ctx.useDir) {
                    (true, true) => ctx.dirMinTv,
                    (true, false) => ctx.minTv,
                    (false, _) => ctx.maxTv,
                };
            }
        }

        overlap
    }

    pub fn contain(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= (self.x + self.width) && y >= self.y && y <= (self.y + self.height)
    }

    /// If not having NaN or Infinity with attributes
    pub fn isFinite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.width.is_finite() && self.height.is_finite()
    }

    pub fn isZero(&self) -> bool {
        self.width == 0.0 || self.height == 0.0
    }
}

#[derive(Clone, Copy)]
enum Dim {
    X,
    Y,
}

/// Returns the start and the size of the intersection on this dimension, if there is something to report.
fn intersectOneDim(
    a0: f64, a1: f64, b0: f64, b1: f64,
    updateDim: Dim,
    useMTV: bool,
    clamp: bool,
    ctx: &mut IntersectContext,
    lenMin: &mut f64,
) -> Option<(f64, f64)> {
    // A vector along this dimension: `_minTv[updateDim] = value; _minTv[zeroDim] = 0;`
    let along = |value: f64| match updateDim {
        Dim::X => Point::new(value, 0.0),
        Dim::Y => Point::new(0.0, value),
    };
    let d0 = (a1 - b0).abs();
    let d1 = (b1 - a0).abs();
    let d01min = mathMin(d0, d1);

    if a1 < b0 || b1 < a0 {
        // No intersection on this dimension.
        // d0 < d1: b is on the right/bottom(larger x/y). Otherwise b is on the left/top(smaller x/y)
        let (value, edge) = if d0 < d1 { (-d0, a1) } else { (d1, a0) };
        if useMTV {
            match updateDim {
                Dim::X => ctx.maxTv.x = value,
                Dim::Y => ctx.maxTv.y = value,
            }
        }
        return clamp.then_some((edge, 0.0));
    }

    // Has intersection
    if useMTV && (d01min < *lenMin || ctx.useDir) {
        // If bidirectional, both dist0 dist1 need to check,
        // otherwise only check the smaller one.
        *lenMin = mathMin(d01min, *lenMin);
        if d0 < d1 || !ctx.bidirectional {
            ctx.minTv = along(d0); // b is on the right/bottom(larger x/y)
            if ctx.useDir {
                ctx.calcDirMTV();
            }
        }
        if d0 >= d1 || !ctx.bidirectional {
            ctx.minTv = along(-d1); // b is on the left/top(smaller x/y)
            if ctx.useDir {
                ctx.calcDirMTV();
            }
        }
    }
    let start = mathMax(a0, b0);
    Some((start, mathMin(a1, b1) - start))
}

#[derive(Debug, Clone, Default)]
pub struct BoundingRectIntersectOpt {
    /// If specified, when overlapping, the output `mtv` is still a minimal vector that can resolve the overlap.
    /// However it is not Minimum Translation Vector, but a vector follow the direction.
    /// Be a radian, representing a vector direction.
    /// `direction=atan2(y, x)`, i.e., `direction=0` is vector(1,0), `direction=PI/4` is vector(1,1).
    pub direction: Option<f64>,
    /// By default `true`. It means whether `BoundingRectIntersectOpt['direction']` is bidirectional. If `true`,
    /// the returned mtv is the minimal among both `opt.direction` and `opt.direction + Math.PI`.
    pub bidirectional: Option<bool>,
    /// Two rects that touch but are within the threshold do not be considered an intersection.
    /// Scenarios:
    ///  - Without a `touchThreshold`, zero-width/height can still cause intersection.
    ///    In some scenarios, a rect with border styles still needs to display even if width/height is zero;
    ///    but in some other scenarios, zero-width/height represents "nothing", such as in HTML
    ///    BoundingClientRect, or when zrender.Group has all children `ignored: true`. In this case, we can use
    ///    a non-negative `touchThreshold` to form a "minus width/height" and force it to never cause an
    ///    intersection. And in this case, mtv will not be calculated.
    ///  - Without a `touchThreshold`, touching the edge is considered an intersection.
    ///  - Having a `touchThreshold`, elements can use the same rect instance to achieve compact layout while
    ///    still passing through the overlap-hiding handler.
    ///  - a positive near-zero number is commonly used in `touchThreshold` for aggressive overlap handling,
    ///    such as:
    ///    - Hide one element if overlapping.
    ///    - Two elements are vertically touching at top/bottom edges, but are restricted to move along
    ///      the horizontal direction to resolve overlap.
    pub touchThreshold: Option<f64>,
    pub clamp: bool,
}

/// upstream: `createIntersectContext`.
/// [CAVEAT] Do not use it other than in `BoundingRect` and `OrientedBoundingRect`.
pub struct IntersectContext {
    pub minTv: Point,
    pub maxTv: Point,
    pub useDir: bool,
    pub dirMinTv: Point,
    pub touchThreshold: f64,
    pub bidirectional: bool,
    pub negativeSize: bool,
    direction: f64,
    dirCheckVec: Point,
}

impl IntersectContext {
    /// upstream: `reset(opt, useMTV)`
    pub fn new(opt: &BoundingRectIntersectOpt, useMTV: bool) -> IntersectContext {
        let infinity = Point::new(f64::INFINITY, f64::INFINITY);
        let mut ctx = IntersectContext {
            minTv: infinity,
            maxTv: Point::default(),
            useDir: false,
            dirMinTv: infinity,
            touchThreshold: opt.touchThreshold.map_or(0.0, |t| mathMax(0.0, t)),
            bidirectional: true,
            negativeSize: false,
            direction: 0.0,
            dirCheckVec: Point::default(),
        };
        if let (true, Some(direction)) = (useMTV, opt.direction) {
            ctx.useDir = true;
            ctx.direction = direction;
            ctx.bidirectional = opt.bidirectional.unwrap_or(true);
            if !ctx.bidirectional {
                ctx.dirCheckVec = Point::new(direction.cos(), direction.sin());
            }
        }
        ctx
    }

    pub fn calcDirMTV(&mut self) {
        let minTv = self.minTv;
        let squareMag = minTv.y * minTv.y + minTv.x * minTv.x;
        let dirSin = self.direction.sin();
        let dirCos = self.direction.cos();
        let dotProd = dirSin * minTv.y + dirCos * minTv.x;

        if nearZero(dotProd) {
            if nearZero(minTv.x) && nearZero(minTv.y) {
                // The two OBBs touch at the edges.
                self.dirMinTv = Point::default();
            }
            // Otherwise `minTv` is perpendicular to `this.direction`.
            return;
        }

        let dirTmp = Point::new(squareMag * dirCos / dotProd, squareMag * dirSin / dotProd);
        if nearZero(dirTmp.x) && nearZero(dirTmp.y) {
            // The result includes near-(0,0) regardless of `bidirectional`.
            self.dirMinTv = Point::default();
            return;
        }

        if (self.bidirectional || self.dirCheckVec.dot(dirTmp) > 0.0) && dirTmp.len() < self.dirMinTv.len() {
            self.dirMinTv = dirTmp;
        }
    }
}

fn nearZero(val: f64) -> bool {
    val.abs() < 1e-10 // Empirically OK for pixel-scale values.
}
