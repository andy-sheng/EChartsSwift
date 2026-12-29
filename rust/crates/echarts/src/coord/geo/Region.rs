// Ported from echarts/src/coord/geo/Region.ts — keep in sync with upstream

use std::cell::Cell;
use std::rc::Rc;

use jsvalue::{Str, Value};
use zrender::contain::polygon as polygonContain;
use zrender::core::matrix::{self, MatrixArray};
use zrender::core::vector as vec2;
use zrender::core::BoundingRect;
use zrender::El;

use super::geoTypes::{GeoProjection, GeoResourceType, GeoSVGGraphicRoot};

pub type Points = Vec<[f64; 2]>;

fn transformPoints(points: &mut Points, transform: &MatrixArray) {
    for point in points {
        *point = vec2::applyTransform(*point, transform);
    }
}

fn updateBBoxFromPoints(
    points: &[[f64; 2]],
    min: &mut [f64; 2],
    max: &mut [f64; 2],
    projection: Option<&GeoProjection>,
) {
    for point in points {
        let p = match projection {
            // projection may return null point.
            Some(projection) => projection.project(*point),
            None => Some(*point),
        };
        if let Some(p) = p.filter(|p| p[0].is_finite() && p[1].is_finite()) {
            *min = vec2::min(*min, p);
            *max = vec2::max(*max, p);
        }
    }
}

/// (Upstream has the area as a third item, which nothing reads, but a projection gets it with the center of a region.)
fn centroid(points: &[[f64; 2]]) -> [f64; 2] {
    let mut signedArea = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    let [mut x0, mut y0] = points[points.len() - 1];
    // Polygon should been closed.
    for &[x1, y1] in points {
        let a = x0 * y1 - x1 * y0;
        signedArea += a;
        cx += (x0 + x1) * a;
        cy += (y0 + y1) * a;
        x0 = x1;
        y0 = y1;
    }

    if signedArea != 0.0 && !signedArea.is_nan() {
        [cx / signedArea / 3.0, cy / signedArea / 3.0]
    } else {
        points[0].map(|value| if value.is_nan() { 0.0 } else { value })
    }
}

#[derive(Debug, Clone)]
pub struct GeoJSONPolygonGeometry {
    pub exterior: Points,
    pub interiors: Vec<Points>,
}

#[derive(Debug, Clone)]
pub struct GeoJSONLineStringGeometry {
    pub points: Vec<Points>,
}

#[derive(Debug, Clone)]
pub enum GeoJSONGeometry {
    Polygon(GeoJSONPolygonGeometry),
    LineString(GeoJSONLineStringGeometry),
}

pub struct GeoJSONRegion {
    pub geometries: Rc<Vec<GeoJSONGeometry>>,

    // Injected outside.
    /// It can have an `echartsStyle`.
    pub properties: Value,
}

pub struct GeoSVGRegion {
    // Can only be used to calculate, but not be modified.
    // Because this el may not belong to this view,
    // but been displaying on some other view.
    _elOnlyForCalculate: El,
}

/// What upstream has in the subclasses of `Region`
pub enum RegionKind {
    GeoJSON(GeoJSONRegion),
    GeoSVG(GeoSVGRegion),
}

pub struct Region {
    /// (A name that is not a string in the GeoJSON is converted.)
    pub name: Str,
    pub kind: RegionKind,

    _center: Cell<Option<[f64; 2]>>,
    _rect: Cell<Option<BoundingRect>>,
}

impl Region {
    pub fn geoJSON(name: Str, geometries: Vec<GeoJSONGeometry>, cp: Option<[f64; 2]>, properties: Value) -> Region {
        Region {
            name,
            kind: RegionKind::GeoJSON(GeoJSONRegion { geometries: Rc::new(geometries), properties }),
            _center: Cell::new(cp),
            _rect: Cell::new(None),
        }
    }

    pub fn geoSVG(name: Str, elOnlyForCalculate: El) -> Region {
        Region {
            name,
            kind: RegionKind::GeoSVG(GeoSVGRegion { _elOnlyForCalculate: elOnlyForCalculate }),
            _center: Cell::new(None),
            _rect: Cell::new(None),
        }
    }

    pub fn type_(&self) -> GeoResourceType {
        match self.kind {
            RegionKind::GeoJSON(_) => GeoResourceType::GeoJSON,
            RegionKind::GeoSVG(_) => GeoResourceType::GeoSVG,
        }
    }

    /// `region.type === 'geoJSON' && region.geometries`
    pub fn geometries(&self) -> &[GeoJSONGeometry] {
        match &self.kind {
            RegionKind::GeoJSON(region) => &region.geometries,
            RegionKind::GeoSVG(_) => &[],
        }
    }

    /// Only while the map is parsed: the regions of a map share their geometries afterwards.
    pub(super) fn geometries_mut(&mut self) -> Option<&mut Vec<GeoJSONGeometry>> {
        match &mut self.kind {
            RegionKind::GeoJSON(region) => Some(Rc::make_mut(&mut region.geometries)),
            RegionKind::GeoSVG(_) => None,
        }
    }

    /// `region.properties && region.properties.echartsStyle`
    pub fn echartsStyle(&self) -> &Value {
        match &self.kind {
            RegionKind::GeoJSON(region) => region.properties.get("echartsStyle"),
            RegionKind::GeoSVG(_) => jsvalue::undefined(),
        }
    }

    pub fn setCenter(&self, center: [f64; 2]) {
        self._center.set(Some(center));
    }

    /// Get center point in data unit. That is,
    /// for GeoJSONRegion, the unit is lat/lng,
    /// for GeoSVGRegion, the unit is SVG local coord.
    pub fn getCenter(&self) -> [f64; 2] {
        // In most cases there are no need to calculate this center.
        // So calculate only when called.
        let center = self._center.get().unwrap_or_else(|| self.calcCenter());
        self._center.set(Some(center));
        center
    }

    fn calcCenter(&self) -> [f64; 2] {
        match &self.kind {
            RegionKind::GeoJSON(region) => self._calcCenterOfGeometries(region),
            RegionKind::GeoSVG(region) => region.calcCenter(),
        }
    }

    fn _calcCenterOfGeometries(&self, region: &GeoJSONRegion) -> [f64; 2] {
        let mut largestGeo: Option<&GeoJSONPolygonGeometry> = None;
        let mut largestGeoSize = 0;
        for geo in &*region.geometries {
            // Simple trick to use points count instead of polygon area as region size.
            // Ignore linestring
            let GeoJSONGeometry::Polygon(geo) = geo else { continue };
            let size = geo.exterior.len();
            if size > largestGeoSize {
                largestGeo = Some(geo);
                largestGeoSize = size;
            }
        }
        if let Some(largestGeo) = largestGeo {
            return centroid(&largestGeo.exterior);
        }

        // from bounding rect by default.
        let rect = self.getBoundingRect(None);
        [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0]
    }

    /// Only of a region of a GeoJSON
    pub fn getBoundingRect(&self, projection: Option<&GeoProjection>) -> BoundingRect {
        // Always recalculate if using projection.
        if let (Some(rect), None) = (self._rect.get(), projection) {
            return rect;
        }

        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];

        for geo in self.geometries() {
            match geo {
                // Doesn't consider hole
                GeoJSONGeometry::Polygon(geo) => updateBBoxFromPoints(&geo.exterior, &mut min, &mut max, projection),
                GeoJSONGeometry::LineString(geo) => {
                    geo.points.iter().for_each(|points| updateBBoxFromPoints(points, &mut min, &mut max, projection));
                }
            }
        }
        // Normalie invalid bounding.
        if ![min, max].iter().flatten().all(|value| value.is_finite()) {
            min = [0.0; 2];
            max = [0.0; 2];
        }
        let rect = BoundingRect::new(min[0], min[1], max[0] - min[0], max[1] - min[1]);
        if projection.is_none() {
            self._rect.set(Some(rect));
        }

        rect
    }

    /// Only of a region of a GeoJSON
    pub fn contain(&self, coord: [f64; 2]) -> bool {
        let rect = self.getBoundingRect(None);
        if !rect.contain(coord[0], coord[1]) {
            return false;
        }
        self.geometries().iter().any(|geo| {
            // Only support polygon.
            let GeoJSONGeometry::Polygon(geo) = geo else { return false };
            polygonContain::contain(&geo.exterior, coord[0], coord[1])
                // Not in the region if point is in the hole.
                && !geo.interiors.iter().any(|interior| polygonContain::contain(interior, coord[0], coord[1]))
        })
    }

    /// Transform the raw coords to target bounding.
    ///
    /// `width`, `height`: `None` keeps the aspect ratio
    pub(super) fn transformTo(&mut self, x: f64, y: f64, width: Option<f64>, height: Option<f64>) {
        let rect = self.getBoundingRect(None);
        let aspect = rect.width / rect.height;
        let given = |size: Option<f64>| size.filter(|size| *size != 0.0 && !size.is_nan());
        let (width, height) = match (given(width), given(height)) {
            (None, _) => (aspect * height.unwrap_or(f64::NAN), height.unwrap_or(f64::NAN)),
            (Some(width), None) => (width, width / aspect),
            (Some(width), Some(height)) => (width, height),
        };
        let target = BoundingRect::new(x, y, width, height);
        let transform = rect.calculateTransform(&target);
        for geo in self.geometries_mut().into_iter().flatten() {
            match geo {
                GeoJSONGeometry::Polygon(geo) => {
                    transformPoints(&mut geo.exterior, &transform);
                    geo.interiors.iter_mut().for_each(|interior| transformPoints(interior, &transform));
                }
                GeoJSONGeometry::LineString(geo) => {
                    geo.points.iter_mut().for_each(|points| transformPoints(points, &transform));
                }
            }
        }
        self._rect.set(Some(target));
        // Update center
        self._center.set(Some([target.x + target.width / 2.0, target.y + target.height / 2.0]));
    }

    /// Only of a region of a GeoJSON
    pub fn cloneShallow(&self, name: Str) -> Region {
        let kind = match &self.kind {
            // (Upstream does not copy the `properties`, so that the region has no `echartsStyle` any more.)
            RegionKind::GeoJSON(region) => {
                RegionKind::GeoJSON(GeoJSONRegion { geometries: region.geometries.clone(), properties: Value::Undefined })
            }
            RegionKind::GeoSVG(region) => {
                RegionKind::GeoSVG(GeoSVGRegion { _elOnlyForCalculate: region._elOnlyForCalculate.clone() })
            }
        };
        Region { name, kind, _center: self._center.clone(), _rect: self._rect.clone() }
    }
}

impl GeoSVGRegion {
    fn calcCenter(&self) -> [f64; 2] {
        let el = &self._elOnlyForCalculate;
        let rect = el.getBoundingRect();
        let center = [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0];

        let mut mat = matrix::create();

        let mut target = Some(el.clone());
        while let Some(el) = target.filter(|el| !GeoSVGGraphicRoot::is(el)) {
            mat = matrix::mul(&el.getLocalTransform(), &mat);
            target = el.parent();
        }

        // (Upstream inverts the matrix here, which makes a wrong center if there is a transform.)
        match matrix::invert(&mat) {
            Some(mat) => vec2::applyTransform(center, &mat),
            // `invert` leaves the matrix as it was.
            None => vec2::applyTransform(center, &mat),
        }
    }
}
