// Ported from echarts/src/coord/cartesian/Grid.ts — keep in sync with upstream
//! Grid is a region which contains at most 4 cartesian systems
//!
//! TODO Default cartesian

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{Object, Str, Value};
use zrender::core::jsMath::max as mathMax;
use zrender::core::{platform, BoundingRect};

use super::cartesianAxisHelper::{
    createCartesianAxisViewCommonPartBuilder, findAxisModels, updateCartesianAxisViewCommonPartBuilder,
};
use super::{Cartesian2D, CARTESIAN_2D_DIMENSIONS, COORD_SYS_TYPE_CARTESIAN_2D};
use super::grid_model::{gridOfModel, GridModelProps, OUTER_BOUNDS_CLAMP_DEFAULT, OUTER_BOUNDS_DEFAULT};
use crate::component::axis::{
    getLabelInfo, moveIfOverlapByLinearLabels, resolveAxisNameOverlapDefault, AxisBuilderAxisPartMap,
    AxisBuilderBuildExtraParams, AxisBuilderCfgDetermined, AxisBuilderSharedContext, AxisBuilderSharedContextRecord,
};
use crate::coord::axisAlignTicks::scaleCalcAlign;
use crate::coord::axisHelper::{
    createScaleByModel, determineAxisType, getScaleValuePositionKind, getTickValueOutermost, isAxisOnBand,
    isNameLocationCenter, isOnAxisZeroDiscouraged, retrieveAxisBreaksOption, shouldAxisShow, ScaleValuePositionKind,
};
use crate::coord::axisNiceTicks::scaleCalcNice;
use crate::coord::axisStatistics::associateSeriesWithAxis;
use crate::coord::scaleRawExtentInfo::{
    scaleRawExtentInfoCreate, scaleRawExtentInfoEnableBoxCoordSysUsage, AxisExtentInfoBuildFrom,
};
use crate::coord::{Axis, AxisPosition, CoordinateSystem, CoordinateSystemMaster};
use crate::core::coordinateSystem::{injectCoordSysByOption, InjectCoordSysOpt};
use crate::core::Api;
use crate::label::labelLayoutHelper::LabelLayoutData;
use crate::model::{ComponentModel, GlobalModel};
use crate::scale::break_::hasBreaks;
use crate::scale::helper::isIntervalOrLogScale;
use crate::scale::ScaleGetTicksOpt;
use crate::util::graphic::expandOrShrinkRect;
use crate::util::layout::{getLayoutRect, getRefContainer};
use crate::util::model::{ParsedModelFinder, SINGLE_REFERRING};
use crate::util::number::parsePositionSizeOption;

/// The axes of a grid, in the order of axisIndex
#[derive(Default)]
struct AxesMap {
    x: Vec<Rc<Axis>>,
    y: Vec<Rc<Axis>>,
}

impl AxesMap {
    fn of(&self, dim: &str) -> &[Rc<Axis>] {
        if dim == "x" { &self.x } else { &self.y }
    }

    /// First the x axes, then the y axes
    fn all(&self) -> impl Iterator<Item = &Rc<Axis>> {
        self.x.iter().chain(&self.y)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ParsedOuterBoundsContain {
    All,
    AxisLabel,
}

pub struct Grid {
    _coordsList: Vec<Rc<Cartesian2D>>,
    _axesMap: AxesMap,
    _axesList: Vec<Rc<Axis>>,
    _rect: Cell<BoundingRect>,

    model: Weak<ComponentModel>,

    // Injected:
    pub name: RefCell<Str>,
}

impl Grid {
    fn new(gridModel: &Rc<ComponentModel>, ecModel: &GlobalModel) -> Rc<Grid> {
        // Initialize cartesian coordinate systems
        let (axesMap, axesList) = initAxes(gridModel, ecModel);

        Rc::new_cyclic(|grid: &Weak<Grid>| {
            // Create cartesian2d
            let mut coordsList = Vec::new();
            for xAxis in &axesMap.x {
                for yAxis in &axesMap.y {
                    let key = format!("x{}y{}", xAxis.index.get(), yAxis.index.get()).into();
                    let axes = [xAxis.clone(), yAxis.clone()];
                    coordsList.push(Rc::new(Cartesian2D::new(key, axes, Rc::downgrade(gridModel), grid.clone())));
                }
            }

            prepareAlignToInCoordSysCreate(&axesMap.x);
            prepareAlignToInCoordSysCreate(&axesMap.y);

            Grid {
                _coordsList: coordsList,
                _axesMap: axesMap,
                _axesList: axesList,
                _rect: Cell::default(),
                model: Rc::downgrade(gridModel),
                name: RefCell::default(),
            }
        })
    }

    pub fn getRect(&self) -> BoundingRect {
        self._rect.get()
    }

    /// Resize the grid.
    ///
    /// \[NOTE]
    /// If both "grid.containLabel/grid.contain" and pixel-required-data-processing (such as, "dataSampling")
    /// exist, circular dependency occurs in logic.
    /// The final compromised sequence is:
    ///  1. Calculate "axis.extent" (pixel extent) and AffineTransform based on only "grid layout options".
    ///      Not accurate if "grid.containLabel/grid.contain" is required, but it is a compromise to avoid
    ///      circular dependency.
    ///  2. Perform "series data processing" (where "dataSampling" requires "axis.extent").
    ///  3. Calculate "scale.extent" (data extent) based on "processed series data".
    ///  4. Modify "axis.extent" for "grid.containLabel/grid.contain":
    ///      4.1. Calculate "axis labels" based on "scale.extent".
    ///      4.2. Modify "axis.extent" by the bounding rects of "axis labels and names".
    pub fn resize(&self, gridModel: &ComponentModel, api: &Api, beforeDataProcessing: bool) {
        let refContainer = getRefContainer(gridModel, api);
        let mut gridRect = getLayoutRect(&gridModel.getBoxLayoutParams(), &refContainer, &Value::Undefined).rect;
        self._rect.set(gridRect);
        // PENDING: whether to support that if the input `coord` is out of the base coord sys,
        //  do not render anything. At present, the behavior is undefined.

        let axesMap = &self._axesMap;

        let optionContainLabel = gridModel.get("containLabel").truthy(); // No `.get(, true)` for backward compat.

        // NOTE: The axis pixel extent is also required by some estimation, e.g., in coord sys update stage,
        // bars on 'time'/'value' axis need it to calculate the supplementary scale extent to avoid edge bars
        // overflowing the axis (see `barGrid.ts`). Therefore, axis pixel extent need to be set early, even
        // may not be accurate.
        updateAllAxisExtentTransByGridRect(axesMap, &gridRect);

        if beforeDataProcessing {
            return;
        }

        let axisBuilderSharedCtx = createAxisBiulders(&gridRect, &self._coordsList, axesMap, optionContainLabel, api);

        let mut noPxChange = false;
        if optionContainLabel {
            if let Some(layOut) = legacyLayOutGridByContainLabel.get() {
                layOut(&self._axesList, &mut gridRect);
                updateAllAxisExtentTransByGridRect(axesMap, &gridRect);
            } else {
                noPxChange = layOutGridByOuterBounds(
                    &gridRect.clone(),
                    ParsedOuterBoundsContain::AxisLabel,
                    [0.0; 2],
                    &mut gridRect,
                    axesMap,
                    &axisBuilderSharedCtx,
                    &refContainer,
                );
            }
        } else {
            let (outerBoundsRect, parsedOuterBoundsContain, outerBoundsClamp) =
                prepareOuterBounds(gridModel, &gridRect, &refContainer);
            if let Some(outerBoundsRect) = outerBoundsRect {
                noPxChange = layOutGridByOuterBounds(
                    &outerBoundsRect,
                    parsedOuterBoundsContain,
                    outerBoundsClamp,
                    &mut gridRect,
                    axesMap,
                    &axisBuilderSharedCtx,
                    &refContainer,
                );
            }
        }
        self._rect.set(gridRect);

        createOrUpdateAxesView(&gridRect, axesMap, true, None, noPxChange, &refContainer);

        for coord in &self._coordsList {
            // Calculate affine matrix to accelerate the data to point transform.
            // If all the axes scales are time or value.
            coord.calcAffineTransform();
        }
    }

    pub fn getAxis(&self, dim: &str, axisIndex: usize) -> Option<Rc<Axis>> {
        self._axesMap.of(dim).iter().find(|axis| axis.index.get() == axisIndex).cloned()
    }

    /// Usage:
    ///      grid.getCartesian(xAxisIndex, yAxisIndex);
    ///      grid.getCartesian(xAxisIndex, None);
    ///      grid.getCartesian(None, yAxisIndex);
    ///
    /// When only xAxisIndex or yAxisIndex given, find its first cartesian.
    pub fn getCartesian(&self, xAxisIndex: Option<usize>, yAxisIndex: Option<usize>) -> Option<Rc<Cartesian2D>> {
        let find = |coord: &&Rc<Cartesian2D>| {
            let isX = xAxisIndex == Some(coord.xAxis().index.get());
            let isY = yAxisIndex == Some(coord.yAxis().index.get());
            if xAxisIndex.is_some() && yAxisIndex.is_some() { isX && isY } else { isX || isY }
        };
        self._coordsList.iter().find(find).cloned()
    }

    pub fn getCartesians(&self) -> &[Rc<Cartesian2D>] {
        &self._coordsList
    }

    fn _findConvertTarget(&self, finder: &ParsedModelFinder) -> (Option<Rc<Cartesian2D>>, Option<Rc<Axis>>) {
        let seriesModel = finder.model("series");
        let axisModelOf = |mainType: &str| {
            finder.model(mainType).cloned().or_else(|| {
                seriesModel?.getReferringComponents(mainType, SINGLE_REFERRING).models.into_iter().next()
            })
        };
        let xAxisModel = axisModelOf("xAxis");
        let yAxisModel = axisModelOf("yAxis");

        if let Some(seriesModel) = seriesModel {
            let coordSys = seriesModel.coordinateSystem().and_then(crate::coord::downcast::<Cartesian2D>);
            return (coordSys.filter(|coordSys| self._coordsList.iter().any(|coord| Rc::ptr_eq(coord, coordSys))), None);
        }
        match (xAxisModel, yAxisModel) {
            (Some(xAxisModel), Some(yAxisModel)) => {
                (self.getCartesian(Some(xAxisModel.componentIndex), Some(yAxisModel.componentIndex)), None)
            }
            (Some(xAxisModel), None) => (None, self.getAxis("x", xAxisModel.componentIndex)),
            (None, Some(yAxisModel)) => (None, self.getAxis("y", yAxisModel.componentIndex)),
            // Lowest priority.
            (None, None) => {
                let isThis = |gridModel: &Rc<ComponentModel>| {
                    gridOfModel(gridModel).is_some_and(|grid| std::ptr::eq(&*grid, self))
                };
                (finder.model("grid").filter(|m| isThis(m)).and_then(|_| self._coordsList.first().cloned()), None)
            }
        }
    }

    pub fn create(ecModel: &Rc<GlobalModel>, api: &Api) -> Vec<Rc<dyn CoordinateSystemMaster>> {
        let mut grids: Vec<Rc<dyn CoordinateSystemMaster>> = Vec::new();
        ecModel.eachComponent("grid", |gridModel, idx| {
            let grid = Grid::new(gridModel, ecModel);
            grid.name.replace(format!("grid_{idx}").into());
            // dataSampling requires axis extent, so resize
            // should be performed in create stage.
            grid.resize(gridModel, api, true);

            gridModel.inner::<GridModelProps>().coordinateSystem.replace(Some(grid.clone()));

            for axis in &grid._axesList {
                scaleRawExtentInfoEnableBoxCoordSysUsage(axis, &CARTESIAN_2D_DIMENSIONS);
            }

            grids.push(grid);
        });

        // Inject the coordinateSystems into seriesModel
        ecModel.eachSeries(|seriesModel, _| {
            let axes: RefCell<Vec<Rc<Axis>>> = RefCell::default();

            let coordSysProvider = |_: &str, _: &ComponentModel| -> Option<Rc<dyn CoordinateSystem>> {
                let [xAxisModel, yAxisModel] = findAxisModels(seriesModel)?;
                axes.replace([&xAxisModel, &yAxisModel].into_iter().filter_map(|model| model.axis()).collect());

                let gridModel = xAxisModel.getCoordSysModel()?;
                if !yAxisModel.getCoordSysModel().is_some_and(|yGridModel| Rc::ptr_eq(&yGridModel, &gridModel)) {
                    // (Upstream throws in dev mode.)
                    platform::log("xAxis and yAxis must use the same grid");
                    return None;
                }

                let grid = gridOfModel(&gridModel)?;
                Some(grid.getCartesian(Some(xAxisModel.componentIndex), Some(yAxisModel.componentIndex))?)
            };
            injectCoordSysByOption(InjectCoordSysOpt {
                targetModel: seriesModel,
                coordSysType: COORD_SYS_TYPE_CARTESIAN_2D,
                coordSysProvider: &coordSysProvider,
                isDefaultDataCoordSys: false,
                allowNotFound: false,
            });
            if let [xAxis, yAxis] = &*axes.take() {
                associateSeriesWithAxis(xAxis, seriesModel, COORD_SYS_TYPE_CARTESIAN_2D);
                associateSeriesWithAxis(yAxis, seriesModel, COORD_SYS_TYPE_CARTESIAN_2D);
            }
        });

        grids
    }
}

impl CoordinateSystemMaster for Grid {
    // For deciding which dimensions to use when creating list data
    fn dimensions(&self) -> Vec<Str> {
        CARTESIAN_2D_DIMENSIONS.map(Str::from).to_vec()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self.model.upgrade()
    }

    fn update(&self, _ecModel: &Rc<GlobalModel>, api: &Api) {
        let axesMap = &self._axesMap;

        for axis in &self._axesList {
            scaleRawExtentInfoCreate(axis, AxisExtentInfoBuildFrom::CoordSysUpdate);
            if let Some(scale) = axis.scale.ordinal() {
                let sortInfo = axis.model().get("categorySortInfo").get("ordinalNumbers").clone();
                let ordinalNumbers: Option<Vec<f64>> =
                    sortInfo.as_array().map(|numbers| numbers.iter().map(Value::to_number).collect());
                scale.setSortInfo(ordinalNumbers.as_deref());
            }
        }

        updateAxisTicks(&axesMap.x);
        updateAxisTicks(&axesMap.y);

        // Whether onZero target.
        let mut onZeroRecords: Vec<Rc<Axis>> = Vec::new();

        for xAxis in &axesMap.x {
            fixAxisOnZero(axesMap, "y", xAxis, &mut onZeroRecords);
        }
        for yAxis in &axesMap.y {
            fixAxisOnZero(axesMap, "x", yAxis, &mut onZeroRecords);
        }

        // Resize again if containLabel is enabled
        // FIXME It may cause getting wrong grid size in data processing stage
        if let Some(model) = self.model.upgrade() {
            self.resize(&model, api, false);
        }
    }

    fn convertToPixel(&self, _: &GlobalModel, finder: &ParsedModelFinder, value: &Value, _opt: &Value) -> Option<Value> {
        match self._findConvertTarget(finder) {
            (Some(cartesian), _) => {
                Some(cartesian.dataToPoint(value.as_array().unwrap_or(&[]), false).to_vec().into())
            }
            (None, Some(axis)) => Some(axis.toGlobalCoord(axis.dataToCoord(value.clone(), false)).into()),
            _ => None,
        }
    }

    fn convertFromPixel(&self, _: &GlobalModel, finder: &ParsedModelFinder, value: &Value, _opt: &Value) -> Option<Value> {
        match self._findConvertTarget(finder) {
            (Some(cartesian), _) => {
                let point = [value.at(0).to_number(), value.at(1).to_number()];
                Some(cartesian.pointToData(point, false).into())
            }
            (None, Some(axis)) => Some(axis.coordToData(axis.toLocalCoord(value.to_number()), false).into()),
            _ => None,
        }
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        self._coordsList.first().is_some_and(|coord| coord.containPoint(point))
    }

    fn getAxes(&self) -> Vec<Rc<Axis>> {
        self._axesList.clone()
    }

    fn axisPointerEnabled(&self) -> bool {
        true
    }

    /// @param dim 'x' or 'y' or 'auto' or empty
    fn getTooltipAxes(&self, dim: &str) -> [Vec<Rc<Axis>>; 2] {
        let mut baseAxes: Vec<Rc<Axis>> = Vec::new();
        let mut otherAxes: Vec<Rc<Axis>> = Vec::new();
        let add = |axes: &mut Vec<Rc<Axis>>, axis: Rc<Axis>| {
            if !axes.iter().any(|known| Rc::ptr_eq(known, &axis)) {
                axes.push(axis);
            }
        };

        for cartesian in &self._coordsList {
            let baseAxis =
                if !dim.is_empty() && dim != "auto" { cartesian.getAxis(dim) } else { cartesian.getBaseAxis() };
            let Some(baseAxis) = baseAxis else { continue };
            let otherAxis = cartesian.getOtherAxis(&baseAxis);
            add(&mut baseAxes, baseAxis);
            if let Some(otherAxis) = otherAxis {
                add(&mut otherAxes, otherAxis);
            }
        }

        [baseAxes, otherAxes]
    }

    fn getRect(&self) -> Option<BoundingRect> {
        Some(self._rect.get())
    }
}

/// upstream: `_initCartesian`, the part that creates the axes
///
/// @return the axes by their dimension, and all axes
fn initAxes(gridModel: &Rc<ComponentModel>, ecModel: &GlobalModel) -> (AxesMap, Vec<Rc<Axis>>) {
    let mut axesMap = AxesMap::default();

    let mut bottomUsed = false;
    let mut leftUsed = false;

    // Create axis
    for dimName in CARTESIAN_2D_DIMENSIONS {
        ecModel.eachComponent(if dimName == "x" { "xAxis" } else { "yAxis" }, |axisModel, idx| {
            if !isAxisUsedInTheGrid(axisModel, gridModel) {
                return;
            }

            let axisPosition = axisModel.get("position");
            let axisPosition = if dimName == "x" {
                // Fix position
                match axisPosition.as_str() {
                    Some("top") => AxisPosition::Top,
                    Some("bottom") => AxisPosition::Bottom,
                    // Default bottom of X
                    _ if bottomUsed => AxisPosition::Top,
                    _ => AxisPosition::Bottom,
                }
            } else {
                // Fix position
                match axisPosition.as_str() {
                    Some("left") => AxisPosition::Left,
                    Some("right") => AxisPosition::Right,
                    // Default left of Y
                    _ if leftUsed => AxisPosition::Right,
                    _ => AxisPosition::Left,
                }
            };
            bottomUsed |= axisPosition == AxisPosition::Bottom;
            leftUsed |= axisPosition == AxisPosition::Left;

            let axisType = determineAxisType(axisModel);
            let axis = Rc::new(Axis::new2D(
                dimName,
                createScaleByModel(axisModel, axisType, true),
                [0.0, 0.0],
                axisType,
                axisPosition,
            ));

            axis.onBand.set(isAxisOnBand(&axis.scale, axisModel));
            axis.inverse.set(axisModel.get("inverse").truthy());

            // Inject axis into axisModel
            axisModel.setAxis(&axis);

            // Inject axisModel into axis
            axis.setModel(axisModel);

            // Index of axis, can be used as key
            axis.index.set(idx);

            if dimName == "x" {
                axesMap.x.push(axis);
            } else {
                axesMap.y.push(axis);
            }
        });
    }

    if axesMap.x.is_empty() || axesMap.y.is_empty() {
        // Roll back when there no either x or y axis
        return <_>::default();
    }

    let axesList = axesMap.all().cloned().collect();
    (axesMap, axesList)
}

/// Check if the axis is used in the specified grid.
fn isAxisUsedInTheGrid(axisModel: &ComponentModel, gridModel: &Rc<ComponentModel>) -> bool {
    axisModel.getCoordSysModel().is_some_and(|model| Rc::ptr_eq(&model, gridModel))
}

/// @param axes in the order of axisIndex
fn updateAxisTicks(axes: &[Rc<Axis>]) {
    let mut axisNeedsAlign = Vec::new();

    // Reverse order
    for axis in axes.iter().rev() {
        let alignTo = axis.__alignTo.borrow().clone();
        if let Some(alignTo) = alignTo {
            axisNeedsAlign.push((axis, alignTo));
        } else {
            scaleCalcNice(axis);
        }
    }
    for (axis, alignTo) in axisNeedsAlign {
        if incapableOfAlignNeedFallback(axis, &alignTo) {
            scaleCalcNice(axis);
        } else {
            scaleCalcAlign(axis, &alignTo.scale);
        }
    }
}

fn fixAxisOnZero(axesMap: &AxesMap, otherAxisDim: &str, axis: &Axis, onZeroRecords: &mut Vec<Rc<Axis>>) {
    // TODO: onZero of multiple axes.
    axis.setAxisOnZeroOf(None);

    // onZero can not be enabled in these two situations:
    // 1. When any other axis is a category axis.
    // 2. When no axis is cross 0 point.
    let otherAxes = axesMap.of(otherAxisDim);

    let axisModel = axis.model();
    let onZero = axisModel.get(["axisLine", "onZero"]);
    let onZeroAxisIndex = axisModel.get(["axisLine", "onZeroAxisIndex"]);

    // For historical reason, ec option `axisLine.onZero: undefined` leads to "not on zero"
    // while leaving `axisLine.onZero` unspecified causes "on zero". This inconsistency goes
    // against common sense, but is preserved for backward compatibility.
    if !onZero.truthy() {
        return;
    }

    let otherAxisOnZeroOf = if !onZeroAxisIndex.is_nullish() {
        // If target axis is specified.
        let index = onZeroAxisIndex.to_number();
        otherAxes.iter().find(|other| other.index.get() as f64 == index && canOnZeroToAxis(&onZero, other))
    } else {
        // Find the first available other axis.
        otherAxes.iter().find(|other| {
            canOnZeroToAxis(&onZero, other)
                // Consider that two Y axes on one value axis,
                // if both onZero, the two Y axes overlap.
                && !onZeroRecords.iter().any(|record| Rc::ptr_eq(record, other))
        })
    };

    if let Some(otherAxisOnZeroOf) = otherAxisOnZeroOf {
        axis.setAxisOnZeroOf(Some(otherAxisOnZeroOf));
        onZeroRecords.push(otherAxisOnZeroOf.clone());
    }
}

/// CAVEAT: Must not be called before `CoordinateSystem#update` due to `__dontOnMyZero`.
fn canOnZeroToAxis(onZeroOption: &Value, axis: &Axis) -> bool {
    let kindEffective = getScaleValuePositionKind(&axis.scale, 0.0, false);

    // PENDING: Historical behavior: `onZero` on 'category' and 'time' axis are always disabled
    // even if ec option gives `onZero: true`.
    axis.type_ != "category" && axis.type_ != "time"
        // NOTE: Although the portion out of "effective" portion may also cross zero
        // (see `SCALE_EXTENT_KIND_MAPPING`), that is commonly meaningless, so we use
        // `SCALE_EXTENT_KIND_EFFECTIVE`
        && kindEffective != ScaleValuePositionKind::Outside
        // Historically, "value" axis and "log" axis has been using `onZero: true` as the default.
        // It suitable for mathematic cases, even when dataZoom exists (e.g., `clip.html`), or cases
        // need to distinguish positive and negative data. However, it probably causes odd effect if
        // a "value axis" is laid on zero of a "base axis" in bar/candlestick, where the axis line
        // would likely cross shapes when `SCALE_EXTENT_KIND_MAPPING` is applied.
        // Therefore, we preserve backward compatibility of the default `onZero: true`, but exclude
        // cases that `containShape` is applied.
        && !(onZeroOption.is("auto") && isOnAxisZeroDiscouraged(axis))
    // falsy value of `onZeroOption` has been handled in the previous logic.
}

/// \[CAVEAT] This method is called before data processing stage.
///  Do not rely on any info that is determined afterward.
///
/// @param axes in the order of axisIndex
fn prepareAlignToInCoordSysCreate(axes: &[Rc<Axis>]) {
    let mut alignTo: Option<Rc<Axis>> = None;
    let mut axisNeedsAlign: Vec<Rc<Axis>> = Vec::new();

    // Reverse order
    for axis in axes.iter().rev() {
        // NOTE: `scale.getTicks()` is not available at this moment. Check it later.
        // NOTE: `hasBreaks(scale)` is not available at this moment. Check it later.
        let model = axis.model();
        if isIntervalOrLogScale(&axis.scale) && retrieveAxisBreaksOption(&model, axis.type_, true).is_nullish() {
            // Request `alignTicks`.
            if model.get("alignTicks").truthy() && model.get("interval").is_nullish() {
                axisNeedsAlign.push(axis.clone());
            } else {
                // `alignTo` the last one that does not request `alignTicks`
                // (This rule is retained for backward compat).
                alignTo = Some(axis.clone());
            }
        }
    }
    // If all axes has set alignTicks, pick the first one as alignTo.
    // PENDING. Should we find the axis that both set interval, min, max and align to this one?
    // PENDING. Should we allow specifying alignTo via ec option?
    if let Some(alignTo) = alignTo.or_else(|| axisNeedsAlign.pop()) {
        for axis in axisNeedsAlign {
            axis.__alignTo.replace(Some(alignTo.clone()));
        }
    }
}

/// This is just a defence code. They are unlikely to be actually `true`,
/// since these cases have been addressed in `prepareAlignToInCoordSysCreate`.
///
/// Can not be called BEFORE "nice" performed.
fn incapableOfAlignNeedFallback(targetAxis: &Axis, alignTo: &Axis) -> bool {
    hasBreaks(&targetAxis.scale)
        || hasBreaks(&alignTo.scale)
        // Normally ticks length are more than 2 even when axis is blank.
        // But still guard for corner cases and possible changes.
        || alignTo.scale.getTicks(ScaleGetTicksOpt::default()).len() < 2
}

fn updateAllAxisExtentTransByGridRect(axesMap: &AxesMap, gridRect: &BoundingRect) {
    for axis in &axesMap.x {
        updateAxisExtentTransByGridRect(axis, gridRect.x, gridRect.width);
    }
    for axis in &axesMap.y {
        updateAxisExtentTransByGridRect(axis, gridRect.y, gridRect.height);
    }
}

fn updateAxisExtentTransByGridRect(axis: &Axis, gridXY: f64, gridWH: f64) {
    if axis.inverse.get() {
        axis.setExtent(gridWH, 0.0);
    } else {
        axis.setExtent(0.0, gridWH);
    }
    axis.setTransform(gridXY);
}

/// Position and size of a rect in one dimension
fn alongXY(rect: &BoundingRect, xyIdx: usize) -> [f64; 2] {
    if xyIdx == 0 { [rect.x, rect.width] } else { [rect.y, rect.height] }
}

/// How far the elements of the axes are over the outer bounds, see `layOutGridByOuterBounds`
struct Overflow<'a> {
    outerBoundsRect: &'a BoundingRect,
    /// [top, right, bottom, left]
    margin: [f64; 4],
}

impl Overflow<'_> {
    fn fillLabelNameOverflowOnOneDimension(
        &mut self,
        axes: &[Rc<Axis>],
        xyIdx: usize,
        axisBuilderSharedCtx: &AxisBuilderSharedContext,
    ) {
        for axis in axes {
            let axisModel = axis.model();
            if !shouldAxisShow(&axisModel) {
                continue;
            }
            // FIXME: zr Group.union may wrongly union (0, 0, 0, 0) and not performant.
            // unionRect.union(axis.axisBuilder.group.getBoundingRect());

            // If ussing Group.getBoundingRect to calculate shrink space, it is not strictly accurate when
            // the outermost label is ignored and the secondary label is very long and contribute to the
            // union extension:
            //      -|---|---|---|
            //         1,000,000,000
            // Therefore we calculate them one by one.
            // Also considered axis may be blank or no labels.
            let sharedRecord = axisBuilderSharedCtx.ensureRecord(&axisModel);
            let sharedRecord = sharedRecord.borrow();
            for labelInfo in sharedRecord.labelInfoList.iter().flatten() {
                let Some(info) = getLabelInfo(&labelInfo.base.label) else { continue };
                let mut proportion = axis.scale.normalize(getTickValueOutermost(&axis.scale, &info.tick));
                proportion = if xyIdx == 1 { 1.0 - proportion } else { proportion };
                // xAxis use proportion on x, yAxis use proprotion on y, otherwise not.
                self.fillMarginOnOneDimension(&labelInfo.geometry.rect, xyIdx, proportion);
                self.fillMarginOnOneDimension(&labelInfo.geometry.rect, 1 - xyIdx, f64::NAN);
            }
            if let Some(nameLayout) = &sharedRecord.nameLayout {
                let proportion = if isNameLocationCenter(&sharedRecord.nameLocation) { 0.5 } else { f64::NAN };
                self.fillMarginOnOneDimension(&nameLayout.geometry.rect, xyIdx, proportion);
                self.fillMarginOnOneDimension(&nameLayout.geometry.rect, 1 - xyIdx, f64::NAN);
            }
        }
    }

    /// @param proportion NaN mean no use proportion
    fn fillMarginOnOneDimension(&mut self, itemRect: &BoundingRect, xyIdx: usize, proportion: f64) {
        let [outerXY, outerWH] = alongXY(self.outerBoundsRect, xyIdx);
        let [itemXY, itemWH] = alongXY(itemRect, xyIdx);
        let overflow1 = applyProportion(outerXY - itemXY, 1.0 - proportion);
        let overflow2 = applyProportion((itemWH + itemXY) - (outerWH + outerXY), proportion);
        // margin is [top, right, bottom, left]
        let [minIdx, maxIdx] = if xyIdx == 0 { [3, 1] } else { [0, 2] };
        self.margin[minIdx] = mathMax(self.margin[minIdx], overflow1);
        self.margin[maxIdx] = mathMax(self.margin[maxIdx], overflow2);
    }
}

fn applyProportion(overflow: f64, proportion: f64) -> f64 {
    // proportion is not likely to near zero. If so, give up shrink
    if overflow > 0.0 && proportion > 1e-4 { overflow / proportion } else { overflow }
}

pub type LegacyLayOutGridByContainLabel = fn(axesList: &[Rc<Axis>], gridRect: &mut BoundingRect);

thread_local!(static legacyLayOutGridByContainLabel: Cell<Option<LegacyLayOutGridByContainLabel>> = const { Cell::new(None) });

pub fn registerLegacyGridContainLabelImpl(impl_: LegacyLayOutGridByContainLabel) {
    legacyLayOutGridByContainLabel.set(Some(impl_));
}

/// Return noPxChange.
fn layOutGridByOuterBounds(
    outerBoundsRect: &BoundingRect,
    outerBoundsContain: ParsedOuterBoundsContain,
    outerBoundsClamp: [f64; 2],
    gridRect: &mut BoundingRect,
    axesMap: &AxesMap,
    axisBuilderSharedCtx: &AxisBuilderSharedContext,
    refContainer: &BoundingRect,
) -> bool {
    // Assume `updateAllAxisExtentTransByGridRect` has been performed once before this call.

    // [NOTE]:
    // - The bounding rect of the axis elements might be sensitve to variations in `axis.extent` due to strategies
    //  like hideOverlap/moveOverlap. @see the comment in `LabelLayoutBase['suggestIgnore']`.
    // - The final `gridRect` might be slightly smaller than the ideally expected result if labels are giant and
    //  get hidden due to overlapping. More iterations could improve precision, but not performant. We consider
    //  the current result acceptable, since no alignment among charts can be guaranteed when using this feature.
    createOrUpdateAxesView(gridRect, axesMap, false, Some(outerBoundsContain), false, refContainer);

    let mut overflow = Overflow { outerBoundsRect, margin: [0.0; 4] };

    overflow.fillLabelNameOverflowOnOneDimension(&axesMap.x, 0, axisBuilderSharedCtx);
    overflow.fillLabelNameOverflowOnOneDimension(&axesMap.y, 1, axisBuilderSharedCtx);
    // If axis is blank, no label can be used to detect overflow.
    // gridRect itself should not overflow.
    overflow.fillMarginOnOneDimension(gridRect, 0, f64::NAN);
    overflow.fillMarginOnOneDimension(gridRect, 1, f64::NAN);

    let margin = overflow.margin;
    let noPxChange = !margin.iter().any(|item| *item > 0.0);
    expandOrShrinkRect(gridRect, margin, true, true, outerBoundsClamp);

    updateAllAxisExtentTransByGridRect(axesMap, gridRect);

    noPxChange
}

fn createAxisBiulders(
    gridRect: &BoundingRect,
    cartesians: &[Rc<Cartesian2D>],
    axesMap: &AxesMap,
    optionContainLabel: bool,
    api: &Api,
) -> Rc<AxisBuilderSharedContext> {
    let axisBuilderSharedCtx = AxisBuilderSharedContext::new(resolveAxisNameOverlapForGrid);
    for axis in axesMap.all() {
        let axisModel = axis.model();
        if shouldAxisShow(&axisModel) {
            // See `AxisBaseOptionCommon['nameMoveOverlap']`.
            let defaultNameMoveOverlap = !optionContainLabel;
            let axisBuilder = createCartesianAxisViewCommonPartBuilder(
                gridRect,
                cartesians,
                &axisModel,
                api,
                Some(&axisBuilderSharedCtx),
                Some(defaultNameMoveOverlap),
            );
            axis.axisBuilder.replace(Some(Rc::new(axisBuilder)));
        }
    }
    axisBuilderSharedCtx
}

/// Promote the axis-elements-building from "view render" stage to "coordinate system resize" stage.
/// This is aimed to resovle overlap across multiple axes, since currently it's hard to reconcile
/// multiple axes in "view render" stage.
///
/// \[CAUTION] But this promotion assumes that the subsequent "visual mapping" stage does not affect
/// this axis-elements-building; otherwise we have to refactor it again.
///
/// @param isDetermine `kind === AxisTickLabelComputingKind.determine`
fn createOrUpdateAxesView(
    gridRect: &BoundingRect,
    axesMap: &AxesMap,
    isDetermine: bool,
    outerBoundsContain: Option<ParsedOuterBoundsContain>,
    noPxChange: bool,
    refContainer: &BoundingRect,
) {
    let shown: Vec<&Rc<Axis>> = axesMap.all().filter(|axis| shouldAxisShow(&axis.model())).collect();

    for axis in &shown {
        let Some(axisBuilder) = &*axis.axisBuilder.borrow() else { continue };
        updateCartesianAxisViewCommonPartBuilder(axisBuilder, gridRect, &axis.model());
        let parts = AxisBuilderAxisPartMap {
            axisTickLabelDetermine: isDetermine,
            axisTickLabelEstimate: !isDetermine,
            ..Default::default()
        };
        axisBuilder.build(parts, AxisBuilderBuildExtraParams { noPxChange, ..Default::default() });
    }

    let nameMarginLevel = |xyIdx: usize| {
        let otherIdx = 1 - xyIdx;
        if alongXY(gridRect, otherIdx)[1] <= alongXY(refContainer, otherIdx)[1] * 0.5 {
            0
        } else if xyIdx == 1 {
            2
        } else {
            1
        }
    };

    for axis in shown {
        let Some(axisBuilder) = &*axis.axisBuilder.borrow() else { continue };
        if outerBoundsContain == Some(ParsedOuterBoundsContain::All) || isDetermine {
            // To resolve overlap, `axisName` layout depends on `axisTickLabel` layout result
            // (all of the axes of the same `grid`; consider multiple x or y axes).
            let nameMarginLevel = nameMarginLevel(if axis.dim == "x" { 0 } else { 1 });
            axisBuilder.build(
                AxisBuilderAxisPartMap { axisName: true, ..Default::default() },
                AxisBuilderBuildExtraParams { nameMarginLevel, ..Default::default() },
            );
        }
        if isDetermine {
            let parts = AxisBuilderAxisPartMap { axisLine: true, ..Default::default() };
            axisBuilder.build(parts, AxisBuilderBuildExtraParams::default());
        }
    }
}

/// @return outerBoundsRect, parsedOuterBoundsContain, outerBoundsClamp
fn prepareOuterBounds(
    gridModel: &ComponentModel,
    rawGridRect: &BoundingRect,
    refContainer: &BoundingRect,
) -> (Option<BoundingRect>, ParsedOuterBoundsContain, [f64; 2]) {
    let optionOuterBoundsMode = gridModel.getIgnoreParent("outerBoundsMode");
    let outerBoundsRect = match optionOuterBoundsMode.as_str() {
        Some("same") => Some(*rawGridRect),
        None | Some("auto") => {
            let outerBounds = gridModel.getIgnoreParent("outerBounds");
            let outerBounds: Object = outerBounds.as_object().cloned().unwrap_or_else(OUTER_BOUNDS_DEFAULT);
            Some(getLayoutRect(&outerBounds, refContainer, &Value::Undefined).rect)
        }
        Some(_) => None,
    };

    let parsedOuterBoundsContain = if gridModel.getIgnoreParent("outerBoundsContain").is("axisLabel") {
        ParsedOuterBoundsContain::AxisLabel
    } else {
        ParsedOuterBoundsContain::All
    };

    let clamp = |key: &str, default: &'static str, base: f64| {
        parsePositionSizeOption(&gridModel.getIgnoreParent(key).or(default), base, 0.0)
    };
    let outerBoundsClamp = [
        clamp("outerBoundsClampWidth", OUTER_BOUNDS_CLAMP_DEFAULT[0], rawGridRect.width),
        clamp("outerBoundsClampHeight", OUTER_BOUNDS_CLAMP_DEFAULT[1], rawGridRect.height),
    ];

    (outerBoundsRect, parsedOuterBoundsContain, outerBoundsClamp)
}

fn resolveAxisNameOverlapForGrid(
    cfg: &AxisBuilderCfgDetermined,
    ctx: &AxisBuilderSharedContext,
    axisModel: &ComponentModel,
    nameLayoutInfo: &mut LabelLayoutData,
    nameMoveDirVec: zrender::core::Point,
    thisRecord: &AxisBuilderSharedContextRecord,
) {
    let perpendicularDim = if axisModel.axis().is_some_and(|axis| axis.dim == "x") { "y" } else { "x" };

    resolveAxisNameOverlapDefault(cfg, ctx, axisModel, nameLayoutInfo, nameMoveDirVec, thisRecord);

    // If nameLocation 'center', and there are multiple axes parallel to this axis, do not adjust by
    //  other axes, because the axis name should be close to its axis line as much as possible even
    //  if overlapping; otherwise it might cause misleading.
    // If nameLocation 'center', do not adjust by perpendicular axes, since they are not likely to overlap.
    // If nameLocation 'start'/'end', move name within the same direction to escape overlap with the
    //  perpendicular axes.
    if !isNameLocationCenter(&cfg.nameLocation) {
        for perpenRecord in ctx.recordsOfDim(perpendicularDim) {
            // perpendicular axis may be no name.
            let perpenRecord = perpenRecord.borrow();
            if let Some(labelInfoList) = &perpenRecord.labelInfoList {
                moveIfOverlapByLinearLabels(labelInfoList, perpenRecord.dirVec, nameLayoutInfo, nameMoveDirVec);
            }
        }
    }
}
