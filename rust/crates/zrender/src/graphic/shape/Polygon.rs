// Ported from zrender/src/graphic/shape/Polygon.ts — keep in sync with upstream
//! 多边形

use super::{shape, BuildOptions, Points};
use crate::core::PathProxy;
use crate::graphic::helper::poly;

shape! {
    PolygonShape, "polygon" {
        points: Option<Points> = None,
        smooth: f64 = 0.0,
        /// Two points: the minimum and the maximum.
        smoothConstraint: Option<Points> = None,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            if let Some(points) = &self.points {
                poly::buildPath(ctx, points, self.smooth, super::constraint(&self.smoothConstraint), true);
            }
        }
    }
}
