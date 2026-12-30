// Ported from echarts/src/chart/gauge/PointerPath.ts — keep in sync with upstream

use std::f64::consts::PI;

use zrender::core::PathProxy;
use zrender::graphic::shape::BuildOptions;

zrender::shape! {
    /// upstream: `PointerShape` of the element `PointerPath`
    PointerShape, "pointer" {
        angle: f64 = 0.0,
        width: f64 = 10.0,
        r: f64 = 10.0,
        x: f64 = 0.0,
        y: f64 = 0.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let r = self.r;
            let width = self.width;
            let mut angle = self.angle;
            let x = self.x - angle.cos() * width * (if width >= r / 3.0 { 1.0 } else { 2.0 });
            let y = self.y - angle.sin() * width * (if width >= r / 3.0 { 1.0 } else { 2.0 });

            angle = self.angle - PI / 2.0;
            ctx.moveTo(x, y);
            ctx.lineTo(self.x + angle.cos() * width, self.y + angle.sin() * width);
            ctx.lineTo(self.x + self.angle.cos() * r, self.y + self.angle.sin() * r);
            ctx.lineTo(self.x - angle.cos() * width, self.y - angle.sin() * width);
            ctx.lineTo(x, y);
        }
    }
}
