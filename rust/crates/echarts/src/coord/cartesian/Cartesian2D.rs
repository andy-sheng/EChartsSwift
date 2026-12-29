// Ported from echarts/src/coord/cartesian/Cartesian2D.ts and Cartesian.ts — keep in sync with upstream

use std::cell::Cell;
use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::matrix::{invert, MatrixArray};
use zrender::core::vector::applyTransform;
use zrender::core::{BoundingRect, BoundingRectIntersectOpt};

use super::{Grid, COORD_SYS_TYPE_CARTESIAN_2D};
use crate::coord::{Axis, CoordinateSystem, CoordinateSystemClipArea, CoordinateSystemMaster};
use crate::model::ComponentModel;
use crate::scale::break_::hasBreaks;
use crate::scale::helper::{isIntervalScale, isTimeScale};
use crate::scale::scaleMapper::{getScaleExtentForMappingUnsafe, ScaleMapperDepth};
use crate::scale::Scale;

pub const CARTESIAN_2D_DIMENSIONS: [&str; 2] = ["x", "y"];

fn canCalculateAffineTransform(scale: &Scale) -> bool {
    // Only supported on linear space.
    (isIntervalScale(scale) || isTimeScale(scale)) && !hasBreaks(scale)
}

pub struct Cartesian2D {
    pub name: Str,

    /// x, y
    _axes: [Rc<Axis>; 2],

    pub(super) model: Weak<ComponentModel>,

    pub(super) master: Weak<Grid>,

    _transform: Cell<Option<MatrixArray>>,
    _invTransform: Cell<Option<MatrixArray>>,
}

impl Cartesian2D {
    pub(super) fn new(name: Str, axes: [Rc<Axis>; 2], model: Weak<ComponentModel>, master: Weak<Grid>) -> Cartesian2D {
        Cartesian2D { name, _axes: axes, model, master, _transform: Cell::new(None), _invTransform: Cell::new(None) }
    }

    pub fn xAxis(&self) -> &Rc<Axis> {
        &self._axes[0]
    }

    pub fn yAxis(&self) -> &Rc<Axis> {
        &self._axes[1]
    }

    pub fn grid(&self) -> Option<Rc<Grid>> {
        self.master.upgrade()
    }

    /// Calculate an affine transform matrix if two axes are time or value.
    /// It's mainly for accelartion on the large time series data.
    pub fn calcAffineTransform(&self) {
        self._transform.set(None);
        self._invTransform.set(None);

        let [xAxisScale, yAxisScale] = [&self.xAxis().scale, &self.yAxis().scale];

        if !canCalculateAffineTransform(xAxisScale) || !canCalculateAffineTransform(yAxisScale) {
            return;
        }

        let xScaleExtent = getScaleExtentForMappingUnsafe(xAxisScale, ScaleMapperDepth::Outermost);
        let yScaleExtent = getScaleExtentForMappingUnsafe(yAxisScale, ScaleMapperDepth::Outermost);

        let start = self.pointOf(xScaleExtent[0], yScaleExtent[0], false);
        let end = self.pointOf(xScaleExtent[1], yScaleExtent[1], false);

        let xScaleSpan = xScaleExtent[1] - xScaleExtent[0];
        let yScaleSpan = yScaleExtent[1] - yScaleExtent[0];

        if xScaleSpan == 0.0 || xScaleSpan.is_nan() || yScaleSpan == 0.0 || yScaleSpan.is_nan() {
            return;
        }
        // Accelerate data to point calculation on the special large time series data.
        let scaleX = (end[0] - start[0]) / xScaleSpan;
        let scaleY = (end[1] - start[1]) / yScaleSpan;
        let translateX = start[0] - xScaleExtent[0] * scaleX;
        let translateY = start[1] - yScaleExtent[0] * scaleY;

        let m = [scaleX, 0.0, 0.0, scaleY, translateX, translateY];
        self._transform.set(Some(m));
        self._invTransform.set(invert(&m));
    }

    /// `dataToPoint` of numbers
    pub fn pointOf(&self, x: f64, y: f64, clamp: bool) -> [f64; 2] {
        // [CAVEAT]: Do not add time consuming operation within and before fast path.
        // Fast path.
        // It's supported that if data is like `[Inifity, 123]`, where only Y pixel calculated.
        if let Some(transform) = self._transform.get().filter(|_| x.is_finite() && y.is_finite()) {
            return applyTransform([x, y], &transform);
        }

        let [xAxis, yAxis] = &self._axes;
        [xAxis.toGlobalCoord(xAxis.dataToCoord(x, clamp)), yAxis.toGlobalCoord(yAxis.dataToCoord(y, clamp))]
    }

    /// Get rect area of cartesian.
    /// Area will have a contain function to determine if a point is in the coordinate system.
    pub fn getAreaRect(&self, tolerance: f64) -> BoundingRect {
        let xExtent = self.xAxis().getGlobalExtent(false);
        let yExtent = self.yAxis().getGlobalExtent(false);
        let x = mathMin(xExtent[0], xExtent[1]) - tolerance;
        let y = mathMin(yExtent[0], yExtent[1]) - tolerance;
        let width = mathMax(xExtent[0], xExtent[1]) - x + tolerance;
        let height = mathMax(yExtent[0], yExtent[1]) - y + tolerance;

        BoundingRect::new(x, y, width, height)
    }

    pub fn containData(&self, data: &[Value]) -> bool {
        let at = |index: usize| data.get(index).unwrap_or(jsvalue::undefined());
        self.xAxis().containData(at(0)) && self.yAxis().containData(at(1))
    }

    pub fn containZone(&self, data1: &[Value], data2: &[Value]) -> bool {
        let zoneDiag1 = self.dataToPoint(data1, false);
        let zoneDiag2 = self.dataToPoint(data2, false);
        let area = self.getAreaRect(0.0);
        let zone =
            BoundingRect::new(zoneDiag1[0], zoneDiag1[1], zoneDiag2[0] - zoneDiag1[0], zoneDiag2[1] - zoneDiag1[1]);
        BoundingRect::intersect(&area, &zone, None, &BoundingRectIntersectOpt::default(), None)
    }
}

impl CoordinateSystem for Cartesian2D {
    fn type_(&self) -> &'static str {
        COORD_SYS_TYPE_CARTESIAN_2D
    }

    fn master(&self) -> Option<Rc<dyn CoordinateSystemMaster>> {
        Some(self.master.upgrade()?)
    }

    fn dimensions(&self) -> Vec<Str> {
        CARTESIAN_2D_DIMENSIONS.map(Str::from).to_vec()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self.model.upgrade()
    }

    /// Base axis will be used on stacking and series such as 'bar', 'pictorialBar', etc.
    fn getBaseAxis(&self) -> Option<Rc<Axis>> {
        // FIXME:
        //  (1) We should allow series (e.g., bar) to specify a base axis when
        //      both axes are type "value", rather than force to xAxis or angleAxis.
        //      NOTE: At present BoxplotSeries has its own overide `getBaseAxis`.
        //      `CoordinateSystem['getBaseAxis']` probably should not exist, since it
        //      may introduce inconsistency with `Series['getBaseAxis']`.
        //  (2) "base axis" info is required in "createSeriesData" stage for "stack",
        //      (see `dataStackHelper.ts` for details). Currently it is hard coded there.
        let ofScale = |scaleType: &str| self.getAxesByScale(scaleType).into_iter().next();
        ofScale("ordinal").or_else(|| ofScale("time")).or_else(|| Some(self.xAxis().clone()))
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        self._axes.iter().zip(point).all(|(axis, coord)| axis.contain(axis.toLocalCoord(coord)))
    }

    fn dataToPoint(&self, data: &[Value], clamp: bool) -> [f64; 2] {
        let at = |index: usize| data.get(index).unwrap_or(jsvalue::undefined());
        if let (Some(x), Some(y)) = (at(0).as_f64(), at(1).as_f64()) {
            return self.pointOf(x, y, clamp);
        }
        let point = |axis: &Axis, value: &Value| axis.toGlobalCoord(axis.dataToCoord(value.clone(), clamp));
        [point(self.xAxis(), at(0)), point(self.yAxis(), at(1))]
    }

    fn clampData(&self, data: &[Value]) -> Vec<f64> {
        let clamp = |(axis, value): (&Rc<Axis>, &Value)| {
            let extent = axis.scale.getExtent();
            let value = axis.scale.parse(value);
            mathMin(mathMax(mathMin(extent[0], extent[1]), value), mathMax(extent[0], extent[1]))
        };
        self._axes.iter().zip(data).map(clamp).collect()
    }

    fn containData(&self, data: &[Value]) -> Option<bool> {
        Some(Cartesian2D::containData(self, data))
    }

    fn containZone(&self, data1: &[Value], data2: &[Value]) -> Option<bool> {
        Some(Cartesian2D::containZone(self, data1, data2))
    }

    fn pointToData(&self, point: [f64; 2], clamp: bool) -> Vec<f64> {
        if let Some(invTransform) = self._invTransform.get() {
            return applyTransform(point, &invTransform).to_vec();
        }
        self._axes.iter().zip(point).map(|(axis, coord)| axis.coordToData(axis.toLocalCoord(coord), clamp)).collect()
    }

    fn getAxes(&self) -> Vec<Rc<Axis>> {
        self._axes.to_vec()
    }

    fn getAxis(&self, dim: &str) -> Option<Rc<Axis>> {
        self._axes.iter().find(|axis| *axis.dim == *dim).cloned()
    }

    fn getOtherAxis(&self, axis: &Axis) -> Option<Rc<Axis>> {
        self.getAxis(if axis.dim == "x" { "y" } else { "x" })
    }

    fn getAxesByScale(&self, scaleType: &str) -> Vec<Rc<Axis>> {
        self._axes.iter().filter(|axis| axis.scale.typeName() == scaleType).cloned().collect()
    }

    fn getArea(&self, tolerance: f64) -> Option<CoordinateSystemClipArea> {
        Some(CoordinateSystemClipArea::Rect(self.getAreaRect(tolerance)))
    }
}
