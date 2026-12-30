// Ported from echarts/src/core/Scheduler.ts and the `register…` functions of core/echarts.ts — keep in sync with upstream
//! The stages of an update: data processors, layouts and visual encoding.
//!
//! Every series has a pipeline of tasks: its data, a task for each stage that handles it, and the rendering. A task can
//! work in several steps, see `perform` in `task.rs`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use jsvalue::{Str, Value};
use zrender::core::jsMath;

use super::task::{
    createTask, PerformArgs, Task, TaskContext, TaskDefineParam, TaskProgressCallback, TaskProgressParams,
    TaskResetCallbackReturn,
};
use super::Api;
use crate::data::SeriesData;
use crate::model::{GlobalModel, PipelineContext, SeriesModel};
use crate::view::View;

pub const PRIORITY_PROCESSOR_SERIES_FILTER: u32 = 800;
// Some data processors depends on the stack result dimension (to calculate data extent).
// So data stack stage should be in front of data processing stage.
pub const PRIORITY_PROCESSOR_DATASTACK: u32 = 900;
// AXIS_STATISTICS should be after SERIES_FILTER, as it may change the statistics result (like min gap).
// AXIS_STATISTICS should be before filter (dataZoom), as dataZoom require the result in "containShape" calculation.
pub const PRIORITY_PROCESSOR_AXIS_STATISTICS: u32 = 920;
// `PRIORITY_PROCESSOR_FILTER` is typically used by `dataZoom` (see `AxisProxy`), which relies
// on the initialized "axis extent".
pub const PRIORITY_PROCESSOR_FILTER: u32 = 1000;
pub const PRIORITY_PROCESSOR_DEFAULT: u32 = 2000;
pub const PRIORITY_PROCESSOR_STATISTICS: u32 = 5000;
// NOTICE: Data processors above block the stream (especially time-consuming processors like data sampling).

pub const PRIORITY_VISUAL_LAYOUT: u32 = 1000;
pub const PRIORITY_VISUAL_PROGRESSIVE_LAYOUT: u32 = 1100;
pub const PRIORITY_VISUAL_GLOBAL: u32 = 2000;
pub const PRIORITY_VISUAL_CHART: u32 = 3000;
pub const PRIORITY_VISUAL_COMPONENT: u32 = 4000;
// Visual property in data. Greater than `PRIORITY_VISUAL_COMPONENT` to enable to
// overwrite the viusal result of component (like `visualMap`)
// using data item specific setting (like itemStyle.xxx on data item)
pub const PRIORITY_VISUAL_CHART_DATA_CUSTOM: u32 = 4500;
// Greater than `PRIORITY_VISUAL_CHART_DATA_CUSTOM` to enable to layout based on
// visual result like `symbolSize`.
pub const PRIORITY_VISUAL_POST_CHART_LAYOUT: u32 = 4600;
pub const PRIORITY_VISUAL_BRUSH: u32 = 5000;
pub const PRIORITY_VISUAL_ARIA: u32 = 6000;
pub const PRIORITY_VISUAL_DECAL: u32 = 7000;

/// How a stage goes on with the data of a series after its `reset`. upstream: `StageHandlerProgressExecutor`
#[derive(Clone)]
pub enum StageHandlerProgressExecutor {
    DataEach(Rc<dyn Fn(&Rc<SeriesData>, usize)>),
    Progress(Rc<dyn Fn(&TaskProgressParams, &Rc<SeriesData>)>),
}

impl StageHandlerProgressExecutor {
    pub fn dataEach(dataEach: impl Fn(&Rc<SeriesData>, usize) + 'static) -> StageHandlerProgressExecutor {
        StageHandlerProgressExecutor::DataEach(Rc::new(dataEach))
    }

    pub fn progress(progress: impl Fn(&TaskProgressParams, &Rc<SeriesData>) + 'static) -> StageHandlerProgressExecutor {
        StageHandlerProgressExecutor::Progress(Rc::new(progress))
    }

    fn run(&self, params: &TaskProgressParams, data: &Rc<SeriesData>) {
        match self {
            StageHandlerProgressExecutor::DataEach(dataEach) => (params.start..params.end).for_each(|i| dataEach(data, i)),
            StageHandlerProgressExecutor::Progress(progress) => progress(params, data),
        }
    }
}

/// What `reset` of a stage can return
pub trait StageHandlerResetReturn {
    fn executors(self) -> Vec<StageHandlerProgressExecutor>;
}

impl StageHandlerResetReturn for () {
    fn executors(self) -> Vec<StageHandlerProgressExecutor> {
        Vec::new()
    }
}
impl StageHandlerResetReturn for StageHandlerProgressExecutor {
    fn executors(self) -> Vec<StageHandlerProgressExecutor> {
        vec![self]
    }
}
impl StageHandlerResetReturn for Option<StageHandlerProgressExecutor> {
    fn executors(self) -> Vec<StageHandlerProgressExecutor> {
        self.into_iter().collect()
    }
}
impl StageHandlerResetReturn for Vec<StageHandlerProgressExecutor> {
    fn executors(self) -> Vec<StageHandlerProgressExecutor> {
        self
    }
}

/// `true` is `'reset'` in upstream.
pub type StageHandlerPlan = Rc<dyn Fn(&Rc<SeriesModel>) -> bool>;
type GetTargetSeries = Rc<dyn Fn(&Rc<GlobalModel>, &Api) -> Vec<Rc<SeriesModel>>>;

#[derive(Clone)]
enum Reset {
    /// `overallReset`: once in the stage
    Overall(Rc<dyn Fn(&Rc<GlobalModel>, &Api, &Value)>),
    /// `reset`: for each series
    Series(Rc<dyn Fn(&Rc<SeriesModel>, &Rc<GlobalModel>, &Api, &Value) -> Vec<StageHandlerProgressExecutor>>),
}

/// See `StageHandler` of `util/types.ts` for more about these members.
#[derive(Clone)]
pub struct StageHandler {
    /// Indicate that the task will only be piped in the pipeline of this type of series.
    /// (filtered series is included iff `performRawSeries: true`).
    /// It is available for both `reset` and `overallReset`.
    ///
    /// Without it and `getTargetSeries`, it is piped for all series. upstream: `createOnAllSeries`
    seriesType: Option<&'static str>,

    /// Indicate that the task will only be piped in the pipeline of the returned series.
    /// It is called in EC_PREPARE, before `CoordinateSystem['create']`.
    /// It is available for both `reset` and `overallReset`.
    getTargetSeries: Option<GetTargetSeries>,

    /// If `true`, filtered series will also be "performed".
    performRawSeries: bool,

    /// Called only when this task in a pipeline.
    plan: Option<StageHandlerPlan>,

    reset: Reset,

    /// This is a temporary mechanism primarily for a dataZoom case in `appendData`.
    ///
    /// Ordinarily, `overallReset` is NOT called in progress in the subsequent frames, which is suitable
    /// for most OVERALL_STAGE_TASK, where no series data related operations is performed (e.g., color
    /// palette task).
    /// But some certain OVERALL_STAGE_TASK need to handle series data, where `dirtyOnOverallProgress: true`
    /// is required. It allows all pipelines to be blocked until this stage, thereby no `overallReset` call
    /// being omitted. (See PerformStageTaskOpt['block'] for its meaning.) (e.g., dataZoom task)
    ///
    /// NOTE_IMPL: It will set this OVERALL_STAGE_TASK dirty when the pipeline progress.
    /// Moreover, to avoid calling the OVERALL_STAGE_TASK each frame (too frequent),
    /// it block the pipeline until this stage (via `task.__block`).
    dirtyOnOverallProgress: bool,

    // upstream: `StageHandlerInternal`
    visualType: Option<VisualType>,
    __prio: u32,
}

impl StageHandler {
    fn new(reset: Reset) -> StageHandler {
        StageHandler {
            seriesType: None,
            getTargetSeries: None,
            performRawSeries: false,
            plan: None,
            reset,
            dirtyOnOverallProgress: false,
            visualType: None,
            __prio: 0,
        }
    }

    pub fn overall(overallReset: impl Fn(&Rc<GlobalModel>, &Api, &Value) + 'static) -> StageHandler {
        StageHandler::new(Reset::Overall(Rc::new(overallReset)))
    }

    /// A handler of the series with one type, or of all if `createOnAllSeries` is `None`.
    pub fn series<R: StageHandlerResetReturn>(
        seriesType: Option<&'static str>,
        reset: impl Fn(&Rc<SeriesModel>, &Rc<GlobalModel>, &Api, &Value) -> R + 'static,
    ) -> StageHandler {
        let reset = move |seriesModel: &_, ecModel: &_, api: &_, payload: &_| {
            reset(seriesModel, ecModel, api, payload).executors()
        };
        StageHandler {
            seriesType,
            ..StageHandler::new(Reset::Series(Rc::new(reset)))
        }
    }

    pub fn seriesType(mut self, seriesType: &'static str) -> StageHandler {
        self.seriesType = Some(seriesType);
        self
    }

    pub fn performRawSeries(mut self) -> StageHandler {
        self.performRawSeries = true;
        self
    }

    pub fn plan(mut self, plan: StageHandlerPlan) -> StageHandler {
        self.plan = Some(plan);
        self
    }

    pub fn dirtyOnOverallProgress(mut self) -> StageHandler {
        self.dirtyOnOverallProgress = true;
        self
    }

    pub fn getTargetSeries(
        mut self, getTargetSeries: impl Fn(&Rc<GlobalModel>, &Api) -> Vec<Rc<SeriesModel>> + 'static,
    ) -> StageHandler {
        self.getTargetSeries = Some(Rc::new(getTargetSeries));
        self
    }

    /// Runs a series handler for one series, like `handler.reset(…).progress(…)` in a view of upstream.
    pub fn runSeries(&self, seriesModel: &Rc<SeriesModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
        if let Reset::Series(reset) = &self.reset {
            let executors = reset(seriesModel, ecModel, api, payload);
            let data = seriesModel.getData();
            executors.iter().for_each(|executor| executor.run(&TaskProgressParams::new(0, data.count()), &data));
        }
    }
}

/// upstream: `StageHandlerInternal['visualType']`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualType {
    Layout,
    Visual,
}

type Handlers = RefCell<Vec<Rc<StageHandler>>>;

thread_local! {
    static dataProcessorFuncs: Handlers = const { RefCell::new(Vec::new()) };
    static visualFuncs: Handlers = const { RefCell::new(Vec::new()) };
}

/// Handlers are ordered by priority. Those with the same priority stay in the order of the registration.
fn normalizeRegister(
    handlers: &'static std::thread::LocalKey<Handlers>,
    priority: u32,
    mut handler: StageHandler,
    visualType: Option<VisualType>,
) {
    // `dirtyOnOverallProgress` is not allowed in the visual stages.
    debug_assert!(visualType.is_none() || !handler.dirtyOnOverallProgress);
    handler.visualType = visualType;
    handler.__prio = priority;
    handlers.with_borrow_mut(|handlers| {
        let index = handlers.partition_point(|known| known.__prio <= priority);
        handlers.insert(index, Rc::new(handler));
    });
}

/// NOTICE: Alway run in block way (no progessive is allowed).
pub fn registerProcessor(priority: u32, processor: StageHandler) {
    normalizeRegister(&dataProcessorFuncs, priority, processor, None);
}

/// Layout is a special stage of visual encoding
/// Most visual encoding like color are common for different chart
/// But each chart has it's own layout algorithm
pub fn registerLayout(priority: u32, layoutTask: StageHandler) {
    normalizeRegister(&visualFuncs, priority, layoutTask, Some(VisualType::Layout));
}

pub fn registerVisual(priority: u32, visualTask: StageHandler) {
    normalizeRegister(&visualFuncs, priority, visualTask, Some(VisualType::Visual));
}

/// The tasks of a series, in their order
pub struct Pipeline {
    pub id: Str,
    pub head: RefCell<Option<Rc<Task>>>,
    pub tail: RefCell<Option<Rc<Task>>>,
    pub threshold: f64,
    // It is only a setting - progressive rendering may not be performed even if
    // it is `true`. See also `PipelineContext['progressiveRender']`.
    // FIXME: remove it? Only use `PipelineContext['progressiveRender']`.
    pub progressiveEnabled: bool,
    pub blockIndex: Cell<isize>,
    pub step: usize,
    pub count: Cell<isize>,
    pub currentTask: RefCell<Option<Rc<Task>>>,
    pub context: Cell<Option<PipelineContext>>,
}

/// upstream: `HashMap<Task>`, by the uid of the series
#[derive(Default)]
struct TaskMap {
    list: Vec<(Str, Rc<Task>)>,
    index: HashMap<Str, usize>,
}

impl TaskMap {
    fn get(&self, pipelineId: &Str) -> Option<Rc<Task>> {
        self.index.get(pipelineId).map(|index| self.list[*index].1.clone())
    }

    fn set(&mut self, pipelineId: &Str, task: &Rc<Task>) {
        self.index.insert(pipelineId.clone(), self.list.len());
        self.list.push((pipelineId.clone(), task.clone()));
    }

    fn tasks(&self) -> Vec<Rc<Task>> {
        self.list.iter().map(|(_, task)| task.clone()).collect()
    }
}

/// A stage of this chart. upstream: `TaskRecord`
struct Stage {
    handler: Rc<StageHandler>,
    seriesTaskMap: RefCell<TaskMap>,
    /// The overall task, and its stubs in the pipelines
    overallTask: RefCell<Option<Rc<Task>>>,
    agentStubMap: RefCell<TaskMap>,
}

/// upstream: `PerformStageTaskOpt`
#[derive(Default)]
pub struct PerformStageTaskOpt<'a> {
    // `block` means running from the beginning to the final end within
    // an individual "progress".
    pub block: bool,
    pub setDirty: bool,
    pub visualType: Option<VisualType>,
    /// The uid of the series that become dirty, or all if there is none.
    pub dirtyMap: Option<&'a HashSet<Str>>,
}

pub struct Scheduler {
    api: Api,

    // Shared with echarts.js, should only be modified by
    // this file and echarts.js
    pub unfinished: Cell<bool>,

    _dataProcessorStages: Vec<Stage>,
    _visualStages: Vec<Stage>,

    // key: pipelineId
    _pipelineMap: RefCell<HashMap<Str, Rc<Pipeline>>>,
    _pipelineIds: RefCell<Vec<Str>>,
}

impl Scheduler {
    pub fn new(api: Api) -> Scheduler {
        // Fix current processors in case that in some rear cases that
        // processors might be registered after echarts instance created.
        // Register processors incrementally for a echarts instance is
        // not supported by this stream architecture.
        let stages = |handlers: &'static std::thread::LocalKey<Handlers>| {
            let stage = |handler: &Rc<StageHandler>| Stage {
                handler: handler.clone(),
                seriesTaskMap: RefCell::default(),
                overallTask: RefCell::default(),
                agentStubMap: RefCell::default(),
            };
            handlers.with_borrow(|handlers| handlers.iter().map(stage).collect())
        };
        Scheduler {
            api,
            unfinished: Cell::new(false),
            _dataProcessorStages: stages(&dataProcessorFuncs),
            _visualStages: stages(&visualFuncs),
            _pipelineMap: RefCell::default(),
            _pipelineIds: RefCell::default(),
        }
    }

    fn _allStages(&self) -> impl Iterator<Item = &Stage> {
        self._dataProcessorStages.iter().chain(&self._visualStages)
    }

    /// @param payload None if there is no payload
    pub fn restoreData(&self, ecModel: &GlobalModel, payload: Option<&Value>) {
        // TODO: Only restore needed series and components, but not all components.
        // Currently `restoreData` of all of the series and component will be called.
        // But some independent components like `title`, `legend`, `graphic`, `toolbox`,
        // `tooltip`, `axisPointer`, etc, do not need series refresh when `setOption`,
        // and some components like coordinate system, axes, dataZoom, visualMap only
        // need their target series refresh.
        // (1) If we are implementing this feature some day, we should consider these cases:
        // if a data processor depends on a component (e.g., dataZoomProcessor depends
        // on the settings of `dataZoom`), it should be re-performed if the component
        // is modified by `setOption`.
        // (2) If a processor depends on several series, specified by its `getTargetSeries`,
        // it should be re-performed when the result array of `getTargetSeries` changed.
        // We use `dependencies` to cover these issues.
        // (3) How to update target series when coordinate system related components modified.

        // TODO: simply the dirty mechanism? Check whether only the case here can set tasks dirty,
        // and this case all of the tasks will be set as dirty.

        ecModel.restoreData(payload);

        // Theoretically an overall task not only depends on each of its target series, but also
        // depends on all of the series.
        // The overall task is not in pipeline, and `ecModel.restoreData` only set pipeline tasks
        // dirty. If `getTargetSeries` of an overall task returns nothing, we should also ensure
        // that the overall task is set as dirty and to be performed, otherwise it probably cause
        // state chaos. So we have to set dirty of all of the overall tasks manually, otherwise it
        // probably cause state chaos (consider `dataZoomProcessor`).
        for stage in self._allStages() {
            if let Some(overallTask) = &*stage.overallTask.borrow() {
                overallTask.dirty();
            }
        }
    }

    // If seriesModel provided, incremental threshold is check by series data.
    pub fn getPerformArgs(&self, task: &Task, isBlock: bool) -> PerformArgs {
        // For overall task
        let Some(pipeline) = task.__pipeline.borrow().upgrade() else { return PerformArgs::default() };

        let pCtx = pipeline.context.get();
        let incremental = !isBlock
            && pipeline.progressiveEnabled
            && pCtx.is_none_or(|pCtx| pCtx.progressiveRender)
            && task.__idxInPipeline.get() > pipeline.blockIndex.get();

        let step = incremental.then_some(pipeline.step);
        let modDataCount = pCtx.and_then(|pCtx| pCtx.modDataCount);
        // (Without a step it is a division by `null`.)
        let modBy = modDataCount.map(|modDataCount| (modDataCount as f64 / step.unwrap_or(0) as f64).ceil());

        PerformArgs { step, modBy, modDataCount, skip: false }
    }

    pub fn getPipeline(&self, pipelineId: &Str) -> Option<Rc<Pipeline>> {
        self._pipelineMap.borrow().get(pipelineId).cloned()
    }

    /// Current, progressive rendering starts from visual and layout.
    /// Always detect render mode in the same stage, avoiding that incorrect
    /// detection caused by data filtering.
    /// Caution:
    /// `updateStreamModes` use `seriesModel.getData()`.
    pub fn updateStreamModes(&self, seriesModel: &Rc<SeriesModel>, view: &View) {
        let Some(pipeline) = self.getPipeline(&seriesModel.uid) else { return };

        // `progressiveRender` means that can render progressively in each
        // animation frame. Note that some types of series do not provide
        // `view.incrementalPrepareRender` but support `chart.appendData`. We
        // use the term `incremental` but not `progressive` to describe the
        // case `chart.appendData`.
        // Regarding zrender, both echarts "progressive" and "incremental" use `el.incremental: true`.
        let context = seriesModel.hooks.__preparePipelineContext(seriesModel, view, &pipeline);

        pipeline.context.set(Some(context));
        seriesModel.series.pipelineContext.set(context);
    }

    pub fn restorePipelines(&self, ecModel: &GlobalModel) {
        self._pipelineMap.take();
        self._pipelineIds.take();

        for seriesModel in shownSeries(ecModel) {
            // (A painter of upstream that is not a canvas has no progressive rendering.)
            let progressive = Some(seriesModel.hooks.getProgressive(&seriesModel));
            let progressive = progressive.filter(|progressive| *progressive != 0.0 && !progressive.is_nan());
            let pipelineId = &seriesModel.uid;

            let pipeline = Rc::new(Pipeline {
                id: pipelineId.clone(),
                head: RefCell::default(),
                tail: RefCell::default(),
                threshold: seriesModel.hooks.getProgressiveThreshold(&seriesModel),
                progressiveEnabled: progressive.is_some() && !seriesModel.hooks.preventIncremental(&seriesModel),
                blockIndex: Cell::new(-1),
                step: jsMath::round(progressive.unwrap_or(700.0)) as usize,
                count: Cell::new(0),
                currentTask: RefCell::default(),
                context: Cell::default(),
            });
            seriesModel.series.pipeline.replace(Rc::downgrade(&pipeline));
            self._pipelineMap.borrow_mut().insert(pipelineId.clone(), pipeline);
            self._pipelineIds.borrow_mut().push(pipelineId.clone());

            self._pipe(&seriesModel, seriesModel.series.dataTask());
        }
    }

    pub fn prepareStageTasks(&self, ecModel: &Rc<GlobalModel>) {
        for stage in self._allStages() {
            match &stage.handler.reset {
                Reset::Series(_) => self._createSeriesStageTask(stage, ecModel),
                Reset::Overall(_) => self._createOverallStageTask(stage, ecModel),
            }
        }
    }

    pub fn prepareView(&self, view: &Rc<View>, model: &Rc<SeriesModel>, ecModel: &Rc<GlobalModel>) {
        let renderTask = view.renderTask();
        {
            let mut context = renderTask.context.borrow_mut();
            context.model = Rc::downgrade(model);
            context.ecModel = Rc::downgrade(ecModel);
            context.api = Some(self.api.clone());
        }

        renderTask.__block.set(!view.hooks.hasIncrementalRender());

        self._pipe(model, renderTask);
    }

    /// @param payload None is `'remain'` in upstream: the tasks keep theirs.
    pub fn performDataProcessorTasks(&self, ecModel: &GlobalModel, payload: Option<&Value>) {
        // If we do not use `block` here, it should be considered when to update modes.
        let opt = PerformStageTaskOpt { block: true, ..Default::default() };
        self._performStageTasks(&self._dataProcessorStages, ecModel, payload, opt);
    }

    pub fn performVisualTasks(&self, ecModel: &GlobalModel, payload: Option<&Value>, opt: PerformStageTaskOpt) {
        self._performStageTasks(&self._visualStages, ecModel, payload, opt);
    }

    fn _performStageTasks(
        &self, stages: &[Stage], ecModel: &GlobalModel, payload: Option<&Value>, opt: PerformStageTaskOpt,
    ) {
        let mut unfinished = false;

        let needSetDirty = |task: &Task| {
            let isDirty = |dirtyMap: &HashSet<Str>| {
                task.__pipeline.borrow().upgrade().is_some_and(|pipeline| dirtyMap.contains(&pipeline.id))
            };
            opt.setDirty && opt.dirtyMap.is_none_or(isDirty)
        };

        for stage in stages {
            let stageHandler = &stage.handler;
            if opt.visualType.is_some() && opt.visualType != stageHandler.visualType {
                continue;
            }

            let overallTask = stage.overallTask.borrow().clone();
            if let Some(overallTask) = overallTask {
                let mut overallNeedDirty = false;
                let agentStubMap = stage.agentStubMap.borrow().tasks();
                for stub in &agentStubMap {
                    if needSetDirty(stub) {
                        stub.dirty();
                        overallNeedDirty = true;
                    }
                }
                if overallNeedDirty {
                    overallTask.dirty();
                }
                self.updatePayload(&overallTask, payload);
                let performArgs = self.getPerformArgs(&overallTask, opt.block);
                // Execute stubs firstly, which may set the overall task dirty,
                // then execute the overall task. And stub will call seriesModel.setData,
                // which ensures that in the overallTask seriesModel.getData() will not
                // return incorrect data.
                for stub in &agentStubMap {
                    stub.perform(&performArgs);
                }
                if overallTask.perform(&performArgs) {
                    unfinished = true;
                }
            } else {
                let seriesTaskMap = stage.seriesTaskMap.borrow().tasks();
                for task in &seriesTaskMap {
                    if needSetDirty(task) {
                        task.dirty();
                    }
                    let mut performArgs = self.getPerformArgs(task, opt.block);
                    // FIXME
                    // if intending to declare `performRawSeries` in handlers, only
                    // stream-independent (specifically, data item independent) operations can be
                    // performed. Because if a series is filtered, most of the tasks will not
                    // be performed. A stream-dependent operation probably cause wrong biz logic.
                    // Perhaps we should not provide a separate callback for this case instead
                    // of providing the config `performRawSeries`. The stream-dependent operations
                    // and stream-independent operations should better not be mixed.
                    performArgs.skip = !stageHandler.performRawSeries
                        && task.model().is_none_or(|seriesModel| ecModel.isSeriesFiltered(&seriesModel));
                    self.updatePayload(task, payload);

                    if task.perform(&performArgs) {
                        unfinished = true;
                    }
                }
            }
        }

        self.unfinished.set(unfinished || self.unfinished.get());
    }

    pub fn performSeriesTasks(&self, ecModel: &GlobalModel) {
        let mut unfinished = false;

        for seriesModel in shownSeries(ecModel) {
            // Progress to the end for dataInit and dataRestore.
            unfinished = seriesModel.series.dataTask().perform(&PerformArgs::default()) || unfinished;
        }
        self.unfinished.set(unfinished || self.unfinished.get());
    }

    pub fn plan(&self) {
        // Travel pipelines, check block.
        for pipeline in self._pipelineMap.borrow().values() {
            let mut task = pipeline.tail.borrow().clone();
            while let Some(current) = task {
                if current.__block.get() {
                    pipeline.blockIndex.set(current.__idxInPipeline.get());
                    break;
                }
                task = current.getUpstream();
            }
        }
    }

    /// @param payload None is `'remain'` in upstream: the task keeps its payload.
    pub fn updatePayload(&self, task: &Task, payload: Option<&Value>) {
        if let Some(payload) = payload {
            task.context.borrow_mut().payload = payload.clone();
        }
    }

    fn _createSeriesStageTask(&self, stage: &Stage, ecModel: &Rc<GlobalModel>) {
        let stageHandler = &stage.handler;
        let oldSeriesTaskMap = stage.seriesTaskMap.take();
        // The count of stages are totally about only several dozen, so
        // do not need to reuse the map.
        let mut newSeriesTaskMap = TaskMap::default();

        for seriesModel in self._targetSeries(stageHandler, ecModel) {
            let pipelineId = &seriesModel.uid;

            // Init tasks for each seriesModel only once.
            // Reuse original task instance.
            let task = oldSeriesTaskMap.get(pipelineId).unwrap_or_else(|| {
                createTask(TaskDefineParam {
                    plan: Some(Box::new(seriesTaskPlan)),
                    reset: Some(Box::new(seriesTaskReset)),
                    count: Some(Box::new(seriesTaskCount)),
                    onDirty: None,
                })
            });
            newSeriesTaskMap.set(pipelineId, &task);
            task.context.replace(TaskContext {
                model: Rc::downgrade(&seriesModel),
                ecModel: Rc::downgrade(ecModel),
                api: Some(self.api.clone()),
                stageHandler: Some(stageHandler.clone()),
                ..TaskContext::default()
            });
            self._pipe(&seriesModel, &task);
        }
        stage.seriesTaskMap.replace(newSeriesTaskMap);
    }

    fn _targetSeries(&self, stageHandler: &StageHandler, ecModel: &Rc<GlobalModel>) -> Vec<Rc<SeriesModel>> {
        if let Some(seriesType) = stageHandler.seriesType {
            ecModel.getSeriesByType(seriesType)
        } else if let Some(getTargetSeries) = &stageHandler.getTargetSeries {
            getTargetSeries(ecModel, &self.api)
        } else {
            ecModel.getSeries()
        }
    }

    fn _createOverallStageTask(&self, stage: &Stage, ecModel: &Rc<GlobalModel>) {
        let stageHandler = &stage.handler;
        let known = stage.overallTask.borrow().clone();
        let overallTask = known.unwrap_or_else(|| {
            // For overall task, the function only be called on reset stage.
            createTask(TaskDefineParam { reset: Some(Box::new(overallTaskReset)), ..Default::default() })
        });
        stage.overallTask.replace(Some(overallTask.clone()));

        overallTask.context.replace(TaskContext {
            ecModel: Rc::downgrade(ecModel),
            api: Some(self.api.clone()),
            stageHandler: Some(stageHandler.clone()),
            ..TaskContext::default()
        });

        let oldAgentStubMap = stage.agentStubMap.take();
        // The count of stages are totally about only several dozen, so
        // do not need to reuse the map.
        let mut newAgentStubMap = TaskMap::default();

        let mut shouldOverallTaskDirty = false;
        // FIXME:TS never used, so comment it
        // let modifyOutputEnd = stageHandler.modifyOutputEnd;

        // An overall task with seriesType detected or has `getTargetSeries`, we add
        // stub in each pipelines to receive dirty info from upstream.
        for seriesModel in self._targetSeries(stageHandler, ecModel) {
            let pipelineId = &seriesModel.uid;
            let stub = oldAgentStubMap.get(pipelineId).unwrap_or_else(|| {
                // When the result of `getTargetSeries` changed, the overallTask
                // should be set as dirty and re-performed.
                shouldOverallTaskDirty = true;
                createTask(TaskDefineParam {
                    reset: Some(Box::new(stubReset)),
                    onDirty: Some(Box::new(stubOnDirty)),
                    ..Default::default()
                })
            });
            newAgentStubMap.set(pipelineId, &stub);
            stub.context.replace(TaskContext {
                model: Rc::downgrade(&seriesModel),
                stageHandler: Some(stageHandler.clone()),
                // FIXME:TS never used, so comment it
                // modifyOutputEnd: modifyOutputEnd
                ..TaskContext::default()
            });
            stub.agent.replace(Rc::downgrade(&overallTask));
            stub.__block.set(stageHandler.dirtyOnOverallProgress);

            self._pipe(&seriesModel, &stub);
        }
        stage.agentStubMap.replace(newAgentStubMap);

        if shouldOverallTaskDirty {
            overallTask.dirty();
        }
    }

    fn _pipe(&self, seriesModel: &SeriesModel, task: &Rc<Task>) {
        let Some(pipeline) = self.getPipeline(&seriesModel.uid) else { return };
        if pipeline.head.borrow().is_none() {
            pipeline.head.replace(Some(task.clone()));
        }
        let tail = pipeline.tail.replace(Some(task.clone()));
        if let Some(tail) = tail {
            tail.pipe(task);
        }
        task.__idxInPipeline.set(pipeline.count.replace(pipeline.count.get() + 1));
        task.__pipeline.replace(Rc::downgrade(&pipeline));
    }
}

/// `ecModel.eachSeries`, as a list: what is done with a series can need the global model.
pub(super) fn shownSeries(ecModel: &GlobalModel) -> Vec<Rc<SeriesModel>> {
    let mut list = Vec::new();
    ecModel.eachSeries(|seriesModel, _| list.push(seriesModel.clone()));
    list
}

fn overallTaskReset(task: &Rc<Task>) -> TaskResetCallbackReturn {
    let context = task.context.borrow().clone();
    if let (Some(stageHandler), Some(ecModel), Some(api)) = (&context.stageHandler, context.ecModel.upgrade(), &context.api) {
        if let Reset::Overall(overallReset) = &stageHandler.reset {
            overallReset(&ecModel, api, &context.payload);
        }
    }
    TaskResetCallbackReturn::default()
}

fn stubReset(task: &Rc<Task>) -> TaskResetCallbackReturn {
    let context = task.context.borrow();
    let mut progress: Vec<TaskProgressCallback> = Vec::new();
    if context.stageHandler.as_ref().is_some_and(|stageHandler| stageHandler.dirtyOnOverallProgress) {
        progress.push(Rc::new(stubProgress));
    }
    TaskResetCallbackReturn { forceFirstProgress: false, progress }
}

fn stubProgress(stub: &Rc<Task>, _: &TaskProgressParams) {
    stubOnDirty(stub);
    if let Some(downstream) = stub.getDownstream() {
        downstream.dirty();
    }
}

fn stubOnDirty(stub: &Rc<Task>) {
    if let Some(agent) = stub.agent.borrow().upgrade() {
        agent.dirty();
    }
}

fn seriesTaskPlan(task: &Rc<Task>) -> bool {
    let (plan, model) = {
        let context = task.context.borrow();
        (context.stageHandler.as_ref().and_then(|stageHandler| stageHandler.plan.clone()), context.model.upgrade())
    };
    matches!((plan, model), (Some(plan), Some(model)) if plan(&model))
}

fn seriesTaskReset(task: &Rc<Task>) -> TaskResetCallbackReturn {
    // (upstream has `useClearVisual`, which is always false.)
    let context = task.context.borrow().clone();
    let mut resetDefines = Vec::new();
    if let (Some(stageHandler), Some(model), Some(ecModel), Some(api)) =
        (&context.stageHandler, context.model.upgrade(), context.ecModel.upgrade(), &context.api)
    {
        if let Reset::Series(reset) = &stageHandler.reset {
            resetDefines = reset(&model, &ecModel, api, &context.payload);
        }
    }
    let count = resetDefines.len();
    task.context.borrow_mut().resetDefines = resetDefines;
    // (There is one even without anything to do: the task goes through the data in steps.)
    let progress = (0..count.max(1)).map(makeSeriesTaskProgress).collect();
    TaskResetCallbackReturn { forceFirstProgress: false, progress }
}

fn makeSeriesTaskProgress(resetDefineIdx: usize) -> TaskProgressCallback {
    Rc::new(move |task, params| {
        let (data, resetDefine) = {
            let context = task.context.borrow();
            (context.data.clone(), context.resetDefines.get(resetDefineIdx).cloned())
        };
        if let (Some(data), Some(resetDefine)) = (data, resetDefine) {
            resetDefine.run(params, &data);
        }
    })
}

fn seriesTaskCount(task: &Rc<Task>) -> usize {
    task.data().map_or(0, |data| data.count())
}
