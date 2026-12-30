// Ported from zrender/src/graphic/shape/Droplet.ts — keep in sync with upstream

use super::{shape, BuildOptions};
use crate::core::PathProxy;

shape! {
    /// 水滴形状
    DropletShape, "droplet" {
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

            ctx.moveTo(x, y + a);
            ctx.bezierCurveTo(x + a, y + a, x + a * 3.0 / 2.0, y - a / 3.0, x, y - b);
            ctx.bezierCurveTo(x - a * 3.0 / 2.0, y - a / 3.0, x - a, y + a, x, y + a);
            ctx.closePath();
        }
    }
}
