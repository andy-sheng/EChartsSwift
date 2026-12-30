// Ported from zrender/src/tool/dividePath.ts — keep in sync with upstream

use super::convertPath::pathToPolygons;
use super::path::clonePath;
use crate::core::bbox::fromPoints;
use crate::core::jsMath::{max as mathMax, sort};
use crate::core::vector::VectorArray;
use crate::core::Point;
use crate::graphic::shape::{CircleShape, PolygonShape, RectShape, SectorShape, Shape};
use crate::graphic::Path;
use crate::El;
use std::f64::consts::PI;
use std::rc::Rc;

// Default shape dividers
// TODO divide polygon by grids.

/// Calculating a grid to divide the shape.
fn getDividingGrids(dimSize: [f64; 2], rowDim: usize, count: f64) -> Vec<f64> {
    let rowSize = dimSize[rowDim];
    let columnSize = dimSize[1 - rowDim];

    let ratio = (rowSize / columnSize).abs();
    let mut rowCount = (ratio * count).sqrt().ceil();
    let mut columnCount = (count / rowCount).floor();
    if columnCount == 0.0 {
        columnCount = 1.0;
        rowCount = count;
    }

    // No rows if the size is not a number
    let mut grids = vec![columnCount; rowCount as usize];
    let currentCount = rowCount * columnCount;
    // Distribute the remaind grid evenly on each row.
    let remained = count - currentCount;
    if remained > 0.0 {
        // const stride = Math.max(Math.floor(rowCount / remained), 1);
        for i in 0..remained as usize {
            grids[i % rowCount as usize] += 1.0;
        }
    }
    grids
}

// TODO cornerRadius
fn divideSector(sectorShape: &SectorShape, count: usize) -> Vec<SectorShape> {
    let SectorShape { r0, r, startAngle, endAngle, .. } = *sectorShape;
    let angle = (endAngle - startAngle).abs();
    let arcLen = angle * r;
    let deltaR = r - r0;

    let isAngleRow = arcLen > deltaR.abs();
    let grids = getDividingGrids([arcLen, deltaR], if isAngleRow { 0 } else { 1 }, count as f64);

    let rowSize = if isAngleRow { angle } else { deltaR } / grids.len() as f64;

    let mut outShapes = Vec::new();
    for (row, columns) in grids.iter().enumerate() {
        let row = row as f64;
        let columnSize = if isAngleRow { deltaR } else { angle } / columns;
        for column in 0..*columns as usize {
            let column = column as f64;
            let mut newShape = SectorShape::default();

            if isAngleRow {
                newShape.startAngle = startAngle + rowSize * row;
                newShape.endAngle = startAngle + rowSize * (row + 1.0);
                newShape.r0 = r0 + columnSize * column;
                newShape.r = r0 + columnSize * (column + 1.0);
            } else {
                newShape.startAngle = startAngle + columnSize * column;
                newShape.endAngle = startAngle + columnSize * (column + 1.0);
                newShape.r0 = r0 + rowSize * row;
                newShape.r = r0 + rowSize * (row + 1.0);
            }

            newShape.clockwise = sectorShape.clockwise;
            newShape.cx = sectorShape.cx;
            newShape.cy = sectorShape.cy;

            outShapes.push(newShape);
        }
    }
    outShapes
}

fn divideRect(rectShape: &RectShape, count: usize) -> Vec<RectShape> {
    let width = rectShape.width;
    let height = rectShape.height;

    let isHorizontalRow = width > height;
    let grids = getDividingGrids([width, height], if isHorizontalRow { 0 } else { 1 }, count as f64);
    let [rowTotal, columnTotal] = if isHorizontalRow { [width, height] } else { [height, width] };
    let rowSize = rowTotal / grids.len() as f64;

    let mut outShapes = Vec::new();
    for (row, columns) in grids.iter().enumerate() {
        let columnSize = columnTotal / columns;
        for column in 0..*columns as usize {
            let [rowPosition, columnPosition] = [row as f64 * rowSize, column as f64 * columnSize];
            let mut newShape = if isHorizontalRow {
                RectShape { x: rowPosition, y: columnPosition, width: rowSize, height: columnSize, ..Default::default() }
            } else {
                RectShape { x: columnPosition, y: rowPosition, width: columnSize, height: rowSize, ..Default::default() }
            };

            newShape.x += rectShape.x;
            newShape.y += rectShape.y;

            outShapes.push(newShape);
        }
    }
    outShapes
}

fn crossProduct2d(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    x1 * y2 - x2 * y1
}

fn lineLineIntersect(
    a1x: f64, a1y: f64, a2x: f64, a2y: f64, // p1
    b1x: f64, b1y: f64, b2x: f64, b2y: f64, // p2
) -> Option<Point> {
    let mx = a2x - a1x;
    let my = a2y - a1y;
    let nx = b2x - b1x;
    let ny = b2y - b1y;

    let nmCrossProduct = crossProduct2d(nx, ny, mx, my);
    if nmCrossProduct.abs() < 1e-6 {
        return None;
    }

    let b1a1x = a1x - b1x;
    let b1a1y = a1y - b1y;

    let p = crossProduct2d(b1a1x, b1a1y, nx, ny) / nmCrossProduct;
    if p < 0.0 || p > 1.0 {
        return None;
    }
    // p2 is an infinite line
    Some(Point::new(p * mx + a1x, p * my + a1y))
}

fn projPtOnLine(pt: Point, lineA: Point, lineB: Point) -> f64 {
    let dir = lineB.sub(lineA).normalize();
    let dir2 = pt.sub(lineA);
    dir2.dot(dir)
}

fn addToPoly(poly: &mut Vec<VectorArray>, pt: VectorArray) {
    if poly.last() == Some(&pt) {
        return;
    }
    poly.push(pt);
}

/// The points of a polygon, which the halves share if a polygon cannot be divided
type Polygon = Rc<Vec<VectorArray>>;

fn splitPolygonByLine(points: &Polygon, lineA: Point, lineB: Point) -> [Polygon; 2] {
    struct Intersection {
        projPt: f64,
        pt: Point,
        idx: usize,
    }
    let len = points.len();
    let mut intersections: Vec<Intersection> = Vec::new();
    for i in 0..len {
        let p0 = points[i];
        let p1 = points[(i + 1) % len];
        let intersectionPt =
            lineLineIntersect(p0[0], p0[1], p1[0], p1[1], lineA.x, lineA.y, lineB.x, lineB.y);
        if let Some(pt) = intersectionPt {
            intersections.push(Intersection { projPt: projPtOnLine(pt, lineA, lineB), pt, idx: i });
        }
    }

    // TODO No intersection?
    if intersections.len() < 2 {
        // Do clone
        return [points.clone(), points.clone()];
    }

    // Find two farthest points.
    sort(&mut intersections, |a, b| a.projPt - b.projPt);
    let mut splitPt0 = &intersections[0];
    let mut splitPt1 = &intersections[intersections.len() - 1];
    if splitPt1.idx < splitPt0.idx {
        std::mem::swap(&mut splitPt0, &mut splitPt1);
    }

    let splitPt0Arr = splitPt0.pt.toArray();
    let splitPt1Arr = splitPt1.pt.toArray();

    let mut newPolyA = vec![splitPt0Arr];
    let mut newPolyB = vec![splitPt1Arr];

    for i in splitPt0.idx + 1..=splitPt1.idx {
        addToPoly(&mut newPolyA, points[i]);
    }
    addToPoly(&mut newPolyA, splitPt1Arr);
    // Close the path
    addToPoly(&mut newPolyA, splitPt0Arr);

    for i in splitPt1.idx + 1..=splitPt0.idx + len {
        addToPoly(&mut newPolyB, points[i % len]);
    }
    addToPoly(&mut newPolyB, splitPt0Arr);
    // Close the path
    addToPoly(&mut newPolyB, splitPt1Arr);

    [Rc::new(newPolyA), Rc::new(newPolyB)]
}

fn binaryDividePolygon(points: &Polygon) -> [Polygon; 2] {
    let (min, max) = fromPoints(points).unwrap_or_default();

    let width = max[0] - min[0];
    let height = max[1] - min[1];
    let [x, y] = min;

    let (pt0, pt1) = if width > height {
        (Point::new(x + width / 2.0, y), Point::new(x + width / 2.0, y + height))
    } else {
        (Point::new(x, y + height / 2.0), Point::new(x + width, y + height / 2.0))
    };
    splitPolygonByLine(points, pt0, pt1)
}

/// `count` is at least 1.
///
/// upstream has the divider as a parameter. There is only one.
fn binaryDivideRecursive(shape: &Polygon, count: usize, out: &mut Vec<Polygon>) {
    if count <= 1 {
        out.push(shape.clone());
    } else {
        let mid = count / 2;
        let [sub0, sub1] = binaryDividePolygon(shape);
        binaryDivideRecursive(&sub0, mid, out);
        binaryDivideRecursive(&sub1, count - mid, out);
    }
}

pub fn clone(path: &El, count: usize) -> Vec<El> {
    (0..count).map(|_| clonePath(path, false)).collect()
}

fn copyPathProps(source: &El, target: &El) {
    target.setStyle(&source.style());
    target.z.set(source.z.get());
    target.z2.set(source.z2.get());
    target.zlevel.set(source.zlevel.get());
}

fn polygonConvert(points: &[f64]) -> Polygon {
    Rc::new(points.chunks_exact(2).map(|point| [point[0], point[1]]).collect())
}

/// The divided shape of a polygon or of any other path
fn dividePolygons(path: &El, count: usize) -> Vec<Polygon> {
    let mut outShapes = Vec::new();
    let scale = path.getComputedTransform().map_or(1.0, |m| {
        mathMax(m[0] * m[0] + m[1] * m[1], m[2] * m[2] + m[3] * m[3]).sqrt()
    });
    let polygons: Vec<Polygon> =
        pathToPolygons(&path.getUpdatedPathProxy(), scale).iter().map(|poly| polygonConvert(poly)).collect();
    let polygonCount = polygons.len();
    if polygonCount == 0 {
        // (upstream throws if `count` is not 1.)
        binaryDivideRecursive(&Rc::default(), count, &mut outShapes);
    } else if polygonCount == count {
        // In case we only split batched paths to non-batched paths. No need to split.
        outShapes = polygons;
    } else {
        // Most complex case. Assign multiple subpath to each polygon based on it's area.
        let mut totalArea = 0.0;
        let mut items: Vec<(Polygon, f64)> = Vec::with_capacity(polygonCount);
        for poly in polygons {
            let (min, max) = fromPoints(&poly).unwrap_or_default();
            // TODO: polygon area?
            let area = (max[1] - min[1]) * (max[0] - min[0]);
            totalArea += area;
            items.push((poly, area));
        }
        sort(&mut items, |a, b| b.1 - a.1);

        let mut left = count;
        for (i, (poly, area)) in items.iter().enumerate() {
            if left == 0 {
                break;
            }

            let selfCount = if i == polygonCount - 1 {
                left // Use the last piece directly
            } else {
                // (Without any area, upstream divides until the stack is full.)
                ((area / totalArea * count as f64).ceil() as usize).max(1)
            };

            binaryDivideRecursive(poly, selfCount, &mut outShapes);
            left = left.saturating_sub(selfCount);
        }
    }
    outShapes
}

/// The shape of a path that is a `T` in upstream, too. There, the clone of a rect is only a `path`.
fn shapeOf<T: Shape + Clone>(path: &El) -> Option<T> {
    path.shape::<T>().filter(|shape| *path.type_ == *shape.type_name()).map(|shape| shape.clone())
}

pub fn split(path: &El, count: usize) -> Vec<El> {
    // TODO Use clone when shape size is small
    let out: Vec<El> = if let Some(rect) = shapeOf::<RectShape>(path) {
        divideRect(&rect, count).into_iter().map(Path::new).collect()
    } else if let Some(sector) = shapeOf::<SectorShape>(path) {
        divideSector(&sector, count).into_iter().map(Path::new).collect()
    } else if let Some(CircleShape { cx, cy, r }) = shapeOf(path) {
        let sector = SectorShape {
            r0: 0.0, r, startAngle: 0.0, endAngle: PI * 2.0, cx, cy,
            // (upstream gives none, which counts as false.)
            clockwise: false,
            ..Default::default()
        };
        divideSector(&sector, count).into_iter().map(Path::new).collect()
    } else {
        let polygon = |points| Path::new(PolygonShape { points: Some(points), ..Default::default() });
        dividePolygons(path, count).into_iter().map(polygon).collect()
    };

    for subPath in &out {
        copyPathProps(path, subPath);
    }

    out
}
