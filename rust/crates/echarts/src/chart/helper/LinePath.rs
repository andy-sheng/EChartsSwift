// Ported from echarts/src/chart/helper/LinePath.ts — keep in sync with upstream
//! Line path for bezier and straight line draw

use zrender::core::vector::{self as vec2, VectorArray};
use zrender::core::PathProxy;
use zrender::graphic::shape::{shape, BezierCurveShape, BuildOptions, LineShape};

shape! {
    /// upstream: `StraightLineShape` and `CurveShape`
    ECLinePathShape, "ec-line" {
        // Start point
        x1: f64 = 0.0,
        y1: f64 = 0.0,
        // End point
        x2: f64 = 0.0,
        y2: f64 = 0.0,

        percent: f64 = 1.0,

        // The line is straight if one of them is NaN.
        cpx1: f64 = f64::NAN,
        cpy1: f64 = f64::NAN,
    }
    {
        // upstream: `getDefaultStyle`, `tokens.color.neutral99` is the black of all stroked shapes
        fn strokedByDefault(&self) -> bool {
            true
        }

        fn buildPath(&self, ctx: &mut PathProxy, options: &BuildOptions) {
            if isStraightLine(self) {
                self.straightLine().buildPath(ctx, options);
            } else {
                self.bezierCurve().buildPath(ctx, options);
            }
        }
    }
}

fn isStraightLine(shape: &ECLinePathShape) -> bool {
    shape.cpx1.is_nan() || shape.cpy1.is_nan()
}

impl ECLinePathShape {
    fn straightLine(&self) -> LineShape {
        let ECLinePathShape { x1, y1, x2, y2, percent, .. } = *self;
        LineShape { x1, y1, x2, y2, percent }
    }

    fn bezierCurve(&self) -> BezierCurveShape {
        let ECLinePathShape { x1, y1, x2, y2, percent, cpx1, cpy1 } = *self;
        BezierCurveShape { x1, y1, x2, y2, cpx1, cpy1, percent, ..BezierCurveShape::default() }
    }

    pub fn pointAt(&self, t: f64) -> VectorArray {
        if isStraightLine(self) { self.straightLine().pointAt(t) } else { self.bezierCurve().pointAt(t) }
    }

    pub fn tangentAt(&self, t: f64) -> VectorArray {
        let p = if isStraightLine(self) {
            [self.x2 - self.x1, self.y2 - self.y1]
        } else {
            self.bezierCurve().tangentAt(t)
        };
        vec2::normalize(p)
    }
}
