// Ported from zrender/src/graphic/shape/Ellipse.ts — keep in sync with upstream
//! 椭圆形状

use super::{shape, BuildOptions};
use crate::core::PathProxy;

shape! {
    EllipseShape, "ellipse" { cx: f64 = 0.0, cy: f64 = 0.0, rx: f64 = 0.0, ry: f64 = 0.0 }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let k = 0.5522848;
            let x = self.cx;
            let y = self.cy;
            let a = self.rx;
            let b = self.ry;
            let ox = a * k; // 水平控制点偏移量
            let oy = b * k; // 垂直控制点偏移量
            // 从椭圆的左端点开始顺时针绘制四条三次贝塞尔曲线
            ctx.moveTo(x - a, y);
            ctx.bezierCurveTo(x - a, y - oy, x - ox, y - b, x, y - b);
            ctx.bezierCurveTo(x + ox, y - b, x + a, y - oy, x + a, y);
            ctx.bezierCurveTo(x + a, y + oy, x + ox, y + b, x, y + b);
            ctx.bezierCurveTo(x - ox, y + b, x - a, y + oy, x - a, y);
            ctx.closePath();
        }
    }
}
