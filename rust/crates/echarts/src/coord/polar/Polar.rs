// Ported from echarts/src/coord/polar/Polar.ts and RadiusAxis.ts — keep in sync with upstream

use std::cell::Cell;
use std::f64::consts::PI;
use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};

use super::polarCreator::updatePolarScale;
use super::COORD_SYS_TYPE_POLAR;
use crate::coord::{downcast, Axis, CoordinateSystem, CoordinateSystemClipArea, CoordinateSystemMaster};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::model::ParsedModelFinder;

pub const POLAR_DIMENSIONS: [&str; 2] = ["radius", "angle"];

pub struct Polar {
    pub name: Str,

    /// x of polar center
    pub cx: Cell<f64>,

    /// y of polar center
    pub cy: Cell<f64>,

    _radiusAxis: Rc<Axis>,

    _angleAxis: Rc<Axis>,

    model: Weak<ComponentModel>,
}

/// The coordinate system of a polar component or of one of its axes
///
/// upstream: `polarModel.coordinateSystem` and `axis.polar`
pub fn polarOf(model: &ComponentModel) -> Option<Rc<Polar>> {
    downcast(model.getCoordSysModel().map_or_else(|| model.coordinateSystem(), |polarModel| polarModel.coordinateSystem())?)
}

impl Polar {
    pub fn new(name: Str, radiusAxis: Rc<Axis>, angleAxis: Rc<Axis>, model: &Rc<ComponentModel>) -> Polar {
        Polar {
            name,
            cx: Cell::new(0.0),
            cy: Cell::new(0.0),
            _radiusAxis: radiusAxis,
            _angleAxis: angleAxis,
            model: Rc::downgrade(model),
        }
    }

    /// If contain data
    pub fn containData(&self, data: &[Value]) -> bool {
        let at = |index: usize| data.get(index).unwrap_or(jsvalue::undefined());
        self._radiusAxis.containData(at(0)) && self._angleAxis.containData(at(1))
    }

    pub fn getAngleAxis(&self) -> &Rc<Axis> {
        &self._angleAxis
    }

    pub fn getRadiusAxis(&self) -> &Rc<Axis> {
        &self._radiusAxis
    }

    /// Convert a (x, y) point to (radius, angle) coord
    pub fn pointToCoord(&self, point: [f64; 2]) -> [f64; 2] {
        let mut dx = point[0] - self.cx.get();
        let mut dy = point[1] - self.cy.get();
        let angleAxis = self.getAngleAxis();
        let extent = angleAxis.getExtent();
        let mut minAngle = mathMin(extent[0], extent[1]);
        let mut maxAngle = mathMax(extent[0], extent[1]);
        // Fix fixed extent in polarCreator
        // FIXME
        if angleAxis.inverse.get() {
            minAngle = maxAngle - 360.0;
        } else {
            maxAngle = minAngle + 360.0;
        }

        let radius = (dx * dx + dy * dy).sqrt();
        dx /= radius;
        dy /= radius;

        let mut radian = (-dy).atan2(dx) / PI * 180.0;

        // move to angleExtent
        let dir = if radian < minAngle { 1.0 } else { -1.0 };
        // (An infinite or a very large `startAngle`, with which upstream never ends)
        if minAngle.is_nan() || minAngle.abs() > 1e6 {
            radian = f64::NAN;
        }
        while radian < minAngle || radian > maxAngle {
            radian += dir * 360.0;
        }

        [radius, radian]
    }

    /// Convert a (radius, angle) coord to (x, y) point
    pub fn coordToPoint(&self, coord: [f64; 2]) -> [f64; 2] {
        let radius = coord[0];
        let radian = coord[1] / 180.0 * PI;
        // Inverse the y
        [radian.cos() * radius + self.cx.get(), -radian.sin() * radius + self.cy.get()]
    }

    /// Get ring area of cartesian.
    /// Area will have a contain function to determine if a point is in the coordinate system.
    ///
    /// upstream: `getArea`
    pub fn getPolarArea(&self) -> PolarArea {
        let angleAxis = self.getAngleAxis();
        let radiusAxis = self.getRadiusAxis();

        let mut radiusExtent = radiusAxis.getExtent();
        if radiusExtent[0] > radiusExtent[1] {
            radiusExtent.reverse();
        }
        let angleExtent = angleAxis.getExtent();

        const RADIAN: f64 = PI / 180.0;
        PolarArea {
            cx: self.cx.get(),
            cy: self.cy.get(),
            r0: radiusExtent[0],
            r: radiusExtent[1],
            startAngle: -angleExtent[0] * RADIAN,
            endAngle: -angleExtent[1] * RADIAN,
            clockwise: angleAxis.inverse.get(),
        }
    }

    /// Whether this is the coordinate system of `convertToPixel`
    fn isCoordSysOf(&self, finder: &ParsedModelFinder) -> bool {
        let coordSysOf = |mainType: &str| finder.model(mainType).and_then(|model| model.coordinateSystem());
        let coordSys = coordSysOf("polar").or_else(|| coordSysOf("series"));
        coordSys.and_then(downcast::<Polar>).is_some_and(|coordSys| std::ptr::eq(&*coordSys, self))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PolarArea {
    pub cx: f64,
    pub cy: f64,
    pub r0: f64,
    pub r: f64,
    pub startAngle: f64,
    pub endAngle: f64,
    pub clockwise: bool,
}

impl PolarArea {
    pub fn contain(&self, x: f64, y: f64) -> bool {
        const EPSILON: f64 = 1e-4;
        // It's a ring shape.
        // Start angle and end angle don't matter
        let dx = x - self.cx;
        let dy = y - self.cy;
        let d2 = dx * dx + dy * dy;
        let r = self.r;
        let r0 = self.r0;

        // minus a tiny value 1e-4 in double side to avoid being clipped unexpectedly
        // r == r0 contain nothing
        r != r0 && (d2 - EPSILON) <= r * r && (d2 + EPSILON) >= r0 * r0
    }
}

impl CoordinateSystemMaster for Polar {
    fn dimensions(&self) -> Vec<Str> {
        POLAR_DIMENSIONS.map(Str::from).to_vec()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self.model.upgrade()
    }

    fn update(&self, _: &Rc<GlobalModel>, _: &Api) {
        updatePolarScale(self);
    }

    fn convertToPixel(
        &self, _: &GlobalModel, finder: &ParsedModelFinder, value: &Value, _: &Value,
    ) -> Option<Value> {
        let toPoint = || self.dataToPoint(value.as_array().unwrap_or(&[]), false).to_vec().into();
        self.isCoordSysOf(finder).then(toPoint)
    }

    fn convertFromPixel(
        &self, _: &GlobalModel, finder: &ParsedModelFinder, pixel: &Value, _: &Value,
    ) -> Option<Value> {
        let toData = || self.pointToData([pixel.at(0).to_number(), pixel.at(1).to_number()], false).into();
        self.isCoordSysOf(finder).then(toData)
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        CoordinateSystem::containPoint(self, point)
    }

    fn getAxes(&self) -> Vec<Rc<Axis>> {
        CoordinateSystem::getAxes(self)
    }

    fn axisPointerEnabled(&self) -> bool {
        true
    }

    fn getTooltipAxes(&self, dim: &str) -> [Vec<Rc<Axis>>; 2] {
        let baseAxis = if !dim.is_empty() && dim != "auto" { self.getAxis(dim) } else { self.getBaseAxis() };
        let Some(baseAxis) = baseAxis else { return <_>::default() };
        let otherAxis = self.getOtherAxis(&baseAxis);
        [vec![baseAxis], otherAxis.into_iter().collect()]
    }
}

impl CoordinateSystem for Polar {
    fn type_(&self) -> &'static str {
        COORD_SYS_TYPE_POLAR
    }

    fn dimensions(&self) -> Vec<Str> {
        CoordinateSystemMaster::dimensions(self)
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self.model.upgrade()
    }

    /// If contain coord
    fn containPoint(&self, point: [f64; 2]) -> bool {
        let coord = self.pointToCoord(point);
        self._radiusAxis.contain(coord[0]) && self._angleAxis.contain(coord[1])
    }

    fn getAxis(&self, dim: &str) -> Option<Rc<Axis>> {
        match dim {
            "radius" => Some(self._radiusAxis.clone()),
            "angle" => Some(self._angleAxis.clone()),
            _ => None,
        }
    }

    fn getAxes(&self) -> Vec<Rc<Axis>> {
        vec![self._radiusAxis.clone(), self._angleAxis.clone()]
    }

    /// Get axes by type of scale
    fn getAxesByScale(&self, scaleType: &str) -> Vec<Rc<Axis>> {
        let axes = [&self._angleAxis, &self._radiusAxis];
        axes.into_iter().filter(|axis| axis.scale.typeName() == scaleType).cloned().collect()
    }

    fn getOtherAxis(&self, axis: &Axis) -> Option<Rc<Axis>> {
        let angleAxis = &self._angleAxis;
        Some(if std::ptr::eq(axis, &**angleAxis) { self._radiusAxis.clone() } else { angleAxis.clone() })
    }

    /// Base axis will be used on stacking.
    fn getBaseAxis(&self) -> Option<Rc<Axis>> {
        let ofScale = |scaleType: &str| self.getAxesByScale(scaleType).into_iter().next();
        ofScale("ordinal").or_else(|| ofScale("time")).or_else(|| Some(self._angleAxis.clone()))
    }

    /// Convert a single data item to (x, y) point.
    /// Parameter data is an array which the first element is radius and the second is angle
    fn dataToPoint(&self, data: &[Value], clamp: bool) -> [f64; 2] {
        let at = |index: usize| data.get(index).cloned().unwrap_or_default();
        self.coordToPoint([
            // Must be the same order as polarDimensions
            self._radiusAxis.dataToCoord(at(0), clamp),
            self._angleAxis.dataToCoord(at(1), clamp),
        ])
    }

    fn containData(&self, data: &[Value]) -> Option<bool> {
        Some(Polar::containData(self, data))
    }

    /// Convert a (x, y) point to data
    fn pointToData(&self, point: [f64; 2], clamp: bool) -> Vec<f64> {
        let coord = self.pointToCoord(point);
        // Must be the same order as polarDimensions
        vec![self._radiusAxis.coordToData(coord[0], clamp), self._angleAxis.coordToData(coord[1], clamp)]
    }

    fn getArea(&self, _: f64) -> Option<CoordinateSystemClipArea> {
        Some(CoordinateSystemClipArea::Polar(self.getPolarArea()))
    }
}
