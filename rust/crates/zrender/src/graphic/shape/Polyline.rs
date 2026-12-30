// Ported from zrender/src/graphic/shape/Polyline.ts — keep in sync with upstream

use super::{shape, BuildOptions, Points};
use crate::core::PathProxy;
use crate::graphic::helper::poly;

shape! {
    PolylineShape, "polyline" {
        points: Option<Points> = None,
        // Percent of displayed polyline. For animating purpose
        percent: f64 = 1.0,
        smooth: f64 = 0.0,
        /// Two points: the minimum and the maximum.
        smoothConstraint: Option<Points> = None,
    }
    {
        fn strokedByDefault(&self) -> bool {
            true
        }

        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            if let Some(points) = &self.points {
                poly::buildPath(ctx, points, self.smooth, super::constraint(&self.smoothConstraint), false);
            }
        }
    }
}
