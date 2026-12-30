// Ported from zrender/src/graphic/shape/Trochoid.ts — keep in sync with upstream

use super::{shape, BuildOptions};
use crate::core::PathProxy;
use jsvalue::Value;
use std::f64::consts::PI;

shape! {
    /// 内外旋轮曲线
    TrochoidShape, "trochoid" {
        cx: f64 = 0.0,
        cy: f64 = 0.0,
        r: f64 = 0.0,
        r0: f64 = 0.0,
        d: f64 = 0.0,
        /// 'out' or 'in'
        location: Value = "out".into(),
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let R = self.r;
            let r = self.r0;
            let d = self.d;
            let delta = if self.location.is("out") { 1.0 } else { -1.0 };

            if self.location.truthy() && R <= r {
                return;
            }

            let distance = R + delta * r;
            ctx.moveTo(distance - delta * d + self.cx, self.cy);

            // 计算结束时的i
            let mut num = 1.0;
            // upstream never ends if the radiuses have no common multiple.
            while (r * num) % distance != 0.0 && num < 1e4 {
                num += 1.0;
            }

            let mut i = 1.0;
            loop {
                let theta = PI / 180.0 * i;
                let inner = (R / r + delta) * theta;
                ctx.lineTo(
                    distance * theta.cos() - delta * d * inner.cos() + self.cx,
                    distance * theta.sin() - d * inner.sin() + self.cy,
                );
                i += 1.0;
                if i > (r * num) / distance * 360.0 || r == 0.0 {
                    break;
                }
            }
        }

        fn strokedByDefault(&self) -> bool {
            true
        }
    }
}
