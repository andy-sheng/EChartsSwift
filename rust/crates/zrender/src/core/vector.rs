// Ported from zrender/src/core/vector.ts — keep in sync with upstream

use super::jsMath;
use super::matrix::MatrixArray;

pub type VectorArray = [f64; 2];

/// 创建一个向量
pub fn create() -> VectorArray {
    [0.0, 0.0]
}

/// 向量相加
pub fn add(v1: VectorArray, v2: VectorArray) -> VectorArray {
    [v1[0] + v2[0], v1[1] + v2[1]]
}

/// 向量缩放后相加
pub fn scaleAndAdd(v1: VectorArray, v2: VectorArray, a: f64) -> VectorArray {
    [v1[0] + v2[0] * a, v1[1] + v2[1] * a]
}

/// 向量相减
pub fn sub(v1: VectorArray, v2: VectorArray) -> VectorArray {
    [v1[0] - v2[0], v1[1] - v2[1]]
}

/// 向量长度
pub fn len(v: VectorArray) -> f64 {
    lenSquare(v).sqrt()
}

/// 向量长度平方
pub fn lenSquare(v: VectorArray) -> f64 {
    v[0] * v[0] + v[1] * v[1]
}

/// 向量乘法
pub fn mul(v1: VectorArray, v2: VectorArray) -> VectorArray {
    [v1[0] * v2[0], v1[1] * v2[1]]
}

/// 向量除法
pub fn div(v1: VectorArray, v2: VectorArray) -> VectorArray {
    [v1[0] / v2[0], v1[1] / v2[1]]
}

/// 向量点乘
pub fn dot(v1: VectorArray, v2: VectorArray) -> f64 {
    v1[0] * v2[0] + v1[1] * v2[1]
}

/// 向量缩放
pub fn scale(v: VectorArray, s: f64) -> VectorArray {
    [v[0] * s, v[1] * s]
}

/// 向量归一化
pub fn normalize(v: VectorArray) -> VectorArray {
    let d = len(v);
    if d == 0.0 { [0.0, 0.0] } else { [v[0] / d, v[1] / d] }
}

/// 计算向量间距离
pub fn distance(v1: VectorArray, v2: VectorArray) -> f64 {
    distanceSquare(v1, v2).sqrt()
}
pub use distance as dist;

/// 向量距离平方
pub fn distanceSquare(v1: VectorArray, v2: VectorArray) -> f64 {
    (v1[0] - v2[0]) * (v1[0] - v2[0]) + (v1[1] - v2[1]) * (v1[1] - v2[1])
}
pub use distanceSquare as distSquare;

/// 求负向量
pub fn negate(v: VectorArray) -> VectorArray {
    [-v[0], -v[1]]
}

/// 插值两个点
pub fn lerp(v1: VectorArray, v2: VectorArray, t: f64) -> VectorArray {
    [v1[0] + t * (v2[0] - v1[0]), v1[1] + t * (v2[1] - v1[1])]
}

/// 矩阵左乘向量
pub fn applyTransform(v: VectorArray, m: &MatrixArray) -> VectorArray {
    let [x, y] = v;
    [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
}

/// 求两个向量最小值
pub fn min(v1: VectorArray, v2: VectorArray) -> VectorArray {
    [jsMath::min(v1[0], v2[0]), jsMath::min(v1[1], v2[1])]
}

/// 求两个向量最大值
pub fn max(v1: VectorArray, v2: VectorArray) -> VectorArray {
    [jsMath::max(v1[0], v2[0]), jsMath::max(v1[1], v2[1])]
}
