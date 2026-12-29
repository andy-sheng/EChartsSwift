// Ported from echarts/src/util/shape/sausage.ts — keep in sync with upstream

use std::f64::consts::PI;

use zrender::core::jsMath::max as mathMax;
use zrender::core::PathProxy;
use zrender::graphic::shape::BuildOptions;

zrender::shape! {
    /// Sausage: similar to sector, but have half circle on both sides
    ///
    /// upstream: `SausageShape` of the element `SausagePath`
    SausageShape, "sausage" {
        cx: f64 = 0.0,
        cy: f64 = 0.0,
        r0: f64 = 0.0,
        r: f64 = 0.0,
        startAngle: f64 = 0.0,
        endAngle: f64 = PI * 2.0,
        clockwise: bool = true,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let cx = self.cx;
            let cy = self.cy;
            // `r0 || 0`
            let r0 = if self.r0 != 0.0 && !self.r0.is_nan() { self.r0 } else { 0.0 };
            let r0 = mathMax(r0, 0.0);
            let r = mathMax(self.r, 0.0);
            let dr = (r - r0) * 0.5;
            let rCenter = r0 + dr;
            let mut startAngle = self.startAngle;
            let endAngle = self.endAngle;
            let clockwise = self.clockwise;

            let PI2 = PI * 2.0;
            let lessThanCircle = if clockwise { endAngle - startAngle < PI2 } else { startAngle - endAngle < PI2 };

            if !lessThanCircle {
                // Normalize angles
                startAngle = endAngle - (if clockwise { PI2 } else { -PI2 });
            }

            let unitStartX = startAngle.cos();
            let unitStartY = startAngle.sin();
            let unitEndX = endAngle.cos();
            let unitEndY = endAngle.sin();

            if lessThanCircle {
                ctx.moveTo(unitStartX * r0 + cx, unitStartY * r0 + cy);
                ctx.arc(unitStartX * rCenter + cx, unitStartY * rCenter + cy, dr, -PI + startAngle, startAngle, !clockwise);
            } else {
                ctx.moveTo(unitStartX * r + cx, unitStartY * r + cy);
            }

            ctx.arc(cx, cy, r, startAngle, endAngle, !clockwise);

            ctx.arc(unitEndX * rCenter + cx, unitEndY * rCenter + cy, dr, endAngle - PI * 2.0, endAngle - PI, !clockwise);

            if r0 != 0.0 {
                ctx.arc(cx, cy, r0, endAngle, startAngle, clockwise);
            }

            // ctx.closePath();
        }
    }
}
