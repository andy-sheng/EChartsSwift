// Ported from zrender/src/core/Point.ts — keep in sync with upstream

use super::matrix::MatrixArray;
use super::vector::VectorArray;

/// upstream has methods that change a point and static functions that write into `out`. Here a point is a value, and
/// the ones that make a new point out of others return it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    /// Set x and y
    pub fn set(&mut self, x: f64, y: f64) {
        self.x = x;
        self.y = y;
    }

    /// Add another point
    pub fn add(self, other: Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y)
    }

    pub fn scale(self, scalar: f64) -> Point {
        Point::new(self.x * scalar, self.y * scalar)
    }

    pub fn scaleAndAdd(self, other: Point, scalar: f64) -> Point {
        Point::new(self.x + other.x * scalar, self.y + other.y * scalar)
    }

    /// Sub another point
    pub fn sub(self, other: Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y)
    }

    /// Dot product with other point
    pub fn dot(self, other: Point) -> f64 {
        self.x * other.x + self.y * other.y
    }

    /// Get length of point
    pub fn len(self) -> f64 {
        self.lenSquare().sqrt()
    }

    /// Get squared length
    pub fn lenSquare(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    /// Normalize
    pub fn normalize(self) -> Point {
        let len = self.len();
        Point::new(self.x / len, self.y / len)
    }

    /// Distance to another point
    pub fn distance(self, other: Point) -> f64 {
        self.distanceSquare(other).sqrt()
    }

    /// Square distance to another point
    pub fn distanceSquare(self, other: Point) -> f64 {
        self.sub(other).lenSquare()
    }

    /// Negate
    pub fn negate(self) -> Point {
        Point::new(-self.x, -self.y)
    }

    /// Apply a transform matrix array.
    pub fn transform(self, m: &MatrixArray) -> Point {
        Point::new(m[0] * self.x + m[2] * self.y + m[4], m[1] * self.x + m[3] * self.y + m[5])
    }

    pub fn toArray(self) -> VectorArray {
        [self.x, self.y]
    }

    pub fn fromArray(input: VectorArray) -> Point {
        Point::new(input[0], input[1])
    }

    pub fn lerp(p0: Point, p1: Point, t: f64) -> Point {
        let onet = 1.0 - t;
        Point::new(onet * p0.x + t * p1.x, onet * p0.y + t * p1.y)
    }
}
