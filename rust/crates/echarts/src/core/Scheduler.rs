// Ported from echarts/src/core/Scheduler.ts and the `register…` functions of core/echarts.ts — keep in sync with upstream
//! The stages of an update: data processors, layouts and visual encoding.
//!
//! TODO: Progressive rendering. In upstream a stage of a series is a task that can work in several steps, here it
//! always handles all data at once.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use jsvalue::Value;

use super::Api;
use crate::model::{GlobalModel, SeriesModel};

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

#[derive(Clone)]
enum Reset {
    /// `overallReset`: once in the stage
    Overall(Rc<dyn Fn(&Rc<GlobalModel>, &Api, &Value)>),
    /// `reset`, and all that `progress` does in upstream: for each series
    Series(Rc<dyn Fn(&Rc<SeriesModel>, &Rc<GlobalModel>, &Api, &Value)>),
}

#[derive(Clone)]
pub struct StageHandler {
    /// If `seriesType` specified, only the series of that type are handled.
    pub seriesType: Option<&'static str>,
    /// Whether the series that have been filtered out (by the legend) are handled, too
    pub performRawSeries: bool,
    reset: Reset,
}

impl StageHandler {
    pub fn overall(overallReset: impl Fn(&Rc<GlobalModel>, &Api, &Value) + 'static) -> StageHandler {
        StageHandler { seriesType: None, performRawSeries: false, reset: Reset::Overall(Rc::new(overallReset)) }
    }

    /// A handler of all series, or of those with one type
    pub fn series(
        seriesType: Option<&'static str>,
        reset: impl Fn(&Rc<SeriesModel>, &Rc<GlobalModel>, &Api, &Value) + 'static,
    ) -> StageHandler {
        StageHandler { seriesType, performRawSeries: false, reset: Reset::Series(Rc::new(reset)) }
    }

    pub fn performRawSeries(mut self) -> StageHandler {
        self.performRawSeries = true;
        self
    }

    /// Runs a series handler for one series, like `handler.reset(…).progress(…)` in a view of upstream.
    pub fn runSeries(&self, seriesModel: &Rc<SeriesModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
        if let Reset::Series(reset) = &self.reset {
            reset(seriesModel, ecModel, api, payload);
        }
    }

    /// Whether the pipeline of the series has a task of this stage
    fn handles(&self, seriesModel: &SeriesModel) -> bool {
        self.seriesType.is_none_or(|seriesType| seriesModel.subType == seriesType)
    }

    /// `dirtySeries`: If given, only the stages of these series are dirty.
    fn perform(&self, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value, dirtySeries: Option<Vec<Rc<SeriesModel>>>) {
        let reset = match &self.reset {
            // An overall task is dirty if one of its series is.
            Reset::Overall(_) if dirtySeries.as_ref().is_some_and(Vec::is_empty) => return,
            Reset::Overall(overallReset) => return overallReset(ecModel, api, payload),
            Reset::Series(reset) => reset,
        };
        let mut seriesList = dirtySeries.unwrap_or_else(|| {
            let mut seriesList = Vec::new();
            ecModel.eachRawSeries(|seriesModel, _| seriesList.push(seriesModel.clone()));
            seriesList
        });
        seriesList.retain(|seriesModel| {
            self.handles(seriesModel) && (self.performRawSeries || !ecModel.isSeriesFiltered(seriesModel))
        });
        for seriesModel in &seriesList {
            reset(seriesModel, ecModel, api, payload);
        }
    }
}

/// upstream: `StageHandlerInternal['visualType']`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualType {
    Layout,
    Visual,
}

type Handlers = RefCell<Vec<(u32, Option<VisualType>, StageHandler)>>;

thread_local! {
    static dataProcessorFuncs: Handlers = const { RefCell::new(Vec::new()) };
    static visualFuncs: Handlers = const { RefCell::new(Vec::new()) };
}

/// Handlers are ordered by priority. Those with the same priority stay in the order of the registration.
fn normalizeRegister(
    handlers: &'static std::thread::LocalKey<Handlers>,
    priority: u32,
    handler: StageHandler,
    visualType: Option<VisualType>,
) {
    handlers.with_borrow_mut(|handlers| {
        let index = handlers.partition_point(|(known, ..)| *known <= priority);
        handlers.insert(index, (priority, visualType, handler));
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

pub fn performDataProcessorTasks(ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
    for (.., handler) in dataProcessorFuncs.with_borrow(Clone::clone) {
        handler.perform(ecModel, api, payload, None);
    }
}

/// The place of the task that renders a series in `SeriesState::dirtyStages`, which is the last one of its pipeline
pub const RENDER_STAGE: usize = usize::MAX;

/// upstream: `PerformStageTaskOpt`
#[derive(Default)]
pub struct PerformStageTaskOpt<'a> {
    pub visualType: Option<VisualType>,
    /// The index of the series that are handled. Other series keep what they have, apart from the stages that an update
    /// has left dirty: one with a `visualType` does not perform the layouts between and after the visual stages.
    pub dirtyMap: Option<&'a HashSet<usize>>,
}

pub fn performVisualTasks(ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value, opt: PerformStageTaskOpt) {
    let handlers = visualFuncs.with_borrow(Clone::clone);
    for (stage, (_, visualType, handler)) in handlers.iter().enumerate() {
        if opt.visualType.is_some() && opt.visualType != *visualType {
            continue;
        }
        let mut dirtySeries = Vec::new();
        ecModel.eachRawSeries(|seriesModel, _| {
            if !handler.handles(seriesModel) {
                return;
            }
            let isLeft = seriesModel.series.dirtyStages.borrow_mut().remove(&stage);
            if isLeft || opt.dirtyMap.is_none_or(|dirtyMap| dirtyMap.contains(&seriesModel.seriesIndex())) {
                // The reset of a task makes the next one in the pipeline of the series dirty.
                let mut following = (stage + 1)..handlers.len();
                let next = following.find(|next| handlers[*next].2.handles(seriesModel)).unwrap_or(RENDER_STAGE);
                seriesModel.series.dirtyStages.borrow_mut().insert(next);
                dirtySeries.push(seriesModel.clone());
            }
        });
        handler.perform(ecModel, api, payload, opt.dirtyMap.map(|_| dirtySeries));
    }
}
