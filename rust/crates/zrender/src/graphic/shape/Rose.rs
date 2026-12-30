// Ported from zrender/src/graphic/shape/Rose.ts — keep in sync with upstream

use super::{shape, BuildOptions};
use crate::core::PathProxy;
use jsvalue::Value;
use std::f64::consts::PI;

shape! {
    /// 玫瑰线
    RoseShape, "rose" {
        cx: f64 = 0.0,
        cy: f64 = 0.0,
        /// A list of numbers
        r: Value = Value::from(Vec::<Value>::new()),
        k: f64 = 0.0,
        n: f64 = 1.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let radian = PI / 180.0;
            let (k, n) = (self.k, self.n);

            ctx.moveTo(self.cx, self.cy);

            for r in self.r.as_array().into_iter().flatten() {
                let r = r.to_number();
                let mut j = 0.0;
                while j <= 360.0 * n {
                    let distance = r * (k / n * j % 360.0 * radian).sin();
                    ctx.lineTo(distance * (j * radian).cos() + self.cx, distance * (j * radian).sin() + self.cy);
                    j += 1.0;
                }
            }
        }

        fn strokedByDefault(&self) -> bool {
            true
        }
    }
}
