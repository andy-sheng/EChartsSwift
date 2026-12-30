// Ported from zrender/src/graphic/helper/smoothBezier.ts — keep in sync with upstream

use crate::core::vector::{
    add as v2Add, distance as v2Distance, max as v2Max, min as v2Min, scale as v2Scale, sub as v2Sub, VectorArray,
};

/// 贝塞尔平滑曲线
///
/// - `points` 线段顶点数组
/// - `smooth` 平滑等级, 0-1
/// - `constraint` 将计算出来的控制点约束在一个包围盒内
///   比如 [[0, 0], [100, 100]], 这个包围盒会与
///   整个折线的包围盒做一个并集用来约束控制点。
///
/// Returns 计算出来的控制点数组
pub fn smoothBezier(
    points: &[VectorArray], smooth: f64, isLoop: bool, constraint: Option<[VectorArray; 2]>,
) -> Vec<VectorArray> {
    let mut cps = Vec::with_capacity(points.len() * 2);

    let limits = constraint.map(|constraint| {
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for p in points {
            min = v2Min(min, *p);
            max = v2Max(max, *p);
        }
        // 与指定的包围盒做并集
        (v2Min(min, constraint[0]), v2Max(max, constraint[1]))
    });

    let len = points.len();
    for (i, &point) in points.iter().enumerate() {
        let (prevPoint, nextPoint) = if isLoop {
            (points[if i > 0 { i - 1 } else { len - 1 }], points[(i + 1) % len])
        } else {
            if i == 0 || i == len - 1 {
                cps.push(point);
                continue;
            }
            (points[i - 1], points[i + 1])
        };

        // use degree to scale the handle length
        let v = v2Scale(v2Sub(nextPoint, prevPoint), smooth);

        let mut d0 = v2Distance(point, prevPoint);
        let mut d1 = v2Distance(point, nextPoint);
        let sum = d0 + d1;
        if sum != 0.0 {
            d0 /= sum;
            d1 /= sum;
        }

        let mut cp0 = v2Add(point, v2Scale(v, -d0));
        let mut cp1 = v2Add(point, v2Scale(v, d1));
        if let Some((min, max)) = limits {
            cp0 = v2Min(v2Max(cp0, min), max);
            cp1 = v2Min(v2Max(cp1, min), max);
        }
        cps.push(cp0);
        cps.push(cp1);
    }

    if isLoop && !cps.is_empty() {
        cps.rotate_left(1);
    }

    cps
}
