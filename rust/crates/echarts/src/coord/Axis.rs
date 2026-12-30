// Ported from echarts/src/coord/Axis.ts and coord/cartesian/Axis2D.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};

use super::axisBand::{calcBandWidth, CalculateBandWidthOpt};
use super::axisHelper::getTickValueOutermost;
use super::axisTickLabelBuilder::{
    calculateCategoryInterval, createAxisLabels, createAxisTicks, AxisInnerStore, AxisLabelInfoDetermined,
    AxisLabelsComputingContext, AxisTickLabelComputingKind,
};
use super::polar::{angle_axis, polarOf};
use super::CoordinateSystem as _;
use crate::component::axis::AxisBuilder;
use crate::model::{ComponentModel, Model};
use crate::util::innerStore::Inner;
use crate::scale::helper::isOrdinalScale;
use crate::scale::{Scale, ScaleGetTicksOpt, ScaleTick};
use crate::util::layout::LayoutOrient;
use crate::util::number::linearMap;

const NORMALIZED_EXTENT: [f64; 2] = [0.0, 1.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisTickCoord {
    pub coord: f64,
    pub tickValue: f64,
    // `true` if onBand fixed.
    pub onBand: bool,
}

/// upstream: `CartesianAxisPosition`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisPosition {
    Top,
    Bottom,
    Left,
    Right,
}

/// Base class of Axis.
///
/// Lifetime: recreate for each main process.
/// \[NOTICE]: Some caches is stored on the axis instance (e.g., `axisTickLabelBuilder.ts`, `scaleRawExtentInfo.ts`),
///  which is based on this lifetime.
///
/// This type is the axis of all coordinate systems. (In upstream `Axis2D` and others extend `Axis`.)
pub struct Axis {
    /// Axis type
    ///  - 'category'
    ///  - 'value'
    ///  - 'time'
    ///  - 'log'
    pub type_: &'static str,

    // Axis dimension. Such as 'x', 'y', 'z', 'angle', 'radius'.
    // The name must be globally unique across different coordinate systems.
    // But they may be not enumerable, e.g., in Radar and Parallel, axis
    // number is not static.
    pub dim: Str,

    // Axis scale
    pub scale: Scale,

    // Make sure that `extent[0] > extent[1]` only if `inverse: true`.
    // The unit is pixel, but not necessarily the global pixel,
    //  probably need to transform (usually rotate) to global pixel.
    _extent: Cell<[f64; 2]>,

    // Injected outside
    pub(super) model: RefCell<Weak<ComponentModel>>,
    // NOTICE: Must ensure `true` is only available on 'category' axis.
    pub onBand: Cell<bool>,
    // Make sure that `extent[0] > extent[1]` only if `inverse: true`.
    // `inverse` can be inferred by `extent` unless `extent[0] === extent[1]`.
    pub inverse: Cell<bool>,

    // To be injected outside. May change - do not use it outside of echarts.
    pub __alignTo: RefCell<Option<Rc<Axis>>>,

    // upstream: `axisInner` of `axisHelper.ts`
    pub(super) noOnMyZero: Cell<bool>,
    // upstream: `axisInner` of `axisTickLabelBuilder.ts`
    pub(super) tickLabelCache: AxisInnerStore,
    // upstream: `scaleInner` of `scaleRawExtentInfo.ts`
    pub(super) dimIdxInCoord: Cell<Option<usize>>,

    // ------------------------------------------------------------------ Axis2D
    /// Axis position
    ///  - 'top'
    ///  - 'bottom'
    ///  - 'left'
    ///  - 'right'
    pub position: AxisPosition,

    /// Only of a `SingleAxis`. Injected outside.
    pub orient: Cell<LayoutOrient>,

    /// Index of axis, can be used as key
    /// Injected outside.
    pub index: Cell<usize>,

    /// See `setTransform`
    coordBase: Cell<f64>,

    /// Injected outside.
    pub axisBuilder: RefCell<Option<Rc<AxisBuilder>>>,

    /// See `getAxesOnZeroOf`
    pub(super) otherAxisOnZeroOf: RefCell<Weak<Axis>>,

    /// What other modules keep on the axis with `makeInner()`, like `util/jitter.ts`. Shared by clones like
    /// the one object of upstream.
    innerStore: Rc<Inner>,
}

impl Axis {
    pub fn new(dim: impl Into<Str>, scale: Scale, extent: [f64; 2]) -> Axis {
        Axis::new2D(dim, scale, extent, "value", AxisPosition::Bottom)
    }

    pub fn new2D(
        dim: impl Into<Str>,
        scale: Scale,
        coordExtent: [f64; 2],
        axisType: &'static str,
        position: AxisPosition,
    ) -> Axis {
        Axis {
            type_: axisType,
            dim: dim.into(),
            scale,
            _extent: Cell::new(coordExtent),
            model: RefCell::default(),
            onBand: Cell::new(false),
            inverse: Cell::new(false),
            __alignTo: RefCell::default(),
            noOnMyZero: Cell::new(false),
            tickLabelCache: AxisInnerStore::default(),
            dimIdxInCoord: Cell::new(None),
            position,
            orient: Cell::new(LayoutOrient::Horizontal),
            index: Cell::new(0),
            coordBase: Cell::new(0.0),
            axisBuilder: RefCell::default(),
            otherAxisOnZeroOf: RefCell::default(),
            innerStore: Rc::default(),
        }
    }

    /// upstream: `makeInner()` keyed on the axis
    pub fn inner<T: Default + 'static>(&self) -> Rc<T> {
        self.innerStore.get()
    }

    /// The model of the axis. It lives as long as its chart.
    pub fn model(&self) -> Rc<ComponentModel> {
        self.model.borrow().upgrade().expect("the axis has a model")
    }

    pub fn setModel(&self, model: &Rc<ComponentModel>) {
        self.model.replace(Rc::downgrade(model));
    }

    /// If axis extent contain given coord
    pub fn contain(&self, coord: f64) -> bool {
        let extent = self._extent.get();
        coord >= extent[0].min(extent[1]) && coord <= extent[0].max(extent[1])
    }

    /// If axis extent contain given data
    pub fn containData(&self, data: &Value) -> bool {
        self.scale.contain(self.scale.parse(data))
    }

    /// Get coord extent.
    pub fn getExtent(&self) -> [f64; 2] {
        self._extent.get()
    }

    /// Set coord extent
    pub fn setExtent(&self, start: f64, end: f64) {
        self._extent.set([start, end]);
    }

    /// Convert data to coord. Data is the rank if it has an ordinal scale
    pub fn dataToCoord(&self, data: impl Into<Value>, clamp: bool) -> f64 {
        let data = self.scale.normalize(self.scale.parse(&data.into()));
        linearMap(data, NORMALIZED_EXTENT, self.makeExtentWithBands(), clamp)
    }

    /// Convert coord to data. Data is the rank if it has an ordinal scale
    pub fn coordToData(&self, coord: f64, clamp: bool) -> f64 {
        let t = linearMap(coord, self.makeExtentWithBands(), NORMALIZED_EXTENT, clamp);
        self.scale.scale(t)
    }

    /// Convert pixel point to data in axis
    pub fn pointToData(&self, point: [f64; 2], clamp: bool) -> f64 {
        let dimIndex = match &*self.dim {
            "radius" => Some(0),
            "angle" => Some(1),
            _ => None,
        };
        if let Some(dimIndex) = dimIndex {
            // upstream: `RadiusAxis.pointToData` and `AngleAxis.pointToData`
            return polarOf(&self.model()).map_or(f64::NAN, |polar| polar.pointToData(point, clamp)[dimIndex]);
        }
        if self.dim == "single" {
            // upstream: `SingleAxis.pointToData`
            return self.coordToData(self.toLocalCoord(point[self.orient.get().index()]), false);
        }
        self.coordToData(self.toLocalCoord(point[if self.dim == "x" { 0 } else { 1 }]), clamp)
    }

    /// Different from `zrUtil.map(axis.getTicks(), axis.dataToCoord, axis)`,
    /// `axis.getTicksCoords` considers `onBand`, which is used by
    /// `boundaryGap:true` of category axis and splitLine and splitArea.
    ///
    /// @param tickModel default: axis.model.getModel('axisTick')
    pub fn getTicksCoords(self: &Rc<Self>, tickModel: Option<&Model>) -> Vec<AxisTickCoord> {
        self.getTicksCoordsWithBreaks(tickModel, ScaleGetTicksOpt::default())
    }

    /// upstream: `getTicksCoords({tickModel, breakTicks, pruneByBreak})`
    pub fn getTicksCoordsWithBreaks(
        self: &Rc<Self>, tickModel: Option<&Model>, opt: ScaleGetTicksOpt,
    ) -> Vec<AxisTickCoord> {
        let defaultTickModel;
        let tickModel = match tickModel {
            Some(tickModel) => tickModel,
            None => {
                defaultTickModel = self.getTickModel();
                &defaultTickModel
            }
        };

        let ticks = createAxisTicks(self, tickModel, opt);
        let toCoord = |tick: &ScaleTick| (self.dataToCoord(getTickValueOutermost(&self.scale, tick), false), tick.clone());
        let mut preTicksCoords: Vec<(f64, ScaleTick)> = ticks.iter().map(toCoord).collect();

        let alignWithLabel = tickModel.get("alignWithLabel").truthy();

        let onBand = fixOnBandTicksCoords(self, &mut preTicksCoords, alignWithLabel);

        preTicksCoords.into_iter().map(|(coord, tick)| AxisTickCoord { coord, tickValue: tick.value, onBand }).collect()
    }

    pub fn getMinorTicksCoords(&self) -> Vec<Vec<AxisTickCoord>> {
        if isOrdinalScale(&self.scale) {
            // Category axis doesn't support minor ticks
            return Vec::new();
        }

        let minorTickModel = self.model().getModel("minorTick");
        let mut splitNumber = minorTickModel.get("splitNumber").to_number();
        // Protection.
        if !(splitNumber > 0.0 && splitNumber < 100.0) {
            splitNumber = 5.0;
        }
        let toCoord = |minorTick: f64| AxisTickCoord {
            coord: self.dataToCoord(minorTick, false),
            tickValue: minorTick,
            onBand: false,
        };
        let minorTicks = self.scale.getMinorTicks(splitNumber);
        minorTicks.into_iter().map(|minorTicksGroup| minorTicksGroup.into_iter().map(toCoord).collect()).collect()
    }

    /// @param ctx `AxisTickLabelComputingKind.determine` if it is missing
    pub fn getViewLabels(self: &Rc<Self>, ctx: Option<&AxisLabelsComputingContext>) -> Rc<Vec<AxisLabelInfoDetermined>> {
        match ctx {
            Some(ctx) => createAxisLabels(self, ctx),
            None => createAxisLabels(self, &AxisLabelsComputingContext::new(AxisTickLabelComputingKind::Determine)),
        }
    }

    pub fn getLabelModel(&self) -> Model {
        let model = self.model();
        // upstream: `TimelineAxis.getLabelModel`
        // Force override
        model.getModel(if model.mainType == "timeline" { "label" } else { "axisLabel" })
    }

    /// Notice here we only get the default tick model. For splitLine
    /// or splitArea, we should pass the splitLineModel or splitAreaModel
    /// manually when calling `getTicksCoords`.
    /// In GL, this method may be overridden to:
    /// `axisModel.getModel('axisTick', grid3DModel.getModel('axisTick'));`
    pub fn getTickModel(&self) -> Model {
        self.model().getModel("axisTick")
    }

    /// @deprecated Use `calcBandWidth` instead.
    pub fn getBandWidth(&self) -> f64 {
        calcBandWidth(self, CalculateBandWidthOpt { min: Some(1.0), ..Default::default() }).w
        // NOTICE: Do not add logic here. Implement everthing in `calcBandWidth`.
    }

    /// Get axis rotate, by degree.
    pub fn getRotate(&self) -> f64 {
        if self.isHorizontal() { 0.0 } else { 90.0 }
    }

    /// Only be called in category axis.
    /// Can be overridden, consider other axes like in 3D.
    /// @return Auto interval for category axis tick and label
    pub fn calculateCategoryInterval(self: &Rc<Self>, ctx: &AxisLabelsComputingContext) -> f64 {
        if self.dim == "angle" {
            return angle_axis::calculateCategoryInterval(self);
        }
        calculateCategoryInterval(self, ctx)
    }

    fn makeExtentWithBands(&self) -> [f64; 2] {
        let mut extent = self.getExtent();
        if let Some(scale) = self.scale.ordinal().filter(|_| self.onBand.get()) {
            let size = extent[1] - extent[0];
            let margin = size / scale.count() / 2.0;
            extent[0] += margin;
            extent[1] -= margin;
        }
        extent
    }

    // ------------------------------------------------------------------ Axis2D

    /// upstream: `updateAxisTransform` of `Grid.ts` and `Single.ts`
    pub(super) fn setTransform(&self, coordBase: f64) {
        self.coordBase.set(coordBase);
    }

    /// Transform global coord to local coord,
    /// i.e. let localCoord = axis.toLocalCoord(80);
    pub fn toLocalCoord(&self, coord: f64) -> f64 {
        let coordBase = self.coordBase.get();
        if self.isAlongX() { coord - coordBase } else { self.extentSum() - coord + coordBase }
    }

    /// Transform global coord to local coord,
    /// i.e. let globalCoord = axis.toLocalCoord(40);
    pub fn toGlobalCoord(&self, coord: f64) -> f64 {
        let coordBase = self.coordBase.get();
        if self.isAlongX() { coord + coordBase } else { self.extentSum() - coord + coordBase }
    }

    fn isAlongX(&self) -> bool {
        self.dim == "x" || (self.dim == "single" && self.isHorizontal())
    }

    fn extentSum(&self) -> f64 {
        let extent = self._extent.get();
        extent[0] + extent[1]
    }

    /// Implemented in <module:echarts/coord/cartesian/Grid>.
    /// @return If not on zero of other axis, return null/undefined.
    ///         If no axes, return an empty array.
    pub fn getAxesOnZeroOf(&self) -> Option<Rc<Axis>> {
        self.otherAxisOnZeroOf.borrow().upgrade()
    }

    /// upstream: `fixAxisOnZero` of `Grid.ts` sets `getAxesOnZeroOf`
    pub(super) fn setAxisOnZeroOf(&self, axis: Option<&Rc<Axis>>) {
        self.otherAxisOnZeroOf.replace(axis.map(Rc::downgrade).unwrap_or_default());
    }

    pub fn isHorizontal(&self) -> bool {
        matches!(self.position, AxisPosition::Top | AxisPosition::Bottom)
    }

    /// Each item cooresponds to this.getExtent(), which
    /// means globalExtent[0] may greater than globalExtent[1],
    /// unless `asc` is input.
    pub fn getGlobalExtent(&self, asc: bool) -> [f64; 2] {
        let mut ret = self.getExtent().map(|coord| self.toGlobalCoord(coord));
        if asc && ret[0] > ret[1] {
            ret.reverse();
        }
        ret
    }

    /// Set ordinalSortInfo
    /// @param info ordinal numbers, upstream: `OrdinalSortInfo['ordinalNumbers']`
    pub fn setCategorySortInfo(&self, ordinalNumbers: &[f64]) {
        if let Some(scale) = self.scale.ordinal() {
            self.model().updateOption(|option| {
                option.set("categorySortInfo", jsvalue::obj! { ordinalNumbers: ordinalNumbers.to_vec() });
            });
            scale.setSortInfo(Some(ordinalNumbers));
        }
    }
}

/// `axis.onBand: true` (i.e., `boundaryGap: true` in ec option) and `CategoryTickLabelSplitIntervalOption`
///  affects `axisTick`/`axisLabel`/`splitLine`/`splitArea`.
///
/// Currently, the visual result is best only when `axisTick/splitLine/splitArea.interval === 0`.
/// The typical case is:
/// ```text
///      |---|---|---|     <= This is the input `preTicksCoords`
///      0   1   2   3        (having been added half band width by `makeExtentWithBands`).
///    |---|---|---|---|  <= This is the result.
///      0   1   2   3
/// ```
///
/// When `interval > 0`, the visual result may be odd for `axisLabel` and `customValues`, but acceptable
/// for `axisTick` `splitLine` and `splitArea`:
/// ```text
///      |---~---|---~---~---|---|    <= This is the input `preTicksCoords`; `interval: 2; min: 1; max: 7`.
///      ₁   ₂   3   ₄   ₅   6   ₇       Subscript numbers (`₀`, `₁`, `₃`) indicate axis labels are hidden
///                                      (by default settings) due to off-interval.
///                                      A tilde (`~`) indicates a tick ignored due to off-interval.
///    |---~---|---~---~---|---~---|  <= This is the result.
///      ₁   ₂   3   ₄   ₅   6   ₇
/// ```
///
/// NOTE:
///  - A inappropriate result may cause misleading (e.g., split 2 bars of a single data item when there
///    are two bar series).
///  - See also #11176 #11186 .
/// PENDING:
///  - The show/hide of `axisLabel` may be optimized when `interval > 1 and be an even number`,
///    but that may introduce complex and still not perfect in odd number, and may not necessary if
///    `axisTick: {show: false}` and `axisLabel` can auto hidden when overlapping.
///
/// return: whether coords are modified according to `onBand`.
fn fixOnBandTicksCoords(axis: &Axis, preTicksCoords: &mut Vec<(f64, ScaleTick)>, alignWithLabel: bool) -> bool {
    if !axis.onBand.get() || alignWithLabel || preTicksCoords.is_empty() {
        return false;
    }

    // Assume:
    //  - If `onBand: true`, `bandWidth` has been calculated by `ticksLen + 1` rather than `ticksLen`.
    //  - If `interval > 0`, some ticks may be ignored, but `ticksCoords` has always included boundary
    //    ticks of axis extent, and be `offInterval: true` if off-interval.
    //  - No need to consider breaks, since axis break is not supported in category axis.
    let bandWidth = calcBandWidth(axis, CalculateBandWidthOpt::default()).w;
    if bandWidth == 0.0 || bandWidth.is_nan() {
        return false;
    }

    for ticksItem in preTicksCoords.iter_mut() {
        ticksItem.0 -= bandWidth / 2.0;
    }

    let dataExtent = axis.scale.getExtent();
    if let Some((oldLast, tick)) = preTicksCoords.last().cloned() {
        if tick.offInterval {
            preTicksCoords.pop();
        }
        preTicksCoords.push((oldLast + bandWidth, ScaleTick::new(dataExtent[1] + 1.0)));
    }

    true
}
