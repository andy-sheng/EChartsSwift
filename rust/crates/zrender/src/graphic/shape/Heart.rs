// Ported from zrender/src/graphic/shape/Heart.ts — keep in sync with upstream

use super::{shape, BuildOptions};
use crate::core::PathProxy;

shape! {
    /// 心形
    HeartShape, "heart" {
        cx: f64 = 0.0,
        cy: f64 = 0.0,
        width: f64 = 0.0,
        height: f64 = 0.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let x = self.cx;
            let y = self.cy;
            let a = self.width;
            let b = self.height;
            ctx.moveTo(x, y);
            ctx.bezierCurveTo(x + a / 2.0, y - b * 2.0 / 3.0, x + a * 2.0, y + b / 3.0, x, y + b);
            ctx.bezierCurveTo(x - a * 2.0, y + b / 3.0, x - a / 2.0, y - b * 2.0 / 3.0, x, y);
        }
    }
}
