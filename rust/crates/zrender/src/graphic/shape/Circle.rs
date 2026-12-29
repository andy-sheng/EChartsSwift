// Ported from zrender/src/graphic/shape/Circle.ts — keep in sync with upstream
//! 圆形

use super::{shape, BuildOptions};
use crate::core::PathProxy;
use std::f64::consts::PI;

shape! {
    CircleShape, "circle" { cx: f64 = 0.0, cy: f64 = 0.0, r: f64 = 0.0 }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            // Use moveTo to start a new sub path.
            // Or it will be connected to other subpaths when in CompoundPath
            ctx.moveTo(self.cx + self.r, self.cy);
            ctx.arc(self.cx, self.cy, self.r, 0.0, PI * 2.0, false);
        }
    }
}
