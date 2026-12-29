// Ported from echarts/src/chart/parallel/ParallelView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::core::platform;
use zrender::graphic::shape::{Points, PolylineShape, RectShape, ShapeField};
use zrender::graphic::{Group, Path};
use zrender::El;

use crate::animation::basicTransition::{initProps, saveOldStyle, updateProps, AnimateOrSetPropsOption};
use crate::coord::parallel::{parallelOf, Parallel};
use crate::core::{Api, TaskProgressParams};
use crate::data::{DiffOp, SeriesData};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::model::getIncrementalId;
use crate::util::number::numericToNumber;
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::view::{View, ViewHooks};

const DEFAULT_SMOOTH: f64 = 0.3;

struct ParallelDrawSeriesScope {
    smooth: f64,
}

pub struct ParallelView {
    _dataGroup: El,

    _data: RefCell<Option<Rc<SeriesData>>>,

    _initialized: Cell<bool>,
}

impl Default for ParallelView {
    fn default() -> Self {
        ParallelView { _dataGroup: Group::new(), _data: RefCell::default(), _initialized: Cell::new(false) }
    }
}

impl ViewHooks for ParallelView {
    fn init(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        this.group.add(&self._dataGroup);
    }

    /// @override
    fn render(&self, _: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        let dataGroup = &self._dataGroup;

        // Clear previously rendered progressive elements.
        dataGroup.removeAll();

        // (Upstream throws an error if there is no coordinate system.)
        let Some(coordSys) = parallelOf(seriesModel) else { return };
        let data = seriesModel.getData();
        let oldData = self._data.borrow().clone();
        let dimensions = &coordSys.dimensions;
        let seriesScope = makeSeriesScope(seriesModel);

        let oldEl = |oldDataIndex| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldDataIndex));
        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(newDataIndex) => {
                    let line = addEl(&data, dataGroup, newDataIndex, dimensions, &coordSys);
                    updateElCommon(&line, &data, newDataIndex, &seriesScope);
                }
                DiffOp::Update(newDataIndex, oldDataIndex) => {
                    let Some(line) = oldEl(oldDataIndex) else { continue };
                    dataGroup.add(&line);

                    let points = createLinePoints(&data, newDataIndex, dimensions, &coordSys);
                    data.setItemGraphicEl(newDataIndex, Some(&line));

                    let target = obj! {
                        shape: obj! {
                            points: points.to_value()
                        }
                    };
                    updateProps(&line, &target, seriesModel, newDataIndex);

                    saveOldStyle(&line);

                    updateElCommon(&line, &data, newDataIndex, &seriesScope);
                }
                DiffOp::Remove(oldDataIndex) => {
                    if let Some(line) = oldEl(oldDataIndex) {
                        dataGroup.remove(&line);
                    }
                }
                _ => {}
            }
        }

        // First create
        if !self._initialized.replace(true) {
            // (Weak, because the group owns the clip path, which owns this callback.)
            let group = Rc::downgrade(dataGroup);
            let clipPath = createGridClipShape(
                &coordSys,
                seriesModel,
                Rc::new(move || {
                    // Callback will be invoked immediately if there is no animation
                    let group = group.clone();
                    platform::setTimeout(
                        move || {
                            if let Some(group) = group.upgrade() {
                                group.removeClipPath();
                            }
                        },
                        0.0,
                    );
                }),
            );
            dataGroup.setClipPath(&clipPath);
        }

        self._data.replace(Some(data));
    }

    fn hasIncrementalRender(&self) -> bool {
        true
    }

    fn incrementalPrepareRender(&self, _: &Rc<View>, _: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        self._initialized.set(true);
        self._data.replace(None);
        self._dataGroup.removeAll();
    }

    fn incrementalRender(
        &self, taskParams: &TaskProgressParams, _: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api,
        _: &Value,
    ) {
        let data = seriesModel.getData();
        let Some(coordSys) = parallelOf(seriesModel) else { return };
        let seriesScope = makeSeriesScope(seriesModel);

        // (Upstream collects the lines in `_progressiveEls`, which nobody reads.)
        for dataIndex in taskParams.start..taskParams.end {
            let line = addEl(&data, &self._dataGroup, dataIndex, &coordSys.dimensions, &coordSys);
            line.incremental.set(getIncrementalId(seriesModel, None));
            updateElCommon(&line, &data, dataIndex, &seriesScope);
        }
    }

    fn remove(&self, _: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        self._dataGroup.removeAll();
        self._data.replace(None);
    }
}

fn createGridClipShape(coordSys: &Parallel, seriesModel: &Rc<SeriesModel>, cb: Rc<dyn Fn()>) -> El {
    let parallelModel = coordSys.getModel();
    let rect = coordSys.getRect();
    let mut shape = RectShape { x: rect.x, y: rect.y, width: rect.width, height: rect.height, ..Default::default() };

    if parallelModel.get("layout").is("horizontal") {
        shape.width = 0.0;
    } else {
        shape.height = 0.0;
    }
    let rectEl = Path::new(shape);
    let target = obj! {
        shape: obj! {
            width: rect.width,
            height: rect.height
        }
    };
    initProps(&rectEl, &target, seriesModel, AnimateOrSetPropsOption { cb: Some(cb), ..Default::default() });
    rectEl
}

fn createLinePoints(data: &SeriesData, dataIndex: usize, dimensions: &[Str], coordSys: &Parallel) -> Points {
    let mut points = Vec::new();
    for dimName in dimensions {
        let dataDim = data.mapDimension(dimName).unwrap_or_default();
        let value = data.getValues(&[dataDim], dataIndex).remove(0);
        if !isEmptyValue(&value, coordSys.axis(dimName).map_or("value", |axis| axis.type_)) {
            points.push(coordSys.valueToPoint(value, dimName));
        }
    }
    Rc::new(points)
}

fn addEl(data: &SeriesData, dataGroup: &El, dataIndex: usize, dimensions: &[Str], coordSys: &Parallel) -> El {
    let points = createLinePoints(data, dataIndex, dimensions, coordSys);
    let line = Path::new(PolylineShape { points: Some(points), ..Default::default() });
    // silent: true,
    line.z2.set(10.0);
    dataGroup.add(&line);
    data.setItemGraphicEl(dataIndex, Some(&line));
    line
}

fn makeSeriesScope(seriesModel: &SeriesModel) -> ParallelDrawSeriesScope {
    let smooth = seriesModel.getIgnoreParent("smooth");
    let smooth = if smooth == Value::Bool(true) { DEFAULT_SMOOTH } else { numericToNumber(&smooth) };

    ParallelDrawSeriesScope { smooth: if smooth.is_nan() { 0.0 } else { smooth } }
}

fn updateElCommon(el: &El, data: &SeriesData, dataIndex: usize, seriesScope: &ParallelDrawSeriesScope) {
    let mut style = data.getItemVisual(dataIndex, "style").as_object().cloned().unwrap_or_default();
    style.set("fill", Value::Null);
    el.useStyle(style);
    el.setShape(&obj! { smooth: seriesScope.smooth });

    let itemModel = data.getItemModel(dataIndex);
    let emphasisModel = itemModel.getModel("emphasis");
    setStatesStylesFromModel(el, &itemModel, "lineStyle", None);

    toggleHoverEmphasis(
        el,
        &emphasisModel.get("focus"),
        &emphasisModel.get("blurScope"),
        emphasisModel.get("disabled").truthy(),
    );
}

// FIXME put in common util?
fn isEmptyValue(val: &Value, axisType: &str) -> bool {
    if axisType == "category" {
        val.is_nullish()
    } else {
        val.is_nullish() || val.to_number().is_nan() // axisType === 'value'
    }
}
