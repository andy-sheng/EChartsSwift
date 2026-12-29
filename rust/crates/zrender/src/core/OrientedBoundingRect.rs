// Ported from zrender/src/core/OrientedBoundingRect.ts — keep in sync with upstream

use super::jsMath::{max as mathMax, min as mathMin};
use super::matrix::MatrixArray;
use super::{BoundingRect, BoundingRectIntersectOpt, IntersectContext, Point};

#[derive(Debug, Clone, Default)]
pub struct OrientedBoundingRect {
    // lt, rt, rb, lb
    _corners: [Point; 4],
    _axes: [Point; 2],
    _origin: [f64; 2],
}

impl OrientedBoundingRect {
    pub fn new(rect: &BoundingRect, transform: Option<&MatrixArray>) -> OrientedBoundingRect {
        let mut obb = OrientedBoundingRect::default();
        obb.fromBoundingRect(rect, transform);
        obb
    }

    pub fn fromBoundingRect(&mut self, rect: &BoundingRect, transform: Option<&MatrixArray>) {
        let x = rect.x;
        let y = rect.y;
        let x2 = x + rect.width;
        let y2 = y + rect.height;
        self._corners = [Point::new(x, y), Point::new(x2, y), Point::new(x2, y2), Point::new(x, y2)];

        if let Some(transform) = transform {
            self._corners = self._corners.map(|corner| corner.transform(transform));
        }

        // Calculate axes
        let corners = &self._corners;
        self._axes = [corners[1].sub(corners[0]).normalize(), corners[3].sub(corners[0]).normalize()];

        // Calculate projected origin
        self._origin = self._axes.map(|axis| axis.dot(corners[0]));
    }

    /// If intersect with another OBB.
    ///
    /// \[NOTICE]
    ///  Touching the edge is considered an intersection.
    ///  zero-width/height can still cause intersection if `touchThreshold` is 0.
    ///  See more in `BoundingRectIntersectOpt['touchThreshold']`
    ///
    /// `mtv`:
    ///  If it's not overlapped. it means needs to move `other` rect with Maximum Translation Vector to be overlapped.
    ///      FIXME: Maximum Translation Vector is buggy. Fix it before using it. See case in `test/obb-collide.html`.
    ///  Else it means needs to move `other` rect with Minimum Translation Vector to be not overlapped.
    pub fn intersect(
        &self,
        other: &OrientedBoundingRect,
        mut mtv: Option<&mut Point>,
        opt: &BoundingRectIntersectOpt,
    ) -> bool {
        // OBB collision with SAT method

        let mut overlapped = true;
        let noMtv = mtv.is_none();

        if let Some(mtv) = &mut mtv {
            mtv.set(0.0, 0.0);
        }

        let mut ctx = IntersectContext::new(opt, !noMtv);

        // Check two axes for both two obb.
        for (a, b, inverse) in [(self, other, 1.0), (other, self, -1.0)] {
            if !intersectCheckOneSide(a, b, noMtv, inverse, &mut ctx) {
                overlapped = false;
                if noMtv {
                    // Early return if no need to calculate mtv
                    return overlapped;
                }
            }
        }

        if let (Some(mtv), false) = (mtv, ctx.negativeSize) {
            *mtv = match (overlapped, ctx.useDir) {
                (true, true) => ctx.dirMinTv,
                (true, false) => ctx.minTv,
                (false, _) => ctx.maxTv,
            };
        }

        overlapped
    }

    fn _getProjMinMaxOnAxis(&self, dim: usize, corners: &[Point; 4], ctx: &mut IntersectContext) -> [f64; 2] {
        let axis = self._axes[dim];
        let proj = corners[0].dot(axis) + self._origin[dim];
        let mut min = proj;
        let mut max = proj;

        for corner in &corners[1..] {
            let proj = corner.dot(axis) + self._origin[dim];
            min = mathMin(proj, min);
            max = mathMax(proj, max);
        }

        let out = [min + ctx.touchThreshold, max - ctx.touchThreshold];
        ctx.negativeSize = out[1] < out[0];
        out
    }
}

/// upstream: `_intersectCheckOneSide`
fn intersectCheckOneSide(
    this: &OrientedBoundingRect,
    other: &OrientedBoundingRect,
    noMtv: bool,
    inverse: f64,
    ctx: &mut IntersectContext,
) -> bool {
    let mut overlapped = true;
    for (i, axis) in this._axes.iter().enumerate() {
        let extent = this._getProjMinMaxOnAxis(i, &this._corners, ctx);
        let extent2 = this._getProjMinMaxOnAxis(i, &other._corners, ctx);

        // Following the behavior in `BoundingRect.ts`, touching the edge is considered
        //  an overlap, but get a mtv [0, 0].
        if ctx.negativeSize || extent[1] < extent2[0] || extent[0] > extent2[1] {
            // Not overlap on the any axis.
            overlapped = false;
            if ctx.negativeSize || noMtv {
                return overlapped;
            }
            let dist0 = (extent2[0] - extent[1]).abs();
            let dist1 = (extent[0] - extent2[1]).abs();

            // Find longest distance of all axes.
            if mathMin(dist0, dist1) > ctx.maxTv.len() {
                ctx.maxTv = axis.scale(if dist0 < dist1 { -dist0 * inverse } else { dist1 * inverse });
            }
        } else if !noMtv {
            let dist0 = (extent2[0] - extent[1]).abs();
            let dist1 = (extent[0] - extent2[1]).abs();

            if ctx.useDir || mathMin(dist0, dist1) < ctx.minTv.len() {
                // If bidirectional, both dist0 dist1 need to check,
                // otherwise only check the smaller one.
                if dist0 < dist1 || !ctx.bidirectional {
                    ctx.minTv = axis.scale(dist0 * inverse);
                    if ctx.useDir {
                        ctx.calcDirMTV();
                    }
                }
                if dist0 >= dist1 || !ctx.bidirectional {
                    ctx.minTv = axis.scale(-dist1 * inverse);
                    if ctx.useDir {
                        ctx.calcDirMTV();
                    }
                }
            }
        }
    }
    overlapped
}
