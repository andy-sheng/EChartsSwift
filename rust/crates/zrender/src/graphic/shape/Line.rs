// Ported from zrender/src/graphic/shape/Line.ts — keep in sync with upstream
//! 直线

use super::{shape, BuildOptions};
use crate::core::vector::VectorArray;
use crate::core::PathProxy;
use crate::graphic::helper::subPixelOptimize::subPixelOptimizeLine;

shape! {
    LineShape, "line" {
        // Start point
        x1: f64 = 0.0,
        y1: f64 = 0.0,
        // End point
        x2: f64 = 0.0,
        y2: f64 = 0.0,
        percent: f64 = 1.0,
    }
    {
        fn strokedByDefault(&self) -> bool {
            true
        }

        fn buildPath(&self, ctx: &mut PathProxy, options: &BuildOptions) {
            let mut line = [self.x1, self.y1, self.x2, self.y2];
            if options.subPixelOptimize {
                line = subPixelOptimizeLine(line, options.lineWidth);
            }
            let [x1, y1, mut x2, mut y2] = line;

            let percent = self.percent;
            if percent == 0.0 {
                return;
            }

            ctx.moveTo(x1, y1);

            if percent < 1.0 {
                x2 = x1 * (1.0 - percent) + x2 * percent;
                y2 = y1 * (1.0 - percent) + y2 * percent;
            }
            ctx.lineTo(x2, y2);
        }
    }
}

impl LineShape {
    /// Get point at percent
    pub fn pointAt(&self, p: f64) -> VectorArray {
        [self.x1 * (1.0 - p) + self.x2 * p, self.y1 * (1.0 - p) + self.y2 * p]
    }
}
