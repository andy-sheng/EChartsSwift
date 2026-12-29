// Ported from echarts/src/model/Series.ts — keep in sync with upstream
//! A series is a `ComponentModel`, whose members that only series have are in `SeriesState`.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{Object, Str, Value};
use zrender::core::platform;

use super::mixin::{PaletteScope, StyleMapper};
use super::{hasClass, ComponentModel, GlobalModel, SeriesModel};
use crate::coord::{Axis, CoordinateSystem};
use crate::core::{createTask, Pipeline, Task, TaskContext, TaskDefineParam, TaskProgressParams, TaskResetCallbackReturn};
use crate::data::helper::sourceManager::SourceManager;
use crate::data::{SeriesData, Source};
use crate::util::layout::mergeLayoutParam;
use crate::util::model::{defaultEmphasis, isNameSpecified};
use crate::util::types::DimensionLoose;
use crate::visual::LegendVisualProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawType {
    #[default]
    Fill,
    Stroke,
}

impl DrawType {
    pub fn as_str(self) -> &'static str {
        match self {
            DrawType::Fill => "fill",
            DrawType::Stroke => "stroke",
        }
    }
}

/// Props to tell visual/style.ts about how to do visual encoding.
#[derive(Clone, Copy)]
pub struct SeriesProps {
    // Access path of style for visual
    pub visualStyleAccessPath: &'static str,
    // Which property is treated as main color. Which can get from the palette.
    pub visualDrawType: DrawType,
    // Style mapping rules.
    pub visualStyleMapper: Option<StyleMapper>,
    // If ignore style on data. It's only for global visual/style.ts
    // Enabled when series it self will handle it.
    pub ignoreStyleOnData: bool,
    // If do symbol visual encoding
    pub hasSymbolVisual: bool,
    // Default symbol type.
    pub defaultSymbol: &'static str,
    pub preventUsingHoverLayer: bool,
}

impl Default for SeriesProps {
    fn default() -> Self {
        SeriesProps {
            // Make sure the values can be accessed!
            visualStyleAccessPath: "itemStyle",
            visualDrawType: DrawType::Fill,
            visualStyleMapper: None,
            ignoreStyleOnData: false,
            hasSymbolVisual: false,
            defaultSymbol: "circle",
            preventUsingHoverLayer: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PipelineContext {
    pub progressiveRender: bool,
    pub large: bool,
    pub modDataCount: Option<usize>,
}

#[derive(Default)]
pub struct SeriesState {
    // Will be injected.
    // @see `injectCoordinateSystem`
    pub coordinateSystem: RefCell<Option<Rc<dyn CoordinateSystem>>>,

    // Injected outside
    // CAUTION: Can read from it; but never write to it!
    pub pipelineContext: Cell<PipelineContext>,

    // legend visual provider to the legend component
    pub legendVisualProvider: RefCell<Option<Rc<LegendVisualProvider>>>,

    // Symbol provide to legend.
    pub legendIcon: RefCell<Value>,

    // It will be set temporary when cross series transition setting is from setOption.
    // TODO if deprecate further?
    pub __universalTransitionEnabled: Cell<bool>,

    /// key -> raw index, or -1
    _selectedDataIndicesMap: RefCell<Object>,

    // @readonly
    dataTask: OnceCell<Rc<Task>>,
    /// upstream: `scheduler.getPipeline(series.uid)`
    pub pipeline: RefCell<Weak<Pipeline>>,

    // upstream: `inner(series)`
    data: RefCell<Option<Rc<SeriesData>>>,
    dataBeforeProcessed: RefCell<Option<Rc<SeriesData>>>,
}

impl SeriesState {
    pub fn dataTask(&self) -> &Rc<Task> {
        self.dataTask.get().expect("a series has a data task")
    }
}

fn getSelectionKey(data: &SeriesData, dataIndex: usize) -> Str {
    match data.getName(dataIndex) {
        name if !name.is_empty() => name,
        _ => data.getId(dataIndex),
    }
}

impl ComponentModel {
    pub fn seriesIndex(&self) -> usize {
        self.componentIndex
    }

    pub(super) fn seriesInit(self: &Rc<Self>, ecModel: &Rc<GlobalModel>) {
        let dataTask = createTask(TaskDefineParam {
            count: Some(Box::new(dataTaskCount)),
            reset: Some(Box::new(dataTaskReset)),
            ..Default::default()
        });
        dataTask.context.replace(TaskContext { model: Rc::downgrade(self), ..Default::default() });
        let _ = self.series.dataTask.set(dataTask);

        self.hooks.mergeDefaultAndTheme(self, ecModel);

        let sourceManager = self.sourceManager.get_or_init(|| Rc::new(SourceManager::new(self)));
        sourceManager.prepareSource();

        // Theoretically, it is unreasonable to call `seriesModel.getData()` in the model
        // init or merge stage, because the data can be restored. So we do not `restoreData`
        // and `setData` here, which forbids calling `seriesModel.getData()` in this stage.
        // Call `seriesModel.getRawData()` instead.
        self._initData(ecModel);
    }

    fn _initData(self: &Rc<Self>, ecModel: &Rc<GlobalModel>) {
        let data = self.hooks.getInitialData(self, ecModel).unwrap_or_else(|| {
            let data = SeriesData::fromDimensions(Vec::new(), Rc::downgrade(self));
            data.initData(&Value::Undefined, Vec::new(), None);
            Rc::new(data)
        });
        wrapData(&data, self);
        let dataTask = self.series.dataTask();
        dataTask.dirty();
        dataTask.context.borrow_mut().data = Some(data.clone());

        self.series.dataBeforeProcessed.replace(Some(data.clone()));
        autoSeriesName(self);
        self._initSelectedMapFromData(&data);
    }

    /// Util for merge default and theme to option
    pub(super) fn seriesMergeDefaultAndTheme(self: &Rc<Self>, ecModel: &GlobalModel) {
        // Backward compat: using subType on theme.
        // But if name duplicate between series subType
        // (for example: parallel) add component mainType,
        // add suffix 'Series'.
        // (Upstream computes that name, but does not use it.)
        debug_assert!(hasClass("series"));
        self.baseMergeDefaultAndTheme(ecModel.getTheme().get([&*self.subType]), |option| {
            // Default label emphasis `show`
            defaultEmphasis(option, "label", &["show"]);
            fillDataTextStyle(option.get_mut("data"));
        });
    }

    pub(super) fn seriesMergeOption(self: &Rc<Self>, newSeriesOption: &Value, ecModel: &Rc<GlobalModel>) {
        self.model.mergeOption(newSeriesOption);
        self.updateOption(|option| {
            fillDataTextStyle(option.get_mut("data"));
            // (Upstream passes the merged option as the new one, too.)
            if let Some(layoutMode) = self.class.layoutMode {
                let newSeriesOption = option.clone();
                mergeLayoutParam(option, &newSeriesOption, layoutMode);
            }
        });

        let sourceManager = self.sourceManager.get_or_init(|| Rc::new(SourceManager::new(self)));
        sourceManager.dirty();
        sourceManager.prepareSource();

        self._initData(ecModel);
    }

    pub fn appendData(self: &Rc<Self>, data: &Value) {
        self.hooks.appendData(self, data);
    }

    /// Append data to list
    pub fn superAppendData(self: &Rc<Self>, data: &Value) {
        // FIXME ???
        // (1) If data from dataset, forbidden append.
        // (2) support append data of dataset.
        let rawData = self.getRawData();
        changeSharedSourceData(self, &rawData, || rawData.appendData(data));
    }

    /// Consider some method like `filter`, `map` need make new data,
    /// We should make sure that `seriesModel.getData()` get correct
    /// data in the stream procedure. So we fetch data from upstream
    /// each time `task.perform` called.
    ///
    /// (Before the first update there is only the raw data.)
    pub fn getData(&self) -> Rc<SeriesData> {
        let data = match getCurrentTask(self) {
            Some(task) => task.data(),
            // When series is not alive (that may happen when click toolbox
            // restore or setOption with not merge mode), series data may
            // be still need to judge animation or something when graphic
            // elements want to know whether fade out.
            None => self.series.data.borrow().clone(),
        };
        data.unwrap_or_else(|| self.getRawData())
    }

    /// upstream: `getData(dataType)`
    pub fn getDataOf(&self, dataType: Option<&str>) -> Rc<SeriesData> {
        let data = self.getData();
        if dataType.is_none() || !data.isLinked() {
            return data;
        }
        data.getLinkedData(dataType).unwrap_or_else(|| {
            // Upstream returns nothing, and most of its callers fail with that.
            platform::log(&format!("Unknown dataType {}", dataType.unwrap_or_default()));
            let empty = SeriesData::fromDimensions(Vec::new(), data.hostModel.clone());
            empty.initData(&Value::from(Vec::<Value>::new()), Vec::new(), None);
            Rc::new(empty)
        })
    }

    /// Get all the data of the series: `[(dataType, data)]` of a linked series (graph: node and edge), or just
    /// the main data.
    pub fn getAllData(&self) -> Vec<(Option<Str>, Rc<SeriesData>)> {
        let mainData = self.getData();
        if mainData.isLinked() {
            mainData.getLinkedDataAll().into_iter().map(|(dataType, data)| (Some(dataType), data)).collect()
        } else {
            vec![(None, mainData)]
        }
    }

    pub fn setData(&self, data: Rc<SeriesData>) {
        if let Some(task) = getCurrentTask(self) {
            let isDataTask = self.series.dataTask.get().is_some_and(|dataTask| Rc::ptr_eq(dataTask, &task));
            let mut context = task.context.borrow_mut();
            // Consider case: filter, data sample.
            context.outputData = Some(data.clone());
            // Caution: setData should update context.data,
            // Because getData may be called multiply in a
            // single stage and expect to get the data just
            // set. (For example, AxisProxy, x y both call
            // getData and setDate sequentially).
            // So the context.data should be fetched from
            // upstream each time when a stage starts to be
            // performed.
            if !isDataTask {
                context.data = Some(data.clone());
            }
        }
        self.series.data.replace(Some(data));
    }

    /// The data of a component that is not a series (markers)
    pub fn hasData(&self) -> bool {
        self.series.data.borrow().is_some() || self.series.dataBeforeProcessed.borrow().is_some()
    }

    pub fn getEncode(&self) -> Option<Object> {
        self.getIgnoreParent("encode").as_object().cloned()
    }

    pub fn getSourceManager(&self) -> Rc<SourceManager> {
        self.sourceManager.get().expect("a series and a dataset have a source manager").clone()
    }

    pub fn getSource(&self) -> Rc<Source> {
        self.getSourceManager().getSource(0).expect("the source has been prepared")
    }

    /// Get data before processed
    pub fn getRawData(&self) -> Rc<SeriesData> {
        self.series.dataBeforeProcessed.borrow().clone().expect("the series has been initialized")
    }

    pub fn isColorBySeries(&self) -> bool {
        let colorBy = self.get("colorBy");
        !colorBy.truthy() || colorBy.is("series")
    }

    pub fn coordinateSystem(&self) -> Option<Rc<dyn CoordinateSystem>> {
        self.series.coordinateSystem.borrow().clone()
    }

    /// Get base axis if has coordinate system and has axis.
    /// By default use coordSys.getBaseAxis();
    /// Can be overridden for some chart.
    pub fn getBaseAxis(&self) -> Option<Rc<Axis>> {
        self.hooks.getBaseAxis(self)
    }

    pub fn superGetBaseAxis(&self) -> Option<Rc<Axis>> {
        self.coordinateSystem()?.getBaseAxis()
    }

    /// Retrieve the index of nearest value in the view coordinate.
    /// Data position is compared with each axis's dataToCoord.
    ///
    /// @param axisDim axis dimension
    /// @param dim data dimension
    /// @param value
    /// @param maxDistance `INFINITY` by default: The maximum distance in view coordinate space
    /// @return If and only if multiple indices has
    ///         the same value, they are put to the result.
    pub fn indicesOfNearest(&self, axisDim: &str, dim: impl Into<DimensionLoose>, value: f64, maxDistance: Option<f64>) -> Vec<usize> {
        let data = self.getData();
        let coordSys = self.coordinateSystem();
        let Some(axis) = coordSys.and_then(|coordSys| coordSys.getAxis(axisDim)) else {
            return Vec::new();
        };
        let targetCoord = axis.dataToCoord(value, false);

        let maxDistance = maxDistance.unwrap_or(f64::INFINITY);

        let mut nearestIndices: Vec<usize> = Vec::new();
        let mut minDist = f64::INFINITY;
        let mut minDiff = -1.0;

        // Performance-sensitive on large data (triggered by `tooltip`/`axisPointer` frequently).
        let Some(dimIdx) = data.getDimensionIndex(dim) else { return Vec::new() };
        let store = data.getStore();
        for idx in 0..store.count() {
            let dimValue = store.get(dimIdx, idx);
            let dataCoord = axis.dataToCoord(dimValue, false);
            let diff = targetCoord - dataCoord;
            let dist = diff.abs();
            if dist <= maxDistance {
                // When the `value` is at the middle of `this.get(dim, i)` and `this.get(dim, i+1)`,
                // we'd better not push both of them to `nearestIndices`, otherwise it is easy to
                // get more than one item in `nearestIndices` (more specifically, in `tooltip`).
                // So we choose the one that `diff >= 0` in this case.
                // But if `this.get(dim, i)` and `this.get(dim, j)` get the same value, both of them
                // should be push to `nearestIndices`.
                if dist < minDist || (dist == minDist && diff >= 0.0 && minDiff < 0.0) {
                    minDist = dist;
                    minDiff = diff;
                    nearestIndices.clear();
                }
                if diff == minDiff {
                    nearestIndices.push(idx);
                }
            }
        }

        nearestIndices
    }

    pub(super) fn seriesIsAnimationEnabled(&self) -> bool {
        self.getShallow("animation").truthy()
            && self.getData().count() as f64 <= self.getShallow("animationThreshold").to_number()
    }

    pub(super) fn seriesRestoreData(&self) {
        // See `dataTaskReset`.
        self.series.dataTask().dirty();
    }

    /// @param scope By default the series
    pub fn getColorFromPalette(&self, name: &str, scope: Option<&PaletteScope>, requestColorNum: Option<usize>) -> Value {
        // PENDING
        let color = super::mixin::getColorFromPalette(self, name, scope.unwrap_or(&self.palette), requestColorNum);
        if color.truthy() {
            return color;
        }
        self.ecModel().getColorFromPalette(name, scope, requestColorNum)
    }

    pub fn clearColorPalette(&self) {
        self.palette.clear();
    }

    // PENGING If selectedMode is null ?

    pub fn select(&self, innerDataIndices: &[usize], dataType: Option<&str>) {
        self._innerSelect(&self.getDataOf(dataType), innerDataIndices);
    }

    pub fn unselect(&self, innerDataIndices: &[usize], dataType: Option<&str>) {
        let selectedMap = self.option().get("selectedMap").clone();
        if !selectedMap.truthy() {
            return;
        }

        let data = self.getDataOf(dataType);
        if self.option().get("selectedMode").is("series") || selectedMap.is("all") {
            self.updateOption(|option| option.set("selectedMap", Object::new()));
            self.series._selectedDataIndicesMap.replace(Object::new());
            return;
        }

        let mut selectedMap = selectedMap.as_object().cloned().unwrap_or_default();
        for dataIndex in innerDataIndices {
            let nameOrId = getSelectionKey(&data, *dataIndex);
            selectedMap.set(nameOrId.clone(), false);
            self.series._selectedDataIndicesMap.borrow_mut().set(nameOrId, -1.0);
        }
        self.updateOption(|option| option.set("selectedMap", selectedMap));
    }

    pub fn toggleSelect(&self, innerDataIndices: &[usize], dataType: Option<&str>) {
        for dataIndex in innerDataIndices {
            if self.isSelected(*dataIndex, dataType) {
                self.unselect(&[*dataIndex], dataType);
            } else {
                self.select(&[*dataIndex], dataType);
            }
        }
    }

    pub fn getSelectedDataIndices(&self) -> Vec<usize> {
        if self.option().get("selectedMap").is("all") {
            return self.getData().getIndices().iter().map(|index| *index as usize).collect();
        }
        let selectedDataIndicesMap = self.series._selectedDataIndicesMap.borrow();
        selectedDataIndicesMap.iter().filter_map(|(_, index)| index.as_f64()).filter(|n| *n >= 0.0).map(|n| n as usize).collect()
    }

    pub fn isSelected(&self, dataIndex: usize, dataType: Option<&str>) -> bool {
        let selectedMap = self.option().get("selectedMap").clone();
        if !selectedMap.truthy() {
            return false;
        }

        let data = self.getDataOf(dataType);

        (selectedMap.is("all") || selectedMap.get(&getSelectionKey(&data, dataIndex)).truthy())
            && !data.getItemModel(dataIndex).get(["select", "disabled"]).truthy()
    }

    pub fn isUniversalTransitionEnabled(&self) -> bool {
        if self.series.__universalTransitionEnabled.get() {
            return true;
        }
        // Can be simply 'universalTransition: true'
        match self.option().get("universalTransition") {
            Value::Bool(enabled) => *enabled,
            option => option.get("enabled").truthy(),
        }
    }

    fn _innerSelect(&self, data: &SeriesData, innerDataIndices: &[usize]) {
        let selectedMode = self.option().get("selectedMode").clone();
        let Some(lastDataIndex) = innerDataIndices.last().filter(|_| selectedMode.truthy()) else {
            return;
        };

        let rawIndex = |dataIndex: usize| data.getRawIndex(dataIndex) as f64;
        let selectedMap: Value;
        if selectedMode.is("series") {
            selectedMap = "all".into();
        } else if selectedMode.is("multiple") {
            let mut map = self.option().get("selectedMap").as_object().cloned().unwrap_or_default();
            for dataIndex in innerDataIndices {
                // TODO different types of data share same object.
                let nameOrId = getSelectionKey(data, *dataIndex);
                map.set(nameOrId.clone(), true);
                self.series._selectedDataIndicesMap.borrow_mut().set(nameOrId, rawIndex(*dataIndex));
            }
            selectedMap = map.into();
        } else if selectedMode.is("single") || selectedMode.as_bool() == Some(true) {
            let nameOrId = getSelectionKey(data, *lastDataIndex);
            selectedMap = Object::from_iter([(nameOrId.clone(), true)]).into();
            self.series._selectedDataIndicesMap.replace(Object::from_iter([(nameOrId, rawIndex(*lastDataIndex))]));
        } else {
            return;
        }
        self.updateOption(|option| option.set("selectedMap", selectedMap));
    }

    fn _initSelectedMapFromData(&self, data: &SeriesData) {
        // Ignore select info in data if selectedMap exists.
        // NOTE It's only for legacy usage. edge data is not supported.
        if self.option().get("selectedMap").truthy() || !data.hasItemOption.get() {
            return;
        }
        let isSelected = |idx: &usize| data.getRawDataItem(*idx).get("selected").truthy();
        let dataIndices: Vec<usize> = (0..data.count()).filter(isSelected).collect();
        if !dataIndices.is_empty() {
            self._innerSelect(data, &dataIndices);
        }
    }
}

/// @param data The `data` of the series, or what else has labels, like the edges
pub fn fillDataTextStyle(data: Option<&mut Value>) {
    // Default data label emphasis `show`
    // FIXME Tree structure data ?
    // FIXME Performance ?
    let hasLabel = |item: &Value| item.get("label").truthy();
    let Some(data) = data.filter(|data| data.as_array().is_some_and(|data| data.iter().any(hasLabel))) else { return };
    for item in data.array_mut().into_iter().flatten().filter(|item| hasLabel(item)) {
        if let Some(item) = item.object_mut() {
            defaultEmphasis(item, "label", &["show"]);
        }
    }
}

/// MUST be called after `prepareSource` called
/// Here we need to make auto series, especially for auto legend. But we
/// do not modify series.name in option to avoid side effects.
fn autoSeriesName(seriesModel: &ComponentModel) {
    // User specified name has higher priority, otherwise it may cause
    // series can not be queried unexpectedly.
    if !isNameSpecified(&seriesModel.name()) {
        let name = getSeriesAutoName(seriesModel);
        if !name.is_empty() {
            seriesModel.name.replace(name.into());
        }
    }
}

fn getSeriesAutoName(seriesModel: &ComponentModel) -> String {
    let data = seriesModel.getRawData();
    let displayName = |dataDim: &Str| data.getDimensionInfo(dataDim)?.displayName.clone().filter(|name| !name.is_empty());
    let nameArr: Vec<Str> = data.mapDimensionsAll("seriesName").iter().filter_map(displayName).collect();
    nameArr.iter().map(|name| &**name).collect::<Vec<_>>().join(" ")
}

fn dataTaskCount(task: &Rc<Task>) -> usize {
    task.model().map_or(0, |seriesModel| seriesModel.getRawData().count())
}

fn dataTaskReset(task: &Rc<Task>) -> TaskResetCallbackReturn {
    if let Some(seriesModel) = task.model() {
        seriesModel.setData(seriesModel.getRawData().cloneShallow());
    }
    TaskResetCallbackReturn { forceFirstProgress: false, progress: vec![Rc::new(dataTaskProgress)] }
}

fn dataTaskProgress(task: &Rc<Task>, param: &TaskProgressParams) {
    // Avoid repead cloneShallow when data just created in reset.
    let outputData = task.context.borrow().outputData.clone();
    if let (Some(outputData), Some(seriesModel)) = (outputData, task.model()) {
        if param.end > outputData.count() {
            seriesModel.getRawData().cloneShallowTo(&outputData);
        }
    }
}

// TODO refactor
fn wrapData(data: &SeriesData, seriesModel: &Rc<SeriesModel>) {
    let seriesModel = Rc::downgrade(seriesModel);
    data.onDataChange(move |newList| {
        if let Some(task) = seriesModel.upgrade().and_then(|seriesModel| getCurrentTask(&seriesModel)) {
            // Consider case: filter, selectRange
            task.setOutputEnd(newList.count());
        }
    });
}

/// (The current task is never an overall task, which has no pipeline, but its stub.)
fn getCurrentTask(seriesModel: &SeriesModel) -> Option<Rc<Task>> {
    // When pipline finished, the currrentTask keep the last
    // task (renderTask).
    let pipeline = seriesModel.series.pipeline.borrow().upgrade()?;
    let task = pipeline.currentTask.borrow().clone();
    task
}

/// Runs `change`, which changes the data of the source of `rawData`. Upstream has one array for this source, the option
/// it comes from (`data` of the series or `source` of a dataset) and other sources made from it, so all of them change.
///
/// Meanwhile the others do not have the array, otherwise the change would have to copy it.
pub fn changeSharedSourceData(seriesModel: &Rc<SeriesModel>, rawData: &SeriesData, change: impl FnOnce()) {
    let source = rawData.getStore().getSource().clone();
    let shared = source.data.borrow().clone();

    let mut options = Vec::new();
    let mut sources = Vec::new();
    let mut visit = |model: &Rc<ComponentModel>, key: &'static str| {
        if model.getIgnoreParent(key).strict_eq(&shared) {
            model.updateOption(|option| option.set(key, Value::Undefined));
            options.push((model.clone(), key));
        }
        for other in model.sourceManager.get().map(|manager| manager.localSources()).unwrap_or_default() {
            if !Rc::ptr_eq(&other, &source) && other.data.borrow().strict_eq(&shared) {
                other.data.take();
                sources.push(other);
            }
        }
    };
    let ecModel = seriesModel.ecModel();
    // (While it is created, it is not a component of the global model yet.)
    visit(seriesModel, "data");
    ecModel.eachComponent("series", |series, _| visit(series, "data"));
    ecModel.eachComponent("dataset", |dataset, _| visit(dataset, "source"));
    drop(shared);

    change();

    let shared = source.data.borrow();
    for (model, key) in options {
        model.updateOption(|option| option.set(key, shared.clone()));
    }
    for other in sources {
        other.data.replace(shared.clone());
    }
}
