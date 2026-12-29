// Ported from zrender/src/graphic/shape/Ring.ts — keep in sync with upstream
//! 圆环

use super::{shape, BuildOptions};
use crate::core::PathProxy;
use std::f64::consts::PI;

shape! {
    RingShape, "ring" { cx: f64 = 0.0, cy: f64 = 0.0, r: f64 = 0.0, r0: f64 = 0.0 }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let x = self.cx;
            let y = self.cy;
            let PI2 = PI * 2.0;
            ctx.moveTo(x + self.r, y);
            ctx.arc(x, y, self.r, 0.0, PI2, false);
            ctx.moveTo(x + self.r0, y);
            ctx.arc(x, y, self.r0, 0.0, PI2, true);
        }
    }
}
