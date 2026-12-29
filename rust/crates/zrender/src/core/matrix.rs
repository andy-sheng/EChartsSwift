// Ported from zrender/src/core/matrix.ts — keep in sync with upstream

use super::vector::VectorArray;

/// 3x2矩阵操作类
pub type MatrixArray = [f64; 6];

/// Create a identity matrix.
pub fn create() -> MatrixArray {
    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
}
/// 设置矩阵为单位矩阵
pub use create as identity;

/// 矩阵相乘
pub fn mul(m1: &MatrixArray, m2: &MatrixArray) -> MatrixArray {
    [
        m1[0] * m2[0] + m1[2] * m2[1],
        m1[1] * m2[0] + m1[3] * m2[1],
        m1[0] * m2[2] + m1[2] * m2[3],
        m1[1] * m2[2] + m1[3] * m2[3],
        m1[0] * m2[4] + m1[2] * m2[5] + m1[4],
        m1[1] * m2[4] + m1[3] * m2[5] + m1[5],
    ]
}

/// 平移变换
pub fn translate(a: &MatrixArray, v: VectorArray) -> MatrixArray {
    [a[0], a[1], a[2], a[3], a[4] + v[0], a[5] + v[1]]
}

/// Suppose positive y is towards screen-bottom and positive x is towards screen-right;
/// positive rotation means rotating anticlockwise. (opposite to CSS transform rotate)
///
/// upstream: `pivot` is [0, 0] by default.
pub fn rotate(a: &MatrixArray, rad: f64, pivot: VectorArray) -> MatrixArray {
    let [aa, ab, ac, ad, atx, aty] = *a;
    let st = rad.sin();
    let ct = rad.cos();
    [
        aa * ct + ab * st,
        -aa * st + ab * ct,
        ac * ct + ad * st,
        -ac * st + ct * ad,
        ct * (atx - pivot[0]) + st * (aty - pivot[1]) + pivot[0],
        ct * (aty - pivot[1]) - st * (atx - pivot[0]) + pivot[1],
    ]
}

/// 缩放变换
pub fn scale(a: &MatrixArray, v: VectorArray) -> MatrixArray {
    let [vx, vy] = v;
    [a[0] * vx, a[1] * vy, a[2] * vx, a[3] * vy, a[4] * vx, a[5] * vy]
}

/// 求逆矩阵
pub fn invert(a: &MatrixArray) -> Option<MatrixArray> {
    let [aa, ab, ac, ad, atx, aty] = *a;
    let mut det = aa * ad - ab * ac;
    if det == 0.0 || det.is_nan() {
        return None;
    }
    det = 1.0 / det;
    Some([
        ad * det,
        -ab * det,
        -ac * det,
        aa * det,
        (ac * aty - ad * atx) * det,
        (ab * atx - aa * aty) * det,
    ])
}
