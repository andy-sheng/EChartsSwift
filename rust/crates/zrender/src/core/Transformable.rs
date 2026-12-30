// Ported from zrender/src/core/Transformable.ts — keep in sync with upstream
//! 提供变换扩展

use super::matrix::{self, MatrixArray};
use super::vector::{self, VectorArray};
use std::f64::consts::PI;

const EPSILON: f64 = 5e-5;

/// What `if (value)` is in JavaScript, where a missing number is NaN.
fn truthy(value: f64) -> bool {
    value != 0.0 && !value.is_nan()
}

fn isNotAroundZero(val: f64) -> bool {
    val > EPSILON || val < -EPSILON
}

/// upstream: a base class with a `parent`. Here the element has one of these, and passes the matrix of its parent.
#[derive(Debug, Clone, PartialEq)]
pub struct Transformable {
    pub x: f64,
    pub y: f64,

    pub scaleX: f64,
    pub scaleY: f64,

    pub skewX: f64,
    pub skewY: f64,

    // Suppose positive y is towards screen-bottom and positive x is towards screen-right;
    // positive rotation means rotating anticlockwise. (opposite to CSS transform rotate)
    pub rotation: f64,

    /// Will translated the element to the anchor position before applying other transforms.
    pub anchorX: f64,
    pub anchorY: f64,
    /// Origin of scale, rotation, skew
    pub originX: f64,
    pub originY: f64,

    /// Scale ratio
    pub globalScaleRatio: f64,

    pub transform: Option<MatrixArray>,
    pub invTransform: Option<MatrixArray>,
}

impl Default for Transformable {
    fn default() -> Transformable {
        Transformable {
            x: 0.0,
            y: 0.0,
            scaleX: 1.0,
            scaleY: 1.0,
            skewX: 0.0,
            skewY: 0.0,
            rotation: 0.0,
            anchorX: 0.0,
            anchorY: 0.0,
            originX: 0.0,
            originY: 0.0,
            globalScaleRatio: 1.0,
            transform: None,
            invTransform: None,
        }
    }
}

pub const TRANSFORMABLE_PROPS: [&str; 11] =
    ["x", "y", "originX", "originY", "anchorX", "anchorY", "rotation", "scaleX", "scaleY", "skewX", "skewY"];

impl Transformable {
    /// One of `TRANSFORMABLE_PROPS`.
    pub fn prop(&self, key: &str) -> Option<f64> {
        Some(match key {
            "x" => self.x,
            "y" => self.y,
            "originX" => self.originX,
            "originY" => self.originY,
            "anchorX" => self.anchorX,
            "anchorY" => self.anchorY,
            "rotation" => self.rotation,
            "scaleX" => self.scaleX,
            "scaleY" => self.scaleY,
            "skewX" => self.skewX,
            "skewY" => self.skewY,
            _ => return None,
        })
    }

    /// One of `TRANSFORMABLE_PROPS`.
    pub fn propMut(&mut self, key: &str) -> Option<&mut f64> {
        Some(match key {
            "x" => &mut self.x,
            "y" => &mut self.y,
            "originX" => &mut self.originX,
            "originY" => &mut self.originY,
            "anchorX" => &mut self.anchorX,
            "anchorY" => &mut self.anchorY,
            "rotation" => &mut self.rotation,
            "scaleX" => &mut self.scaleX,
            "scaleY" => &mut self.scaleY,
            "skewX" => &mut self.skewX,
            "skewY" => &mut self.skewY,
            _ => return None,
        })
    }

    /// If needs to compute transform
    pub fn needLocalTransform(&self) -> bool {
        isNotAroundZero(self.rotation)
            || isNotAroundZero(self.x)
            || isNotAroundZero(self.y)
            || isNotAroundZero(self.scaleX - 1.0)
            || isNotAroundZero(self.scaleY - 1.0)
            || isNotAroundZero(self.skewX)
            || isNotAroundZero(self.skewY)
    }

    /// Update global transform
    pub fn updateTransform(&mut self, parentTransform: Option<&MatrixArray>) {
        let needLocalTransform = self.needLocalTransform();

        if !needLocalTransform && parentTransform.is_none() {
            if self.transform.is_some() {
                self.transform = Some(matrix::create());
                // reset invTransform
                self.invTransform = None;
            }
            return;
        }

        // 应用父节点变换
        let m = match (needLocalTransform, parentTransform) {
            (true, Some(parent)) => matrix::mul(parent, &self.getLocalTransform()),
            (true, None) => self.getLocalTransform(),
            (false, Some(parent)) => *parent,
            (false, None) => return,
        };
        // 保存这个变换矩阵
        self.transform = Some(m);

        let m = self._resolveGlobalScaleRatio(m);
        self.transform = Some(m);

        // The old one stays if there is no inverse.
        let inverse = matrix::invert(&m).or(self.invTransform).unwrap_or_else(matrix::create);
        self.invTransform = Some(inverse);
    }

    fn _resolveGlobalScaleRatio(&self, mut m: MatrixArray) -> MatrixArray {
        let globalScaleRatio = self.globalScaleRatio;
        if globalScaleRatio != 1.0 {
            let factor = |scale: f64| {
                let rel = if scale < 0.0 { -1.0 } else { 1.0 };
                let s = ((scale - rel) * globalScaleRatio + rel) / scale;
                if s.is_nan() { 0.0 } else { s }
            };
            let [scaleX, scaleY] = self.getGlobalScale();
            let sx = factor(scaleX);
            let sy = factor(scaleY);

            m[0] *= sx;
            m[1] *= sx;
            m[2] *= sy;
            m[3] *= sy;
        }
        m
    }

    pub fn setLocalTransform(&mut self, m: &MatrixArray) {
        let mut sx = m[0] * m[0] + m[1] * m[1];
        let mut sy = m[2] * m[2] + m[3] * m[3];

        let rotation = m[1].atan2(m[0]);

        let shearX = PI / 2.0 + rotation - m[3].atan2(m[2]);
        sy = sy.sqrt() * shearX.cos();
        sx = sx.sqrt();

        self.skewX = shearX;
        self.skewY = 0.0;
        self.rotation = -rotation;

        self.x = m[4];
        self.y = m[5];
        self.scaleX = sx;
        self.scaleY = sy;

        self.originX = 0.0;
        self.originY = 0.0;
    }

    /// 分解`transform`矩阵到`position`, `rotation`, `scale`
    ///
    /// `parentInvTransform`: the `invTransform` of a parent that has a `transform`.
    pub fn decomposeTransform(&mut self, parentInvTransform: Option<&MatrixArray>) {
        let Some(mut m) = self.transform else { return };
        if let Some(parent) = parentInvTransform {
            // Get local transform and decompose them to position, scale, rotation
            m = matrix::mul(parent, &m);
        }
        let ox = self.originX;
        let oy = self.originY;
        if truthy(ox) || truthy(oy) {
            m = matrix::mul(&m, &[1.0, 0.0, 0.0, 1.0, ox, oy]);
            m[4] -= ox;
            m[5] -= oy;
        }

        self.setLocalTransform(&m);
    }

    /// Get global scale
    pub fn getGlobalScale(&self) -> VectorArray {
        let Some(m) = self.transform else { return [1.0, 1.0] };
        let sx = (m[0] * m[0] + m[1] * m[1]).sqrt();
        let sy = (m[2] * m[2] + m[3] * m[3]).sqrt();
        [if m[0] < 0.0 { -sx } else { sx }, if m[3] < 0.0 { -sy } else { sy }]
    }

    /// 变换坐标位置到 shape 的局部坐标空间
    pub fn transformCoordToLocal(&self, x: f64, y: f64) -> VectorArray {
        self.invTransform.map_or([x, y], |m| vector::applyTransform([x, y], &m))
    }

    /// 变换局部坐标位置到全局坐标空间
    pub fn transformCoordToGlobal(&self, x: f64, y: f64) -> VectorArray {
        self.transform.map_or([x, y], |m| vector::applyTransform([x, y], &m))
    }

    pub fn getLineScale(&self) -> f64 {
        // Get the line scale.
        // Determinant of `m` means how much the area is enlarged by the
        // transformation. So its square root can be used as a scale factor
        // for width.
        match self.transform {
            Some(m) if (m[0] - 1.0).abs() > 1e-10 && (m[3] - 1.0).abs() > 1e-10 => {
                (m[0] * m[3] - m[2] * m[1]).abs().sqrt()
            }
            _ => 1.0,
        }
    }

    pub fn copyTransform(&mut self, source: &Transformable) {
        *self = Transformable {
            globalScaleRatio: self.globalScaleRatio,
            transform: self.transform,
            invTransform: self.invTransform,
            ..source.clone()
        };
    }

    /// Get computed local transform
    pub fn getLocalTransform(&self) -> MatrixArray {
        let ox = self.originX;
        let oy = self.originY;
        let sx = self.scaleX;
        let sy = self.scaleY;
        let ax = self.anchorX;
        let ay = self.anchorY;
        let skewX = if truthy(self.skewX) { self.skewX.tan() } else { 0.0 };
        // TODO: zrender use different hand in coordinate system and y axis is inversed.
        let skewY = if truthy(self.skewY) { (-self.skewY).tan() } else { 0.0 };

        // The order of transform (-anchor * -origin * scale * skew * rotate * origin * translate).
        // We merge (-origin * scale * skew) into one. Also did identity in these operations.
        // origin
        let mut m = matrix::create();
        if truthy(ox) || truthy(oy) || truthy(ax) || truthy(ay) {
            let dx = ox + ax;
            let dy = oy + ay;
            m[4] = -dx * sx - skewX * dy * sy;
            m[5] = -dy * sy - skewY * dx * sx;
        }
        // scale
        m[0] = sx;
        m[3] = sy;
        // skew
        m[1] = skewY * sx;
        m[2] = skewX * sy;

        // Apply rotation
        if truthy(self.rotation) {
            m = matrix::rotate(&m, self.rotation, [0.0, 0.0]);
        }

        // Translate back from origin and apply translation
        m[4] += ox + self.x;
        m[5] += oy + self.y;
        m
    }
}
