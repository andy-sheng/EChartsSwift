// Ported from zrender/src/graphic/shape/BezierCurve.ts — keep in sync with upstream
//! 贝塞尔曲线

use super::{shape, BuildOptions};
use crate::core::curve::{
    cubicAt, cubicDerivativeAt, cubicSubdivide, quadraticAt, quadraticDerivativeAt, quadraticSubdivide,
};
use crate::core::vector::{self as vec2, VectorArray};
use crate::core::PathProxy;

shape! {
    BezierCurveShape, "bezier-curve" {
        x1: f64 = 0.0,
        y1: f64 = 0.0,
        x2: f64 = 0.0,
        y2: f64 = 0.0,
        cpx1: f64 = 0.0,
        cpy1: f64 = 0.0,
        cpx2: Option<f64> = None,
        cpy2: Option<f64> = None,
        // Curve show percent, for animating
        percent: f64 = 1.0,
    }
    {
        fn strokedByDefault(&self) -> bool {
            true
        }

        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let BezierCurveShape { x1, y1, mut x2, mut y2, mut cpx1, mut cpy1, cpx2, cpy2, percent } = *self;
            if percent == 0.0 {
                return;
            }

            ctx.moveTo(x1, y1);

            if let (Some(mut cpx2), Some(mut cpy2)) = (cpx2, cpy2) {
                if percent < 1.0 {
                    [_, cpx1, cpx2, x2, ..] = cubicSubdivide(x1, cpx1, cpx2, x2, percent);
                    [_, cpy1, cpy2, y2, ..] = cubicSubdivide(y1, cpy1, cpy2, y2, percent);
                }
                ctx.bezierCurveTo(cpx1, cpy1, cpx2, cpy2, x2, y2);
            } else {
                if percent < 1.0 {
                    [_, cpx1, x2, ..] = quadraticSubdivide(x1, cpx1, x2, percent);
                    [_, cpy1, y2, ..] = quadraticSubdivide(y1, cpy1, y2, percent);
                }
                ctx.quadraticCurveTo(cpx1, cpy1, x2, y2);
            }
        }
    }
}

impl BezierCurveShape {
    fn someVectorAt(&self, t: f64, isTangent: bool) -> VectorArray {
        if self.cpx2.is_some() || self.cpy2.is_some() {
            let at = if isTangent { cubicDerivativeAt } else { cubicAt };
            let number = |v: Option<f64>| v.unwrap_or(f64::NAN);
            [
                at(self.x1, self.cpx1, number(self.cpx2), self.x2, t),
                at(self.y1, self.cpy1, number(self.cpy2), self.y2, t),
            ]
        } else {
            let at = if isTangent { quadraticDerivativeAt } else { quadraticAt };
            [at(self.x1, self.cpx1, self.x2, t), at(self.y1, self.cpy1, self.y2, t)]
        }
    }

    /// Get point at percent
    pub fn pointAt(&self, t: f64) -> VectorArray {
        self.someVectorAt(t, false)
    }

    /// Get tangent at percent
    pub fn tangentAt(&self, t: f64) -> VectorArray {
        vec2::normalize(self.someVectorAt(t, true))
    }
}
