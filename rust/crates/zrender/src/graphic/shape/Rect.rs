// Ported from zrender/src/graphic/shape/Rect.ts — keep in sync with upstream
//! 矩形

use super::{shape, BuildOptions};
use crate::core::{BoundingRect, PathProxy};
use crate::graphic::helper::{roundRect, subPixelOptimize::subPixelOptimizeRect};
use jsvalue::Value;

shape! {
    RectShape, "rect" {
        /// 左上、右上、右下、左下角的半径依次为r1、r2、r3、r4
        /// r缩写为1         相当于 [1, 1, 1, 1]
        /// r缩写为[1]       相当于 [1, 1, 1, 1]
        /// r缩写为[1, 2]    相当于 [1, 2, 1, 2]
        /// r缩写为[1, 2, 3] 相当于 [1, 2, 3, 2]
        r: Value = Value::Undefined,
        x: f64 = 0.0,
        y: f64 = 0.0,
        width: f64 = 0.0,
        height: f64 = 0.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, options: &BuildOptions) {
            let mut rect = BoundingRect { x: self.x, y: self.y, width: self.width, height: self.height };
            if options.subPixelOptimize {
                rect = subPixelOptimizeRect(rect, options.lineWidth);
            }
            if !self.r.truthy() {
                ctx.rect(rect.x, rect.y, rect.width, rect.height);
            } else {
                roundRect::buildPath(ctx, rect.x, rect.y, rect.width, rect.height, &self.r);
            }
        }

        fn isZeroArea(&self) -> bool {
            self.width == 0.0 || self.height == 0.0 || self.width.is_nan() || self.height.is_nan()
        }
    }
}
