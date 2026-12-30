// Ported from echarts/src/coord/single/Single.ts — keep in sync with upstream
//! Single coordinates system.

use std::cell::Cell;
use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};
use zrender::core::BoundingRect;

use super::COORD_SYS_TYPE_SINGLE;
use crate::coord::axisHelper::{createScaleByModel, determineAxisType, isAxisOnBand};
use crate::coord::axisNiceTicks::scaleCalcNice;
use crate::coord::scaleRawExtentInfo::{scaleRawExtentInfoCreate, AxisExtentInfoBuildFrom};
use crate::coord::{downcast, Axis, AxisPosition, CoordinateSystem, CoordinateSystemMaster};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::layout::{getLayoutRect, getRefContainer, LayoutOrient};
use crate::util::model::ParsedModelFinder;

pub const SINGLE_DIMENSIONS: [&str; 1] = ["single"];

/// Create a single coordinates system.
pub struct Single {
    pub name: Str,

    model: Weak<ComponentModel>,

    _axis: Rc<Axis>,

    _rect: Cell<BoundingRect>,
}

/// upstream: `singleAxisModel.coordinateSystem`
pub fn singleOf(axisModel: &ComponentModel) -> Option<Rc<Single>> {
    downcast(axisModel.coordinateSystem()?)
}

impl Single {
    pub fn new(name: Str, axisModel: &Rc<ComponentModel>) -> Single {
        Single {
            name,
            model: Rc::downgrade(axisModel),
            _axis: Single::_init(axisModel),
            _rect: Cell::new(BoundingRect::new(0.0, 0.0, 0.0, 0.0)),
        }
    }

    /// Initialize single coordinate system.
    fn _init(axisModel: &Rc<ComponentModel>) -> Rc<Axis> {
        let dim = SINGLE_DIMENSIONS[0];

        let axisType = determineAxisType(axisModel);
        let position = match axisModel.get("position").as_str() {
            Some("top") => AxisPosition::Top,
            Some("left") => AxisPosition::Left,
            Some("right") => AxisPosition::Right,
            _ => AxisPosition::Bottom,
        };
        let axis = Rc::new(Axis::new2D(dim, createScaleByModel(axisModel, axisType, true), [0.0, 0.0], axisType, position));

        axis.onBand.set(isAxisOnBand(&axis.scale, axisModel));
        axis.inverse.set(axisModel.get("inverse").truthy());
        axis.orient.set(LayoutOrient::parse(&axisModel.get("orient")));

        axisModel.setAxis(&axis);
        axis.setModel(axisModel);
        axis
    }

    /// Resize the single coordinate system.
    pub fn resize(&self, axisModel: &ComponentModel, api: &Api) {
        let refContainer = getRefContainer(axisModel, api);
        self._rect.set(getLayoutRect(&axisModel.getBoxLayoutParams(), &refContainer, &Value::Undefined).rect);

        self._adjustAxis();
    }

    pub fn getRect(&self) -> BoundingRect {
        self._rect.get()
    }

    fn _adjustAxis(&self) {
        let rect = self._rect.get();
        let axis = &self._axis;

        let isHorizontal = axis.isHorizontal();
        let extent = if isHorizontal { [0.0, rect.width] } else { [0.0, rect.height] };
        let idx = if axis.inverse.get() { 1 } else { 0 };

        axis.setExtent(extent[idx], extent[1 - idx]);

        // upstream: `_updateAxisTransform`
        axis.setTransform(if isHorizontal { rect.x } else { rect.y });
    }

    /// Get axis.
    pub fn getAxis(&self) -> &Rc<Axis> {
        &self._axis
    }

    /// Whether this is the coordinate system of `convertToPixel`
    fn isCoordSysOf(&self, finder: &ParsedModelFinder) -> bool {
        let coordSysOf = |mainType: &str| finder.model(mainType).and_then(|model| model.coordinateSystem());
        let coordSys = coordSysOf("singleAxis").or_else(|| coordSysOf("series"));
        coordSys.and_then(downcast::<Single>).is_some_and(|coordSys| std::ptr::eq(&*coordSys, self))
    }
}

impl CoordinateSystemMaster for Single {
    fn dimensions(&self) -> Vec<Str> {
        SINGLE_DIMENSIONS.map(Str::from).to_vec()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self.model.upgrade()
    }

    /// Update axis scale after data processed
    fn update(&self, _: &Rc<GlobalModel>, _: &Api) {
        let axis = &self._axis;
        scaleRawExtentInfoCreate(axis, AxisExtentInfoBuildFrom::CoordSysUpdate);
        scaleCalcNice(axis);
    }

    fn convertToPixel(
        &self, _: &GlobalModel, finder: &ParsedModelFinder, value: &Value, _: &Value,
    ) -> Option<Value> {
        // Can be [val] | val
        let toPoint = || {
            let value = value.as_array().unwrap_or(std::slice::from_ref(value));
            self.dataToPoint(value, false).to_vec().into()
        };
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

    fn getTooltipAxes(&self, _: &str) -> [Vec<Rc<Axis>>; 2] {
        [
            vec![self._axis.clone()],
            // Empty otherAxes
            Vec::new(),
        ]
    }

    fn getRect(&self) -> Option<BoundingRect> {
        Some(self._rect.get())
    }
}

impl CoordinateSystem for Single {
    fn type_(&self) -> &'static str {
        COORD_SYS_TYPE_SINGLE
    }

    /// Add it just for draw tooltip.
    fn dimensions(&self) -> Vec<Str> {
        CoordinateSystemMaster::dimensions(self)
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self.model.upgrade()
    }

    /// If contain point.
    fn containPoint(&self, point: [f64; 2]) -> bool {
        let rect = self.getRect();
        let axis = &self._axis;
        let orient = axis.orient.get();
        // (Upstream uses the y and the height of the rect for a vertical axis, too.)
        let across = point[1 - orient.index()];
        axis.contain(axis.toLocalCoord(point[orient.index()])) && across >= rect.y && across <= rect.y + rect.height
    }

    fn getAxis(&self, _: &str) -> Option<Rc<Axis>> {
        Some(self._axis.clone())
    }

    fn getAxes(&self) -> Vec<Rc<Axis>> {
        vec![self._axis.clone()]
    }

    /// Get axis, add it just for draw tooltip.
    fn getBaseAxis(&self) -> Option<Rc<Axis>> {
        Some(self._axis.clone())
    }

    fn pointToData(&self, point: [f64; 2], _: bool) -> Vec<f64> {
        let axis = &self._axis;
        vec![axis.coordToData(axis.toLocalCoord(point[axis.orient.get().index()]), false)]
    }

    /// Convert the series data to concrete point.
    fn dataToPoint(&self, val: &[Value], _: bool) -> [f64; 2] {
        let axis = &self._axis;
        let rect = self.getRect();
        let val = val.first().map_or(f64::NAN, Value::to_number);

        let coord = axis.toGlobalCoord(axis.dataToCoord(val, false));
        match axis.orient.get() {
            LayoutOrient::Horizontal => [coord, rect.y + rect.height / 2.0],
            LayoutOrient::Vertical => [rect.x + rect.width / 2.0, coord],
        }
    }
}
