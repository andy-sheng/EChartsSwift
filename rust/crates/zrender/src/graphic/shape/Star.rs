// Ported from zrender/src/graphic/shape/Star.ts — keep in sync with upstream

use super::{shape, BuildOptions};
use crate::core::PathProxy;
use std::f64::consts::PI;

shape! {
    /// n角星（n>3）
    StarShape, "star" {
        cx: f64 = 0.0,
        cy: f64 = 0.0,
        n: f64 = 3.0,
        r0: Option<f64> = None,
        r: f64 = 0.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let n = self.n;
            if n.is_nan() || n < 2.0 {
                return;
            }

            let r = self.r;
            // 如果未指定内部顶点外接圆半径，则自动计算
            let r0 = self.r0.unwrap_or_else(|| {
                if n > 4.0 {
                    // 相隔的外部顶点的连线的交点，
                    // 被取为内部交点，以此计算r0
                    r * (2.0 * PI / n).cos() / (PI / n).cos()
                } else {
                    // 二三四角星的特殊处理
                    r / 3.0
                }
            });

            let dStep = PI / n;
            let mut deg = -PI / 2.0;
            // 记录边界点，用于判断inside
            ctx.moveTo(self.cx + r * deg.cos(), self.cy + r * deg.sin());
            deg += dStep;
            let mut i = 0;
            while f64::from(i) < n * 2.0 - 1.0 {
                let ri = if i % 2 == 0 { r0 } else { r };
                ctx.lineTo(self.cx + ri * deg.cos(), self.cy + ri * deg.sin());
                deg += dStep;
                i += 1;
            }

            ctx.closePath();
        }
    }
}
