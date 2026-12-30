// Ported from zrender/src/graphic/shape/Isogon.ts — keep in sync with upstream

use super::{shape, BuildOptions};
use crate::core::PathProxy;
use std::f64::consts::PI;

shape! {
    /// 正多边形
    IsogonShape, "isogon" {
        x: f64 = 0.0,
        y: f64 = 0.0,
        r: f64 = 0.0,
        n: f64 = 0.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let n = self.n;
            if n.is_nan() || n < 2.0 {
                return;
            }

            let dStep = 2.0 * PI / n;
            let mut deg = -PI / 2.0;

            ctx.moveTo(self.x + self.r * deg.cos(), self.y + self.r * deg.sin());
            let mut i = 0.0;
            while i < n - 1.0 {
                deg += dStep;
                ctx.lineTo(self.x + self.r * deg.cos(), self.y + self.r * deg.sin());
                i += 1.0;
            }

            ctx.closePath();
        }
    }
}
