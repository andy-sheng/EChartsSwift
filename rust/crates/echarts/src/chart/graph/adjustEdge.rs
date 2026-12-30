// Ported from echarts/src/chart/graph/adjustEdge.ts — keep in sync with upstream

use zrender::core::curve::{quadraticAt, quadraticSubdivide};
use zrender::core::vector::{self as vec2, distanceSquare as v2DistSquare, VectorArray};

use super::graphHelper::{getEdgePoints, getOriginalEdgePoints, getSymbolSize, setEdgePoints};
use crate::data::Graph;

/// @return `t`, NaN if the points are NaN
fn intersectCurveCircle(curvePoints: &[VectorArray; 3], center: VectorArray, radius: f64) -> f64 {
    let [p0, p1, p2] = *curvePoints;
    let pointAt = |t: f64| [quadraticAt(p0[0], p1[0], p2[0], t), quadraticAt(p0[1], p1[1], p2[1], t)];

    let mut d = f64::INFINITY;
    let mut t = f64::NAN;
    let radiusSquare = radius * radius;
    let mut interval = 0.1;

    let mut _t = 0.1;
    while _t <= 0.9 {
        let diff = (v2DistSquare(pointAt(_t), center) - radiusSquare).abs();
        if diff < d {
            d = diff;
            t = _t;
        }
        _t += 0.1;
    }

    // Assume the segment is monotone，Find root through Bisection method
    // At most 32 iteration
    for _ in 0..32 {
        // let prev = t - interval;
        let next = t + interval;

        let diff = v2DistSquare(pointAt(t), center) - radiusSquare;
        if diff.abs() < 1e-2 {
            break;
        }

        // let prevDiff = v2DistSquare(v1, center) - radiusSquare;
        let nextDiff = v2DistSquare(pointAt(next), center) - radiusSquare;

        interval /= 2.0;
        if (diff < 0.0) == (nextDiff >= 0.0) {
            t += interval;
        } else {
            t -= interval;
        }
    }

    t
}

// Adjust edge to avoid
pub fn adjustEdge(graph: &Graph, scale: f64) {
    let scale = scale / 2.0;

    graph.eachEdge(|edge, _| {
        let linePoints = getEdgePoints(edge);
        if linePoints.len() < 2 {
            return;
        }
        let [fromSymbol, toSymbol] = ["fromSymbol", "toSymbol"].map(|key| {
            let symbol = edge.getVisual(key);
            symbol.truthy() && !symbol.is("none")
        });

        let originalPoints = getOriginalEdgePoints(edge).unwrap_or_else(|| linePoints.clone());
        // Quadratic curve
        if linePoints.len() > 2 && originalPoints.len() > 2 {
            let mut pts = [originalPoints[0], originalPoints[2], originalPoints[1]];
            if fromSymbol {
                let symbolSize = getSymbolSize(&edge.node1());

                let t = intersectCurveCircle(&pts, originalPoints[0], symbolSize * scale);
                // Subdivide and get the second
                for dim in 0..2 {
                    let tmp0 = quadraticSubdivide(pts[0][dim], pts[1][dim], pts[2][dim], t);
                    pts[0][dim] = tmp0[3];
                    pts[1][dim] = tmp0[4];
                }
            }
            if toSymbol {
                let symbolSize = getSymbolSize(&edge.node2());

                let t = intersectCurveCircle(&pts, originalPoints[1], symbolSize * scale);
                // Subdivide and get the first
                for dim in 0..2 {
                    let tmp0 = quadraticSubdivide(pts[0][dim], pts[1][dim], pts[2][dim], t);
                    pts[1][dim] = tmp0[1];
                    pts[2][dim] = tmp0[2];
                }
            }
            // Copy back to layout
            setEdgePoints(edge, &[pts[0], pts[2], pts[1]], Some(&originalPoints));
        }
        // Line
        else {
            let mut pts2 = [originalPoints[0], originalPoints[1]];

            let v = vec2::normalize(vec2::sub(pts2[1], pts2[0]));
            if fromSymbol {
                let symbolSize = getSymbolSize(&edge.node1());

                pts2[0] = vec2::scaleAndAdd(pts2[0], v, symbolSize * scale);
            }
            if toSymbol {
                let symbolSize = getSymbolSize(&edge.node2());

                pts2[1] = vec2::scaleAndAdd(pts2[1], v, -symbolSize * scale);
            }
            setEdgePoints(edge, &pts2, Some(&originalPoints));
        }
    });
}
