// Ported from echarts/src/coord/parallel/Parallel.ts and ParallelAxis.ts — keep in sync with upstream
//! Parallel Coordinates
//! <https://en.wikipedia.org/wiki/Parallel_coordinates>

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};
use zrender::core::jsMath;
use zrender::core::matrix::{self, MatrixArray};
use zrender::core::BoundingRect;

use super::{getActiveState, getDimensions, getParallelAxisIndex, ParallelActiveState, COORD_SYS_TYPE_PARALLEL};
use crate::component::helper::sliderMove::{sliderMove, SliderHandleIndex};
use crate::coord::axisHelper::{createScaleByModel, determineAxisType, isAxisOnBand};
use crate::coord::axisNiceTicks::scaleCalcNice;
use crate::coord::scaleRawExtentInfo::{scaleRawExtentInfoCreate, AxisExtentInfoBuildFrom};
use crate::coord::{downcast, Axis, AxisPosition, CoordinateSystem, CoordinateSystemMaster};
use crate::core::Api;
use crate::data::SeriesData;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::graphic::applyTransform;
use crate::util::layout::{getLayoutRect, getRefContainer};
use crate::util::number::round;

#[derive(Debug, Clone, Copy)]
struct ParallelCoordinateSystemLayoutInfo {
    isHorizontal: bool,
    pixelDimIndex: usize,
    layoutBase: f64,
    layoutLength: f64,
    axisBase: f64,
    axisLength: f64,
    axisExpandable: bool,
    axisExpandWidth: f64,
    axisCollapseWidth: f64,
    axisExpandWindow: [f64; 2],
    axisCount: usize,
    winInnerIndices: [f64; 2],
    axisExpandWindow0Pos: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct ParallelAxisLayoutInfo {
    pub position: [f64; 2],
    pub rotation: f64,
    pub transform: MatrixArray,
    pub axisNameAvailableWidth: f64,
    pub axisLabelShow: bool,
    pub nameTruncateMaxWidth: Option<f64>,
    pub tickDirection: f64,
    pub labelDirection: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlidedAxisExpandBehavior {
    None,
    Slide,
    Jump,
}

#[derive(Debug, Clone, Copy)]
pub struct SlidedAxisExpandWindow {
    pub axisExpandWindow: [f64; 2],
    pub behavior: SlidedAxisExpandBehavior,
}

pub struct Parallel {
    /// key: dimension
    _axesMap: HashMap<Str, Rc<Axis>>,

    /// key: dimension
    /// value: {position: [], rotation, }
    _axesLayout: RefCell<HashMap<Str, ParallelAxisLayoutInfo>>,

    /// Always follow axis order.
    pub dimensions: Vec<Str>,

    _rect: Cell<BoundingRect>,

    _model: Weak<ComponentModel>,
}

/// The coordinate system of a parallel component, one of its axes or a series on it
pub fn parallelOf(model: &ComponentModel) -> Option<Rc<Parallel>> {
    downcast(model.coordinateSystem()?)
}

impl Parallel {
    pub fn new(parallelModel: &Rc<ComponentModel>, ecModel: &GlobalModel) -> Rc<Parallel> {
        let mut dimensions = getDimensions(parallelModel);
        let parallelAxisIndex = getParallelAxisIndex(parallelModel);
        let mut axesMap = HashMap::new();
        let mut axisModels = Vec::new();

        for (dim, axisIndex) in dimensions.iter().zip(parallelAxisIndex) {
            // (Without an axis that has been removed. Upstream throws.)
            let Some(axisModel) = ecModel.getComponent("parallelAxis", Some(axisIndex)) else { continue };

            let axisType = determineAxisType(&axisModel);
            // upstream: `ParallelAxis['isHorizontal']`
            let position =
                if parallelModel.get("layout").is("horizontal") { AxisPosition::Left } else { AxisPosition::Bottom };
            let scale = createScaleByModel(&axisModel, axisType, false);
            let axis = Rc::new(Axis::new2D(dim.clone(), scale, [0.0, 0.0], axisType, position));
            // upstream: `ParallelAxis['axisIndex']`
            axis.index.set(axisIndex);

            axis.onBand.set(isAxisOnBand(&axis.scale, &axisModel));
            axis.inverse.set(axisModel.get("inverse").truthy());

            // Injection
            axisModel.setAxis(&axis);
            axis.setModel(&axisModel);

            axesMap.insert(dim.clone(), axis);
            axisModels.push(axisModel);
        }
        dimensions.retain(|dim| axesMap.contains_key(dim));

        let parallel = Rc::new(Parallel {
            _axesMap: axesMap,
            _axesLayout: RefCell::default(),
            dimensions,
            _rect: Cell::default(),
            _model: Rc::downgrade(parallelModel),
        });
        for axisModel in axisModels {
            axisModel.series.coordinateSystem.replace(Some(parallel.clone()));
        }
        parallel
    }

    pub fn getModel(&self) -> Rc<ComponentModel> {
        self._model.upgrade().expect("the model lives as long as its coordinate system")
    }

    /// Resize the parallel coordinate system.
    pub fn resize(&self, parallelModel: &ComponentModel, api: &Api) {
        let refContainer = getRefContainer(parallelModel, api);
        let rect = getLayoutRect(&parallelModel.getBoxLayoutParams(), &refContainer, &Value::Undefined);
        self._rect.set(rect.rect);

        self._layoutAxes();
    }

    pub fn getRect(&self) -> BoundingRect {
        self._rect.get()
    }

    fn _makeLayoutInfo(&self) -> ParallelCoordinateSystemLayoutInfo {
        let parallelModel = self.getModel();
        let rect = self._rect.get();
        let xy = [rect.x, rect.y];
        let wh = [rect.width, rect.height];
        let isHorizontal = parallelModel.get("layout").is("horizontal");
        let pixelDimIndex = if isHorizontal { 0 } else { 1 };
        let layoutLength = wh[pixelDimIndex];
        let layoutExtent = [0.0, layoutLength];
        let axisCount = self.dimensions.len();

        let axisExpandWidth = restrict(parallelModel.get("axisExpandWidth").to_number(), layoutExtent);
        let axisExpandCount =
            restrict(parallelModel.get("axisExpandCount").or_falsy(0.0).to_number(), [0.0, axisCount as f64]);
        let axisExpandable = parallelModel.get("axisExpandable").truthy()
            && axisCount > 3
            && axisCount as f64 > axisExpandCount
            && axisExpandCount > 1.0
            && axisExpandWidth > 0.0
            && layoutLength > 0.0;

        // `axisExpandWindow` is According to the coordinates of [0, axisExpandLength],
        // for sake of consider the case that axisCollapseWidth is 0 (when screen is narrow),
        // where collapsed axes should be overlapped.
        let axisExpandWindowOption = parallelModel.get("axisExpandWindow");
        let winSize;
        let axisExpandWindow;
        if !axisExpandWindowOption.truthy() {
            winSize = restrict(axisExpandWidth * (axisExpandCount - 1.0), layoutExtent);
            let axisExpandCenter =
                parallelModel.get("axisExpandCenter").or_falsy((axisCount as f64 / 2.0).floor()).to_number();
            let start = axisExpandWidth * axisExpandCenter - winSize / 2.0;
            axisExpandWindow = [start, start + winSize];
        } else {
            let [start, end] = [0, 1].map(|i| axisExpandWindowOption.at(i).to_number());
            winSize = restrict(end - start, layoutExtent);
            axisExpandWindow = [start, start + winSize];
            // It also changes the option, as upstream does.
            if axisExpandWindow[1] != end {
                let axisExpandWindow = axisExpandWindow.map(Value::from).to_vec();
                parallelModel.updateOption(|option| option.set("axisExpandWindow", axisExpandWindow));
            }
        }

        let mut axisCollapseWidth = (layoutLength - winSize) / (axisCount as f64 - axisExpandCount);
        // Avoid axisCollapseWidth is too small.
        if axisCollapseWidth < 3.0 {
            axisCollapseWidth = 0.0;
        }

        // Find the first and last indices > ewin[0] and < ewin[1].
        let winInnerIndices = [
            round(axisExpandWindow[0] / axisExpandWidth, 1.0).floor() + 1.0,
            round(axisExpandWindow[1] / axisExpandWidth, 1.0).ceil() - 1.0,
        ];

        // Pos in ec coordinates.
        let axisExpandWindow0Pos = axisCollapseWidth / axisExpandWidth * axisExpandWindow[0];

        ParallelCoordinateSystemLayoutInfo {
            isHorizontal,
            pixelDimIndex,
            layoutBase: xy[pixelDimIndex],
            layoutLength,
            axisBase: xy[1 - pixelDimIndex],
            axisLength: wh[1 - pixelDimIndex],
            axisExpandable,
            axisExpandWidth,
            axisCollapseWidth,
            axisExpandWindow,
            axisCount,
            winInnerIndices,
            axisExpandWindow0Pos,
        }
    }

    fn _layoutAxes(&self) {
        let rect = self._rect.get();
        let layoutInfo = self._makeLayoutInfo();

        for axis in self._axesMap.values() {
            let axisExtent = [0.0, layoutInfo.axisLength];
            let idx = if axis.inverse.get() { 1 } else { 0 };
            axis.setExtent(axisExtent[idx], axisExtent[1 - idx]);
        }

        for (idx, dim) in self.dimensions.iter().enumerate() {
            let layoutAxis = if layoutInfo.axisExpandable { layoutAxisWithExpand } else { layoutAxisWithoutExpand };
            let posInfo = layoutAxis(idx, &layoutInfo);

            let position = if layoutInfo.isHorizontal {
                [posInfo.position, layoutInfo.axisLength]
            } else {
                [0.0, posInfo.position]
            };
            let rotation = if layoutInfo.isHorizontal { PI / 2.0 } else { 0.0 };

            let position = [position[0] + rect.x, position[1] + rect.y];

            let transform = matrix::create();
            let transform = matrix::rotate(&transform, rotation, [0.0, 0.0]);
            let transform = matrix::translate(&transform, position);

            // TODO
            // tick layout info

            // TODO
            // update dimensions info based on axis order.

            self._axesLayout.borrow_mut().insert(
                dim.clone(),
                ParallelAxisLayoutInfo {
                    position,
                    rotation,
                    transform,
                    axisNameAvailableWidth: posInfo.axisNameAvailableWidth,
                    axisLabelShow: posInfo.axisLabelShow,
                    nameTruncateMaxWidth: posInfo.nameTruncateMaxWidth,
                    tickDirection: 1.0,
                    labelDirection: 1.0,
                },
            );
        }
    }

    /// Get axis by dim.
    ///
    /// upstream: `getAxis`
    pub fn axis(&self, dim: &str) -> Option<Rc<Axis>> {
        self._axesMap.get(dim).cloned()
    }

    /// Convert a dim value of a single item of series data to Point.
    ///
    /// (The method `dataToPoint` of `CoordinateSystem` has other parameters.)
    pub fn valueToPoint(&self, value: impl Into<Value>, dim: &str) -> [f64; 2] {
        self.axisCoordToPoint(self._axesMap[dim].dataToCoord(value, false), dim)
    }

    /// Travel data for one time, get activeState of each data item.
    /// @param start the start dataIndex that travel from.
    /// @param end the next dataIndex of the last dataIndex will be travel.
    pub fn eachActiveState(
        &self, data: &SeriesData, mut callback: impl FnMut(ParallelActiveState, usize), start: Option<usize>,
        end: Option<usize>,
    ) {
        let start = start.unwrap_or(0);
        let end = end.unwrap_or_else(|| data.count());

        let dimensions = &self.dimensions;
        let dataDimensions: Vec<Str> =
            dimensions.iter().map(|axisDim| data.mapDimension(axisDim).unwrap_or_default()).collect();
        let axisModels: Vec<_> = dimensions.iter().map(|axisDim| self._axesMap[axisDim].model()).collect();

        let hasActiveSet = self.hasAxisBrushed();

        for dataIndex in start..end {
            let mut activeState;

            if !hasActiveSet {
                activeState = ParallelActiveState::Normal;
            } else {
                activeState = ParallelActiveState::Active;
                let values = data.getValues(&dataDimensions, dataIndex);
                for (axisModel, value) in axisModels.iter().zip(&values) {
                    let state = getActiveState(axisModel, value);

                    if state == ParallelActiveState::Inactive {
                        activeState = ParallelActiveState::Inactive;
                        break;
                    }
                }
            }

            callback(activeState, dataIndex);
        }
    }

    /// Whether has any activeSet.
    pub fn hasAxisBrushed(&self) -> bool {
        self.dimensions
            .iter()
            .any(|dim| getActiveState(&self._axesMap[dim].model(), &Value::Undefined) != ParallelActiveState::Normal)
    }

    /// Convert coords of each axis to Point.
    ///  Return point. For example: [10, 20]
    pub fn axisCoordToPoint(&self, coord: f64, dim: &str) -> [f64; 2] {
        applyTransform([coord, 0.0], &self._axesLayout.borrow()[dim].transform, false)
    }

    /// Get axis layout.
    pub fn getAxisLayout(&self, dim: &str) -> ParallelAxisLayoutInfo {
        self._axesLayout.borrow()[dim]
    }

    pub fn getSlidedAxisExpandWindow(&self, point: [f64; 2]) -> SlidedAxisExpandWindow {
        let layoutInfo = self._makeLayoutInfo();
        let pixelDimIndex = layoutInfo.pixelDimIndex;
        let mut axisExpandWindow = layoutInfo.axisExpandWindow;
        let winSize = axisExpandWindow[1] - axisExpandWindow[0];
        let extent = [0.0, layoutInfo.axisExpandWidth * (layoutInfo.axisCount as f64 - 1.0)];

        // Out of the area of coordinate system.
        if !CoordinateSystem::containPoint(self, point) {
            return SlidedAxisExpandWindow { behavior: SlidedAxisExpandBehavior::None, axisExpandWindow };
        }

        // Convert the point from global to expand coordinates.
        let pointCoord = point[pixelDimIndex] - layoutInfo.layoutBase - layoutInfo.axisExpandWindow0Pos;

        // For dragging operation convenience, the window should not be
        // slided when mouse is the center area of the window.
        let mut delta;
        let mut behavior = SlidedAxisExpandBehavior::Slide;
        let axisCollapseWidth = layoutInfo.axisCollapseWidth;
        let triggerArea = self.getModel().get("axisExpandSlideTriggerArea");
        // But consider touch device, jump is necessary.
        let useJump = !triggerArea.at(0).is_nullish();
        let triggerArea = [0, 1, 2].map(|i| triggerArea.at(i).to_number());

        if axisCollapseWidth != 0.0 && !axisCollapseWidth.is_nan() {
            if useJump && pointCoord < winSize * triggerArea[0] {
                behavior = SlidedAxisExpandBehavior::Jump;
                delta = pointCoord - winSize * triggerArea[2];
            } else if useJump && pointCoord > winSize * (1.0 - triggerArea[0]) {
                behavior = SlidedAxisExpandBehavior::Jump;
                delta = pointCoord - winSize * (1.0 - triggerArea[2]);
            } else {
                delta = pointCoord - winSize * triggerArea[1];
                if delta >= 0.0 {
                    delta = pointCoord - winSize * (1.0 - triggerArea[1]);
                    if delta <= 0.0 {
                        delta = 0.0;
                    }
                }
            }
            delta *= layoutInfo.axisExpandWidth / axisCollapseWidth;
            if delta != 0.0 && !delta.is_nan() {
                sliderMove(delta, &mut axisExpandWindow, extent, SliderHandleIndex::All, None, None);
            } else {
                // Avoid nonsense triger on mousemove.
                behavior = SlidedAxisExpandBehavior::None;
            }
        }
        // When screen is too narrow, make it visible and slidable, although it is hard to interact.
        else {
            let winSize2 = axisExpandWindow[1] - axisExpandWindow[0];
            let pos = extent[1] * pointCoord / winSize2;
            axisExpandWindow[0] = jsMath::max(0.0, pos - winSize2 / 2.0);
            axisExpandWindow[1] = jsMath::min(extent[1], axisExpandWindow[0] + winSize2);
            axisExpandWindow[0] = axisExpandWindow[1] - winSize2;
        }

        SlidedAxisExpandWindow { axisExpandWindow, behavior }
    }

    // TODO
    // convertToPixel
    // convertFromPixel
    // Note:
    // (1) Consider Parallel, the return type of `convertToPixel` could be number[][] (Point[]).
    // (2) In parallel coord sys, how to make `convertFromPixel` make sense?
    // Perhaps convert a point based on "a rensent most axis" is more meaningful rather than based on all axes?
}

impl CoordinateSystem for Parallel {
    fn type_(&self) -> &'static str {
        COORD_SYS_TYPE_PARALLEL
    }

    fn dimensions(&self) -> Vec<Str> {
        self.dimensions.clone()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self._model.upgrade()
    }

    /// Of no use without a dimension, see `valueToPoint`
    fn dataToPoint(&self, _data: &[Value], _clamp: bool) -> [f64; 2] {
        [f64::NAN; 2]
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        let layoutInfo = self._makeLayoutInfo();
        let axisBase = layoutInfo.axisBase;
        let layoutBase = layoutInfo.layoutBase;
        let pixelDimIndex = layoutInfo.pixelDimIndex;
        let pAxis = point[1 - pixelDimIndex];
        let pLayout = point[pixelDimIndex];

        pAxis >= axisBase
            && pAxis <= axisBase + layoutInfo.axisLength
            && pLayout >= layoutBase
            && pLayout <= layoutBase + layoutInfo.layoutLength
    }

    fn getAxis(&self, dim: &str) -> Option<Rc<Axis>> {
        self.axis(dim)
    }
}

impl CoordinateSystemMaster for Parallel {
    fn dimensions(&self) -> Vec<Str> {
        self.dimensions.clone()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self._model.upgrade()
    }

    /// Update axis scale after data processed
    fn update(&self, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        for dim in &self.dimensions {
            let axis = &self._axesMap[dim];
            scaleRawExtentInfoCreate(axis, AxisExtentInfoBuildFrom::CoordSysUpdate);
            scaleCalcNice(axis);
        }
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        CoordinateSystem::containPoint(self, point)
    }

    fn getRect(&self) -> Option<BoundingRect> {
        Some(self._rect.get())
    }
}

fn restrict(len: f64, extent: [f64; 2]) -> f64 {
    jsMath::min(jsMath::max(len, extent[0]), extent[1])
}

struct ParallelAxisLayoutPositionInfo {
    position: f64,
    axisNameAvailableWidth: f64,
    axisLabelShow: bool,
    nameTruncateMaxWidth: Option<f64>,
}

fn layoutAxisWithoutExpand(
    axisIndex: usize, layoutInfo: &ParallelCoordinateSystemLayoutInfo,
) -> ParallelAxisLayoutPositionInfo {
    let step = layoutInfo.layoutLength / (layoutInfo.axisCount as f64 - 1.0);
    ParallelAxisLayoutPositionInfo {
        position: step * axisIndex as f64,
        axisNameAvailableWidth: step,
        axisLabelShow: true,
        nameTruncateMaxWidth: None,
    }
}

fn layoutAxisWithExpand(
    axisIndex: usize, layoutInfo: &ParallelCoordinateSystemLayoutInfo,
) -> ParallelAxisLayoutPositionInfo {
    let axisIndex = axisIndex as f64;
    let layoutLength = layoutInfo.layoutLength;
    let axisExpandWidth = layoutInfo.axisExpandWidth;
    let axisCount = layoutInfo.axisCount as f64;
    let axisCollapseWidth = layoutInfo.axisCollapseWidth;
    let winInnerIndices = layoutInfo.winInnerIndices;

    let position;
    let mut axisNameAvailableWidth = axisCollapseWidth;
    let mut axisLabelShow = false;
    let mut nameTruncateMaxWidth = None;

    if axisIndex < winInnerIndices[0] {
        position = axisIndex * axisCollapseWidth;
        nameTruncateMaxWidth = Some(axisCollapseWidth);
    } else if axisIndex <= winInnerIndices[1] {
        position =
            layoutInfo.axisExpandWindow0Pos + axisIndex * axisExpandWidth - layoutInfo.axisExpandWindow[0];
        axisNameAvailableWidth = axisExpandWidth;
        axisLabelShow = true;
    } else {
        position = layoutLength - (axisCount - 1.0 - axisIndex) * axisCollapseWidth;
        nameTruncateMaxWidth = Some(axisCollapseWidth);
    }

    ParallelAxisLayoutPositionInfo { position, axisNameAvailableWidth, axisLabelShow, nameTruncateMaxWidth }
}
