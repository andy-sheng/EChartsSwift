// Ported from zrender/src/graphic/shape/Arc.ts — keep in sync with upstream
//! 圆弧

use super::{shape, BuildOptions};
use crate::core::{jsMath, PathProxy};
use std::f64::consts::PI;

shape! {
    ArcShape, "arc" {
        cx: f64 = 0.0,
        cy: f64 = 0.0,
        r: f64 = 0.0,
        startAngle: f64 = 0.0,
        endAngle: f64 = PI * 2.0,
        clockwise: bool = true,
    }
    {
        fn strokedByDefault(&self) -> bool {
            true
        }

        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let x = self.cx;
            let y = self.cy;
            let r = jsMath::max(self.r, 0.0);
            let unitX = self.startAngle.cos();
            let unitY = self.startAngle.sin();

            ctx.moveTo(unitX * r + x, unitY * r + y);
            ctx.arc(x, y, r, self.startAngle, self.endAngle, !self.clockwise);
        }
    }
}
