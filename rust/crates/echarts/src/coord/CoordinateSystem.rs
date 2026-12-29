// Ported from echarts/src/coord/CoordinateSystem.ts — keep in sync with upstream

use std::any::Any;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::matrix::MatrixArray;
use zrender::core::BoundingRect;

use super::polar::PolarArea;
use super::Axis;
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::model::ParsedModelFinder;

/// upstream: `CoordinateSystemDataLayout`
#[derive(Debug, Clone, Copy)]
pub struct CoordinateSystemDataLayout {
    pub rect: BoundingRect,
    pub contentRect: Option<BoundingRect>,
    /// Only from a matrix. See `MatrixXYLocatorRange`.
    pub matrixXYLocatorRange: Option<[[f64; 2]; 2]>,
}

impl CoordinateSystemDataLayout {
    /// For the callers of the API
    pub fn to_value(&self) -> Value {
        let rect = |rect: &BoundingRect| obj! { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
        let mut layout = obj! { rect: rect(&self.rect) };
        if let Some(contentRect) = &self.contentRect {
            layout.set("contentRect", rect(contentRect));
        }
        if let Some(range) = &self.matrixXYLocatorRange {
            layout.set("matrixXYLocatorRange", range.iter().map(|range| range.to_vec().into()).collect::<Vec<Value>>());
        }
        layout.into()
    }
}

/// upstream: `CoordinateSystemClipArea`, which is a shape with a method `contain`
#[derive(Debug, Clone, Copy)]
pub enum CoordinateSystemClipArea {
    Rect(BoundingRect),
    Polar(PolarArea),
}

impl CoordinateSystemClipArea {
    pub fn contain(&self, x: f64, y: f64) -> bool {
        match self {
            CoordinateSystemClipArea::Rect(rect) => rect.contain(x, y),
            CoordinateSystemClipArea::Polar(area) => area.contain(x, y),
        }
    }

    pub fn rect(&self) -> Option<BoundingRect> {
        match self {
            CoordinateSystemClipArea::Rect(rect) => Some(*rect),
            CoordinateSystemClipArea::Polar(_) => None,
        }
    }

    /// upstream: the members `x`, `y`, `width` and `height`, which every area has
    pub fn boundingBox(&self) -> BoundingRect {
        match self {
            CoordinateSystemClipArea::Rect(rect) => *rect,
            CoordinateSystemClipArea::Polar(area) => {
                BoundingRect::new(area.cx - area.r, area.cy - area.r, area.r * 2.0, area.r * 2.0)
            }
        }
    }
}

/// The instance get from `CoordinateSystemManger` is `CoordinateSystemMaster`.
/// Consider a typical case: `grid` is a `CoordinateSystemMaster`, and it contains
/// one or multiple `cartesian2d`s, which are `CoordinateSystem`s.
#[allow(unused_variables)]
pub trait CoordinateSystemMaster: Any {
    // FIXME current dimensions must be string[].
    // check and unify the definition.
    // Should be the same as its coordinateSystemCreator.
    fn dimensions(&self) -> Vec<Str>;

    fn model(&self) -> Option<Rc<ComponentModel>> {
        None
    }

    fn update(&self, ecModel: &Rc<GlobalModel>, api: &Api) {}

    // This methods is also responsible for determining whether this
    // coordinate system is applicable to the given `finder`.
    // Each coordinate system will be tried, until one returns non-
    // null/undefined value.
    // Aslo support
    //  const resultNumber = convertToPixel({someAxis: 0}, number);
    fn convertToPixel(
        &self, ecModel: &GlobalModel, finder: &ParsedModelFinder, value: &Value, opt: &Value,
    ) -> Option<Value> {
        None
    }

    fn convertToLayout(
        &self, ecModel: &GlobalModel, finder: &ParsedModelFinder, value: &Value, opt: &Value,
    ) -> Option<Value> {
        None
    }

    // This methods is also responsible for determining whether this
    // coordinate system is applicable to the given `finder`.
    // Each coordinate system will be tried, until one returns non-
    // null/undefined value.
    fn convertFromPixel(
        &self, ecModel: &GlobalModel, finder: &ParsedModelFinder, pixelValue: &Value, opt: &Value,
    ) -> Option<Value> {
        None
    }

    // @param point Point in global pixel coordinate system.
    // The signature of this method should be the same as `CoordinateSystemExecutive`
    fn containPoint(&self, point: [f64; 2]) -> bool;

    // Must be implemented when `axisPointerEnabled` is `true`.
    fn getAxes(&self) -> Vec<Rc<Axis>> {
        Vec::new()
    }

    fn axisPointerEnabled(&self) -> bool {
        false
    }

    /// @return baseAxes, otherAxes
    fn getTooltipAxes(&self, dim: &str) -> [Vec<Rc<Axis>>; 2] {
        <_>::default()
    }

    /// Get layout rect or coordinate system
    fn getRect(&self) -> Option<BoundingRect> {
        None
    }
}

/// For example: cartesian is CoordinateSystem.
/// series.coordinateSystem is CoordinateSystem.
#[allow(unused_variables)]
pub trait CoordinateSystem: Any {
    fn type_(&self) -> &'static str;

    /// Master of coordinate system. For example:
    /// Grid is master of cartesian.
    fn master(&self) -> Option<Rc<dyn CoordinateSystemMaster>> {
        None
    }

    // Should be the same as its coordinateSystemCreator.
    fn dimensions(&self) -> Vec<Str>;

    /// `coordSys` and `api` for the callback of a custom series, of a coordinate system outside of this crate.
    /// (`CustomView` has the functions of the others.)
    fn prepareCustoms(self: Rc<Self>) -> Option<(Object, Object)> {
        None
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        None
    }

    /// @param clamp The callers that have no option for it pass `false`, which stands for the default of the
    ///  coordinate system. (Calendar and Matrix have own methods with all of their options.)
    /// @return Point in global pixel coordinate system.
    ///  An invalid returned point should be represented by `[NaN, NaN]`.
    fn dataToPoint(&self, data: &[Value], clamp: bool) -> [f64; 2];

    /// @param data See the meaning in `dataToPoint`.
    /// @return Layout in global pixel coordinate system.
    ///  An invalid returned rect should be represented by `{x: NaN, y: NaN, width: NaN, height: NaN}`.
    ///  `None` if this coordinate system does not have this method.
    fn dataToLayout(&self, data: &Value) -> Option<CoordinateSystemDataLayout> {
        None
    }

    /// Some coord sys (like Parallel) might do not have `pointToData`,
    /// or the meaning of this kind of features is not clear yet.
    /// @param point point Point in global pixel coordinate system.
    /// @return data
    ///  An invalid returned data should be represented by `[NaN, NaN]` or `NaN`,
    ///  rather than `null/undefined`, which represents not-applicable in `convertFromPixel`.
    ///  Return `OrdinalNumber` in ordianal (category axis) case.
    ///  Return timestamp in time axis.
    fn pointToData(&self, point: [f64; 2], clamp: bool) -> Vec<f64> {
        Vec::new()
    }

    // @param point Point in global pixel coordinate system.
    fn containPoint(&self, point: [f64; 2]) -> bool;

    fn getAxes(&self) -> Vec<Rc<Axis>> {
        Vec::new()
    }

    fn getAxis(&self, dim: &str) -> Option<Rc<Axis>> {
        None
    }

    /// FIXME: Remove this method? See details in `Cartesian2D['getBaseAxis']`
    fn getBaseAxis(&self) -> Option<Rc<Axis>> {
        None
    }

    fn getOtherAxis(&self, baseAxis: &Axis) -> Option<Rc<Axis>> {
        None
    }

    fn clampData(&self, data: &[Value]) -> Vec<f64> {
        data.iter().map(Value::to_number).collect()
    }

    /// `None` if this coordinate system does not have this method. (Only polar and cartesian have it.)
    fn containData(&self, data: &[Value]) -> Option<bool> {
        None
    }

    /// `None` if this coordinate system does not have this method. (Only cartesian has it.)
    fn containZone(&self, data1: &[Value], data2: &[Value]) -> Option<bool> {
        None
    }

    /// Clip area will be returned by getArea of CoordinateSystem.
    /// It is used to clip the graphic elements with the contain methods.
    fn getArea(&self, tolerance: f64) -> Option<CoordinateSystemClipArea> {
        None
    }

    fn shouldClip(&self) -> bool {
        true
    }

    /// Optional; e.g. only for `GeoLikeCoordSys`.
    /// @see VIEW_COORD_SYS_TRANS_RAW
    fn getViewRect(&self) -> Option<BoundingRect> {
        None
    }

    /// Optional; e.g. only for `GeoLikeCoordSys`.
    fn getRoamTransform(&self) -> Option<MatrixArray> {
        None
    }

    // Currently only Cartesian2D implements it.
    // But if other coordinate systems implement it, should follow this signature.
    fn getAxesByScale(&self, scaleType: &str) -> Vec<Rc<Axis>> {
        Vec::new()
    }
}

pub fn isGeoLikeCoordSys(coordSys: &dyn CoordinateSystem) -> bool {
    let dimensions = coordSys.dimensions();
    let is = |i: usize, name: &str| dimensions.get(i).is_some_and(|dim| *dim == name);
    // Not use coordSys.type === 'geo' because coordSys maybe extended
    is(0, "lng") && is(1, "lat") && coordSys.getViewRect().is_some()
}

/// The coordinate system as its own type
pub fn downcast<T: CoordinateSystem>(coordSys: Rc<dyn CoordinateSystem>) -> Option<Rc<T>> {
    (coordSys as Rc<dyn Any>).downcast().ok()
}
