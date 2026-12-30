// Ported from zrender/src/graphic/shape/Sector.ts — keep in sync with upstream

use super::{shape, BuildOptions};
use crate::core::PathProxy;
use crate::graphic::helper::roundSector;
use jsvalue::Value;
use std::f64::consts::PI;

shape! {
    SectorShape, "sector" {
        cx: f64 = 0.0,
        cy: f64 = 0.0,
        r0: f64 = 0.0,
        r: f64 = 0.0,
        startAngle: f64 = 0.0,
        endAngle: f64 = PI * 2.0,
        clockwise: bool = true,
        /// Corner radius of sector
        ///
        /// clockwise, from inside to outside, four corners are
        /// inner start -> inner end
        /// outer start -> outer end
        ///
        /// 5               => [5, 5, 5, 5]
        /// [5]             => [5, 5, 0, 0]
        /// [5, 10]         => [5, 5, 10, 10]
        /// [5, 10, 15]     => [5, 10, 15, 15]
        /// [5, 10, 15, 20] => [5, 10, 15, 20]
        cornerRadius: Value = Value::Num(0.0),
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            roundSector::buildPath(ctx, self);
        }

        fn isZeroArea(&self) -> bool {
            self.startAngle == self.endAngle || self.r == self.r0
        }
    }
}
