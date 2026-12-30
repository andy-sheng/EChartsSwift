// Ported from echarts/src/label/labelGuideHelper.ts — keep in sync with upstream

use std::f64::consts::PI;

use jsvalue::{obj, Object, Value};
use zrender::contain::util::normalizeRadian;
use zrender::core::curve::{cubicProjectPoint, quadraticProjectPoint};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::matrix::invert;
use zrender::core::vector::{self, VectorArray};
use zrender::core::{BoundingRect, PathProxy, Point, CMD};
use zrender::graphic::shape::{BuildOptions, Points};
use zrender::graphic::Path;
use zrender::El;

use super::labelStyle::{getLabelStatesModels, LabelStatesModels};
use crate::model::Model;
use crate::util::states::DISPLAY_STATES;

const PI2: f64 = PI * 2.0;

const DEFAULT_SEARCH_SPACE: [&str; 4] = ["top", "right", "bottom", "left"];

/// @return the point and the direction
fn getCandidateAnchor(pos: &str, distance: f64, rect: &BoundingRect) -> [Point; 2] {
    let BoundingRect { x, y, width, height } = *rect;
    let point = |x, y| Point { x, y };
    match pos {
        "top" => [point(x + width / 2.0, y - distance), point(0.0, -1.0)],
        "bottom" => [point(x + width / 2.0, y + height + distance), point(0.0, 1.0)],
        "left" => [point(x - distance, y + height / 2.0), point(-1.0, 0.0)],
        _ => [point(x + width + distance, y + height / 2.0), point(1.0, 0.0)],
    }
}

/// A distance and the projected point. All `project…` and `nearest…` functions return it.
type Projected = (f64, VectorArray);

#[allow(clippy::too_many_arguments)]
fn projectPointToArc(
    cx: f64, cy: f64, r: f64, mut startAngle: f64, mut endAngle: f64, anticlockwise: bool, mut x: f64, mut y: f64,
) -> Projected {
    x -= cx;
    y -= cy;
    let d = (x * x + y * y).sqrt();
    x /= d;
    y /= d;

    // Intersect point.
    let ox = x * r + cx;
    let oy = y * r + cy;

    if (startAngle - endAngle).abs() % PI2 < 1e-4 {
        // Is a circle
        return (d - r, [ox, oy]);
    }

    if anticlockwise {
        (startAngle, endAngle) = (normalizeRadian(endAngle), normalizeRadian(startAngle));
    } else {
        startAngle = normalizeRadian(startAngle);
        endAngle = normalizeRadian(endAngle);
    }
    if startAngle > endAngle {
        endAngle += PI2;
    }

    let mut angle = y.atan2(x);
    if angle < 0.0 {
        angle += PI2;
    }
    if (angle >= startAngle && angle <= endAngle) || (angle + PI2 >= startAngle && angle + PI2 <= endAngle) {
        // Project point is on the arc.
        return (d - r, [ox, oy]);
    }

    let x1 = r * startAngle.cos() + cx;
    let y1 = r * startAngle.sin() + cy;

    let x2 = r * endAngle.cos() + cx;
    let y2 = r * endAngle.sin() + cy;

    let d1 = (x1 - x) * (x1 - x) + (y1 - y) * (y1 - y);
    let d2 = (x2 - x) * (x2 - x) + (y2 - y) * (y2 - y);

    if d1 < d2 {
        (d1.sqrt(), [x1, y1])
    } else {
        (d2.sqrt(), [x2, y2])
    }
}

fn projectPointToLine([x1, y1]: VectorArray, [x2, y2]: VectorArray, [x, y]: VectorArray, limitToEnds: bool) -> Projected {
    let dx = x - x1;
    let dy = y - y1;

    let mut dx1 = x2 - x1;
    let mut dy1 = y2 - y1;

    let lineLen = (dx1 * dx1 + dy1 * dy1).sqrt();
    dx1 /= lineLen;
    dy1 /= lineLen;

    // dot product
    let projectedLen = dx * dx1 + dy * dy1;
    let mut t = projectedLen / lineLen;
    if limitToEnds {
        t = mathMin(mathMax(t, 0.0), 1.0);
    }
    t *= lineLen;
    let ox = x1 + t * dx1;
    let oy = y1 + t * dy1;

    (((ox - x) * (ox - x) + (oy - y) * (oy - y)).sqrt(), [ox, oy])
}

fn projectPointToRect(
    mut x1: f64, mut y1: f64, mut width: f64, mut height: f64, x: f64, y: f64,
) -> Projected {
    if width < 0.0 {
        x1 += width;
        width = -width;
    }
    if height < 0.0 {
        y1 += height;
        height = -height;
    }
    let x2 = x1 + width;
    let y2 = y1 + height;

    let ox = mathMin(mathMax(x, x1), x2);
    let oy = mathMin(mathMax(y, y1), y2);

    (((ox - x) * (ox - x) + (oy - y) * (oy - y)).sqrt(), [ox, oy])
}

fn nearestPointOnRect(pt: Point, rect: &BoundingRect) -> Projected {
    projectPointToRect(rect.x, rect.y, rect.width, rect.height, pt.x, pt.y)
}

/// Calculate min distance corresponding point.
/// This method won't evaluate if point is in the path.
fn nearestPointOnPath(pt: Point, path: &PathProxy) -> Projected {
    let [mut xi, mut yi, mut x0, mut y0] = [0.0; 4];

    let mut minDist = f64::INFINITY;
    let mut out = [f64::NAN; 2];

    let data = &path.data;
    let Point { x, y } = pt;

    let mut i = 0;
    while i < data.len() {
        let cmd = data[i];
        i += 1;

        if i == 1 {
            xi = data[i];
            yi = data[i + 1];
            x0 = xi;
            y0 = yi;
        }

        let mut projected = (minDist, out);

        if cmd == CMD::M {
            // moveTo 命令重新创建一个新的 subpath, 并且更新新的起点
            // 在 closePath 的时候使用
            x0 = data[i];
            y0 = data[i + 1];
            i += 2;
            xi = x0;
            yi = y0;
        } else if cmd == CMD::L {
            let to = [data[i], data[i + 1]];
            i += 2;
            projected = projectPointToLine([xi, yi], to, [x, y], true);
            [xi, yi] = to;
        } else if cmd == CMD::C {
            let to = [data[i + 4], data[i + 5]];
            projected = cubicProjectPoint(
                xi, yi, data[i], data[i + 1], data[i + 2], data[i + 3], to[0], to[1], x, y,
            );
            i += 6;

            [xi, yi] = to;
        } else if cmd == CMD::Q {
            let to = [data[i + 2], data[i + 3]];
            projected = quadraticProjectPoint(xi, yi, data[i], data[i + 1], to[0], to[1], x, y);
            i += 4;
            [xi, yi] = to;
        } else if cmd == CMD::A {
            // TODO Arc 判断的开销比较大
            // TODO Arc 旋转
            let [cx, cy, rx, ry, theta, dTheta, _, clockwise] = std::array::from_fn(|j| data[i + j]);
            i += 8;
            let anticlockwise = 1.0 - clockwise != 0.0;
            // zr 使用scale来模拟椭圆, 这里也对x做一定的缩放
            let _x = (x - cx) * ry / rx + cx;
            projected = projectPointToArc(cx, cy, ry, theta, theta + dTheta, anticlockwise, _x, y);
            xi = (theta + dTheta).cos() * rx + cx;
            yi = (theta + dTheta).sin() * ry + cy;
        } else if cmd == CMD::R {
            let [width, height] = [data[i + 2], data[i + 3]];
            x0 = data[i];
            y0 = data[i + 1];
            i += 4;
            [xi, yi] = [x0, y0];
            projected = projectPointToRect(x0, y0, width, height, x, y);
        } else if cmd == CMD::Z {
            projected = projectPointToLine([xi, yi], [x0, y0], [x, y], true);

            xi = x0;
            yi = y0;
        }

        if projected.0 < minDist {
            (minDist, out) = projected;
        }
    }

    (minDist, out)
}

/// Calculate a proper guide line based on the label position and graphic element definition
///
/// `textGuideLineConfig` of the target can have `anchor` (a point `[x, y]`) and `candidates`.
pub fn updateLabelLinePoints(target: &El, labelLineModel: &Model) {
    let labelLine = target.getTextGuideLine();
    let label = target.getTextContent();
    // Needs to create text guide in each charts.
    let (Some(label), Some(labelLine)) = (label, labelLine) else { return };

    let labelGuideConfig = target.textGuideLineConfig.borrow().clone().unwrap_or_default();

    let mut points = [[0.0; 2]; 3];

    let searchSpace = match labelGuideConfig.at("candidates").as_array() {
        Some(candidates) => candidates.iter().filter_map(Value::as_str).collect(),
        None => DEFAULT_SEARCH_SPACE.to_vec(),
    };
    let mut labelRect = label.getBoundingRect();
    labelRect.applyTransform(label.getComputedTransform().as_ref());

    let mut minDist = f64::INFINITY;
    let anchorPoint = labelGuideConfig.at("anchor").as_array().map(|anchor| {
        let [x, y] = [0, 1].map(|i| anchor.get(i).map_or(f64::NAN, Value::to_number));
        Point { x, y }
    });
    let targetTransform = target.getComputedTransform();
    let targetInversedTransform = targetTransform.as_ref().and_then(invert);
    let len = labelLineModel.get("length2").or_falsy(0.0).to_number();

    let transform = |point: Point, transform: &Option<_>| transform.as_ref().map_or(point, |m| point.transform(m));
    let mut pt2 = anchorPoint.unwrap_or_default();
    for candidate in searchSpace {
        let [pt0, dir] = getCandidateAnchor(candidate, 0.0, &labelRect);
        // Transform to target coord space.
        let pt1 = transform(pt0.scaleAndAdd(dir, len), &targetInversedTransform);

        // Note: getBoundingRect will ensure the `path` being created.
        let boundingRect = target.getBoundingRect();
        let dist = match anchorPoint {
            Some(anchorPoint) => anchorPoint.distance(pt1),
            None => {
                let (dist, nearest) = target
                    .withPresentPath(|path| nearestPointOnPath(pt1, path))
                    .unwrap_or_else(|| nearestPointOnRect(pt1, &boundingRect));
                if dist < f64::INFINITY {
                    pt2 = Point::fromArray(nearest);
                }
                dist
            }
        };

        // TODO pt2 is in the path
        if dist < minDist {
            minDist = dist;
            // Transform back to global space.
            pt2 = transform(pt2, &targetTransform);

            points = [pt2.toArray(), transform(pt1, &targetTransform).toArray(), pt0.toArray()];
        }
    }

    limitTurnAngle(&mut points, labelLineModel.get("minTurnAngle").to_number());

    setLabelLinePoints(&labelLine, points.to_vec());
}

/// `labelLine.setShape({points})`
pub fn setLabelLinePoints(labelLine: &El, points: Vec<VectorArray>) {
    let points = points.into_iter().map(|[x, y]| Value::from(vec![Value::Num(x), Value::Num(y)]));
    labelLine.setShape(&obj! { points: points.collect::<Vec<_>>() });
}

/// A point on the line through pt1 and pt2, but not beyond them. None if there is no such line.
fn limitBetween(point: Point, pt1: Point, pt2: Point) -> Option<Point> {
    let t = if pt2.x != pt1.x {
        (point.x - pt1.x) / (pt2.x - pt1.x)
    } else {
        (point.y - pt1.y) / (pt2.y - pt1.y)
    };
    if t.is_nan() {
        None
    } else if t < 0.0 {
        Some(pt1)
    } else if t > 1.0 {
        Some(pt2)
    } else {
        Some(point)
    }
}

/// Reduce the line segment attached to the label to limit the turn angle between two segments.
/// @param minTurnAngle Radian of minimum turn angle. 0 - 180
pub fn limitTurnAngle(linePoints: &mut [VectorArray; 3], mut minTurnAngle: f64) {
    if !(minTurnAngle <= 180.0 && minTurnAngle > 0.0) {
        return;
    }
    minTurnAngle = minTurnAngle / 180.0 * PI;
    // The line points can be
    //      /pt1----pt2 (label)
    //     /
    // pt0/
    let [pt0, pt1, pt2] = linePoints.map(Point::fromArray);

    let mut dir = pt0.sub(pt1);
    let mut dir2 = pt2.sub(pt1);

    let len1 = dir.len();
    let len2 = dir2.len();
    if len1 < 1e-3 || len2 < 1e-3 {
        return;
    }

    dir = dir.scale(1.0 / len1);
    dir2 = dir2.scale(1.0 / len2);

    let angleCos = dir.dot(dir2);
    let minTurnAngleCos = minTurnAngle.cos();
    // Smaller than minTurnAngle
    if minTurnAngleCos < angleCos {
        // Calculate project point of pt0 on pt1-pt2
        let (d, projected) = projectPointToLine(pt1.toArray(), pt2.toArray(), pt0.toArray(), false);
        // Calculate new projected length with limited minTurnAngle and get the new connect point
        let tmpProjPoint = Point::fromArray(projected).scaleAndAdd(dir2, d / (PI - minTurnAngle).tan());
        // Limit the new calculated connect point between pt1 and pt2.
        if let Some(connect) = limitBetween(tmpProjPoint, pt1, pt2) {
            linePoints[1] = connect.toArray();
        }
    }
}

/// Limit the angle of line and the surface
/// @param maxSurfaceAngle Radian of minimum turn angle. 0 - 180. 0 is same direction to normal. 180 is opposite
pub fn limitSurfaceAngle(linePoints: &mut [VectorArray; 3], surfaceNormal: Point, mut maxSurfaceAngle: f64) {
    if !(maxSurfaceAngle <= 180.0 && maxSurfaceAngle > 0.0) {
        return;
    }
    maxSurfaceAngle = maxSurfaceAngle / 180.0 * PI;

    let [pt0, pt1, pt2] = linePoints.map(Point::fromArray);

    let mut dir = pt1.sub(pt0);
    let mut dir2 = pt2.sub(pt1);

    let len1 = dir.len();
    let len2 = dir2.len();

    if len1 < 1e-3 || len2 < 1e-3 {
        return;
    }

    dir = dir.scale(1.0 / len1);
    dir2 = dir2.scale(1.0 / len2);

    let angleCos = dir.dot(surfaceNormal);
    let maxSurfaceAngleCos = maxSurfaceAngle.cos();

    if angleCos < maxSurfaceAngleCos {
        // Calculate project point of pt0 on pt1-pt2
        let (d, projected) = projectPointToLine(pt1.toArray(), pt2.toArray(), pt0.toArray(), false);

        const HALF_PI: f64 = PI / 2.0;
        let angle2 = dir2.dot(surfaceNormal).acos();
        let newAngle = HALF_PI + angle2 - maxSurfaceAngle;
        let connect = if newAngle >= HALF_PI {
            // parallel
            Some(pt2)
        } else {
            // Calculate new projected length with limited minTurnAngle and get the new connect point
            let tmpProjPoint = Point::fromArray(projected).scaleAndAdd(dir2, d / (PI / 2.0 - newAngle).tan());
            // Limit the new calculated connect point between pt1 and pt2.
            limitBetween(tmpProjPoint, pt1, pt2)
        };

        if let Some(connect) = connect {
            linePoints[1] = connect.toArray();
        }
    }
}

fn setLabelLineState(labelLine: &El, ignore: bool, stateName: &str, stateModel: &Model) {
    // Set smooth
    let smooth = stateModel.get("smooth");
    let smooth = if smooth.as_bool() == Some(true) { 0.3 } else { mathMax(smooth.to_number(), 0.0) };
    let smooth = if smooth.is_nan() { 0.0 } else { smooth };

    let styleObj = stateModel.getModel("lineStyle").getLineStyle(&[]);

    if stateName == "normal" {
        // Make sure display.
        labelLine.ignore.set(ignore);
        // always set the `smooth` property
        labelLine.setShapeValue("smooth", smooth);
        labelLine.useStyle(styleObj);
    } else {
        labelLine.ensureState(stateName, |stateObj| {
            stateObj.set("ignore", ignore);
            if !stateObj.at("shape").is_object() {
                stateObj.set("shape", Object::new());
            }
            if let Some(shape) = stateObj.get_mut("shape").and_then(Value::object_mut) {
                shape.set("smooth", smooth);
            }
            stateObj.set("style", styleObj);
        });
    }
}

zrender::shape! {
    /// upstream: a `Polyline` with the `buildPath` of this module
    LabelLineShape, "polyline" {
        points: Option<Points> = None,
        percent: f64 = 1.0,
        smooth: f64 = 0.0,
        smoothConstraint: Option<Points> = None,
    }
    {
        fn strokedByDefault(&self) -> bool {
            true
        }

        fn buildPath(&self, path: &mut PathProxy, _: &BuildOptions) {
            if let Some(points) = &self.points {
                buildLabelLinePath(path, points, self.smooth);
            }
        }
    }
}

/// upstream: `new Polyline()`, for an element that `setLabelLineStyle` gets later
pub fn newLabelLine() -> El {
    Path::new(LabelLineShape::default())
}

fn buildLabelLinePath(path: &mut PathProxy, points: &[VectorArray], smooth: f64) {
    let Some(first) = points.first() else { return };
    path.moveTo(first[0], first[1]);
    if smooth > 0.0 && points.len() >= 3 {
        let len1 = vector::distance(points[0], points[1]);
        let len2 = vector::distance(points[1], points[2]);
        if len1 == 0.0 || len1.is_nan() || len2 == 0.0 || len2.is_nan() {
            path.lineTo(points[1][0], points[1][1]);
            path.lineTo(points[2][0], points[2][1]);
            return;
        }

        let moveLen = mathMin(len1, len2) * smooth;

        let midPoint0 = vector::lerp(points[1], points[0], moveLen / len1);
        let midPoint2 = vector::lerp(points[1], points[2], moveLen / len2);

        let midPoint1 = vector::lerp(midPoint0, midPoint2, 0.5);
        path.bezierCurveTo(midPoint0[0], midPoint0[1], midPoint0[0], midPoint0[1], midPoint1[0], midPoint1[1]);
        path.bezierCurveTo(midPoint2[0], midPoint2[1], midPoint2[0], midPoint2[1], points[2][0], points[2][1]);
    } else {
        for point in &points[1..] {
            path.lineTo(point[0], point[1]);
        }
    }
}

/// Create a label line if necessary and set it's style.
pub fn setLabelLineStyle(targetEl: &El, statesModels: &LabelStatesModels, defaultStyle: &Object) {
    let mut labelLine = targetEl.getTextGuideLine();
    let Some(label) = targetEl.getTextContent() else {
        // Not show label line if there is no label.
        if labelLine.is_some() {
            targetEl.removeTextGuideLine();
        }
        return;
    };

    let normalModel = &statesModels.normal;
    let showNormal = normalModel.get("show");
    let labelIgnoreNormal = label.ignore.get();

    for stateName in DISPLAY_STATES {
        let isNormal = stateName == "normal";
        let Some(stateModel) = statesModels.get(stateName) else { continue };
        let stateShow = stateModel.get("show");
        let ignoreOfState = label.states.borrow().at(stateName).get("ignore").clone();
        let isLabelIgnored = if isNormal { labelIgnoreNormal } else { ignoreOfState.or(labelIgnoreNormal).truthy() };
        // Not show when label is not shown in this state.
        // Use normal state by default if not set.
        if isLabelIgnored || !stateShow.or(showNormal.clone()).truthy() {
            if let Some(labelLine) = &labelLine {
                setLabelLineState(labelLine, true, stateName, stateModel);
            }
            continue;
        }
        // Create labelLine if not exists
        let labelLine = labelLine.get_or_insert_with(|| {
            let labelLine = newLabelLine();
            targetEl.setTextGuideLine(&labelLine);
            // Reset state of normal because it's new created.
            // NOTE: NORMAL should always been the first!
            if !isNormal && (labelIgnoreNormal || !showNormal.truthy()) {
                setLabelLineState(&labelLine, true, "normal", &statesModels.normal);
            }

            // Use same state proxy.
            let stateProxy = targetEl.stateProxy.borrow().clone();
            if stateProxy.is_some() {
                *labelLine.stateProxy.borrow_mut() = stateProxy;
            }
            labelLine
        });

        setLabelLineState(labelLine, false, stateName, stateModel);
    }

    if let Some(labelLine) = labelLine {
        let mut style = labelLine.style().clone();
        // (upstream: `defaults(labelLine.style, defaultStyle)`, where the prototype of the style already has an opacity and a
        // line width, so that the default of the caller is only used for what is null there.)
        for (key, value) in defaultStyle.iter() {
            if labelLine.valueOfStyle(&style, key).is_nullish() {
                style.set(key.clone(), value.clone());
            }
        }
        // Not fill.
        style.set("fill", Value::Null);
        labelLine.setStyle(&style);

        let showAbove = normalModel.get("showAbove").truthy();

        let mut labelLineConfig = targetEl.textGuideLineConfig.borrow_mut();
        labelLineConfig.get_or_insert_default().set("showAbove", showAbove);
    }
}

pub fn getLabelLineStatesModels(itemModel: &Model, labelLineName: Option<&str>) -> LabelStatesModels {
    getLabelStatesModels(itemModel, labelLineName.unwrap_or("labelLine"))
}
