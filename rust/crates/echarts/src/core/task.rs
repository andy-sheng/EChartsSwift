// Ported from echarts/src/core/task.ts — keep in sync with upstream
//! The tasks of a pipeline have one type here, so `TaskContext` has the members of `SeriesTaskContext`,
//! `OverallTaskContext` and `StubTaskContext` of `Scheduler.ts`, too.
//!
//! Who creates a task owns it: a series its data task, a view its render task, the scheduler the others. The links
//! between tasks are weak.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::Value;

use super::scheduler::{Pipeline, StageHandler, StageHandlerProgressExecutor};
use super::Api;
use crate::data::SeriesData;
use crate::model::{GlobalModel, SeriesModel};
use crate::view::{ChartMethod, View};

#[derive(Clone, Default)]
pub struct TaskContext {
    pub outputData: Option<Rc<SeriesData>>,
    pub data: Option<Rc<SeriesData>>,
    pub payload: Value,
    pub model: Weak<SeriesModel>,

    pub view: Weak<View>,
    pub ecModel: Weak<GlobalModel>,
    pub api: Option<Api>,
    /// upstream: `useClearVisual`, `plan`, `reset`, `overallReset` and `dirtyOnOverallProgress`
    pub stageHandler: Option<Rc<StageHandler>>,
    pub resetDefines: Vec<StageHandlerProgressExecutor>,
    /// upstream: `inner(payload).updateMethod`, see `ChartView.markUpdateMethod`
    pub updateMethod: ChartMethod,
}

pub type TaskResetCallback = Box<dyn Fn(&Rc<Task>) -> TaskResetCallbackReturn>;
pub type TaskProgressCallback = Rc<dyn Fn(&Rc<Task>, &TaskProgressParams)>;

/// No `progress` is a task that is done after its reset.
#[derive(Default)]
pub struct TaskResetCallbackReturn {
    pub forceFirstProgress: bool,
    pub progress: Vec<TaskProgressCallback>,
}

/// Which data is handled in a step.
pub struct TaskProgressParams {
    pub start: usize,
    pub end: usize,
    pub count: usize,
    iterator: TaskDataIterator,
}

impl TaskProgressParams {
    pub fn new(start: usize, end: usize) -> TaskProgressParams {
        TaskProgressParams { start, end, count: end - start, iterator: TaskDataIterator::new(start, end, 1.0, 0.0) }
    }

    /// The index of the next item. The items are not in their order with `progressiveChunkMode: 'mod'`.
    pub fn next(&self) -> Option<usize> {
        self.iterator.next()
    }
}

/// @return Whether to reset immediately
pub type TaskPlanCallback = Box<dyn Fn(&Rc<Task>) -> bool>;
/// count is used to determine data task.
pub type TaskCountCallback = Box<dyn Fn(&Rc<Task>) -> usize>;
pub type TaskOnDirtyCallback = Box<dyn Fn(&Rc<Task>)>;

#[derive(Default)]
pub struct TaskDefineParam {
    pub reset: Option<TaskResetCallback>,
    // Returns true indicate reset immediately
    pub plan: Option<TaskPlanCallback>,
    // count is used to determine data task.
    pub count: Option<TaskCountCallback>,
    pub onDirty: Option<TaskOnDirtyCallback>,
}

/// The numbers are what JavaScript makes of them: without a step, `modBy` is infinite.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PerformArgs {
    /// Specified step.
    pub step: Option<usize>,
    /// Skip customer perform call.
    pub skip: bool,
    /// Sampling window size.
    pub modBy: Option<f64>,
    /// Sampling count.
    pub modDataCount: Option<usize>,
}

/// @return See the return of `createTask`.
pub fn createTask(define: TaskDefineParam) -> Rc<Task> {
    Task::new(define)
}

pub struct Task {
    this: Weak<Task>,

    _define: TaskDefineParam,
    _progress: RefCell<Rc<Vec<TaskProgressCallback>>>,

    _dirty: Cell<bool>,
    _modBy: Cell<Option<f64>>,
    _modDataCount: Cell<Option<usize>>,
    _upstream: RefCell<Weak<Task>>,
    _downstream: RefCell<Weak<Task>>,
    /// `usize::MAX` is `Infinity` in upstream.
    _dueEnd: Cell<usize>,
    _outputDueEnd: Cell<usize>,
    _settedOutputEnd: Cell<Option<usize>>,
    _dueIndex: Cell<usize>,
    _disposed: Cell<bool>,

    // Injected in schedular
    pub __pipeline: RefCell<Weak<Pipeline>>,
    pub __idxInPipeline: Cell<isize>,
    pub __block: Cell<bool>, // FIXME: simplify it - merge with PerformStageTaskOpt['block']?

    /// The overall task that a stub stands for. upstream: `StubTask['agent']`
    pub agent: RefCell<Weak<Task>>,

    // Context must be specified implicitly, to
    // avoid miss update context when model changed.
    pub context: RefCell<TaskContext>,
}

fn normalizeModBy(val: Option<f64>) -> f64 {
    val.filter(|val| *val >= 1.0).unwrap_or(1.0)
}

impl Task {
    fn new(define: TaskDefineParam) -> Rc<Task> {
        Rc::new_cyclic(|this| Task {
            this: this.clone(),
            _define: define,
            _progress: RefCell::default(),
            _dirty: Cell::new(true),
            _modBy: Cell::new(None),
            _modDataCount: Cell::new(None),
            _upstream: RefCell::default(),
            _downstream: RefCell::default(),
            _dueEnd: Cell::new(0),
            _outputDueEnd: Cell::new(0),
            _settedOutputEnd: Cell::new(None),
            _dueIndex: Cell::new(0),
            _disposed: Cell::new(false),
            __pipeline: RefCell::default(),
            __idxInPipeline: Cell::new(0),
            __block: Cell::new(false),
            agent: RefCell::default(),
            context: RefCell::default(),
        })
    }

    fn this(&self) -> Rc<Task> {
        self.this.upgrade().expect("a task is only created inside of an `Rc`")
    }

    // ------------------------------------------------------------------ The members of the context

    pub fn model(&self) -> Option<Rc<SeriesModel>> {
        self.context.borrow().model.upgrade()
    }

    pub fn data(&self) -> Option<Rc<SeriesData>> {
        self.context.borrow().data.clone()
    }

    /// @return whether unfinished.
    pub fn perform(&self, performArgs: &PerformArgs) -> bool {
        let upTask = self.getUpstream();
        let PerformArgs { step, skip, .. } = *performArgs;

        // TODO some refactor.
        // Pull data. Must pull data each time, because context.data
        // may be updated by Series.setData.
        if let Some(upTask) = upTask.as_ref().filter(|_| self._dirty.get()) {
            let outputData = upTask.context.borrow().outputData.clone();
            let mut context = self.context.borrow_mut();
            context.data = outputData.clone();
            context.outputData = outputData;
        }

        if let Some(pipeline) = self.__pipeline.borrow().upgrade() {
            pipeline.currentTask.replace(Some(self.this()));
        }

        let mut shouldReset = false;
        if let Some(plan) = self._define.plan.as_ref().filter(|_| !skip) {
            shouldReset = plan(&self.this());
        }

        // Support sharding by mod, which changes the render sequence and makes the rendered graphic
        // elements uniformed distributed when progress, especially when moving or zooming.
        let lastModBy = normalizeModBy(self._modBy.get());
        let lastModDataCount = self._modDataCount.get().unwrap_or(0);
        let modBy = normalizeModBy(performArgs.modBy);
        let modDataCount = performArgs.modDataCount.unwrap_or(0);
        if lastModBy != modBy || lastModDataCount != modDataCount {
            shouldReset = true;
        }

        let mut forceFirstProgress = false;
        if self._dirty.get() || shouldReset {
            self._dirty.set(false);
            forceFirstProgress = self._doReset(skip);
        }

        self._modBy.set(Some(modBy));
        self._modDataCount.set(Some(modDataCount));

        let progress = self._progress.borrow().clone();
        self._dueEnd.set(match &upTask {
            Some(upTask) => upTask._outputDueEnd.get(),
            // DataTask or overallTask
            None => {
                debug_assert!(progress.is_empty() || self._define.count.is_some());
                self._define.count.as_ref().map_or(usize::MAX, |count| count(&self.this()))
            }
        });

        // Note: Stubs, that its host overall task let it has progress, has progress.
        // If no progress, pass index from upstream to downstream each time plan called.
        if !progress.is_empty() {
            let start = self._dueIndex.get();
            let end = step.map_or(usize::MAX, |step| start + step).min(self._dueEnd.get());

            if !skip && (forceFirstProgress || start < end) {
                for progress in &*progress {
                    self._doProgress(progress, start, end, modBy, modDataCount);
                }
            }

            self._dueIndex.set(end);
            // If no `outputDueEnd`, assume that output data and
            // input data is the same, so use `dueIndex` as `outputDueEnd`.
            let outputDueEnd = self._settedOutputEnd.get().unwrap_or(end);

            // ??? Can not rollback. (It can, for example when a `dataZoom` action has no target. Only upstream's
            // development build asserts that it does not.)
            self._outputDueEnd.set(outputDueEnd);
        } else {
            // (1) Some overall task has no progress.
            // (2) Stubs, that its host overall task do not let it has progress, has no progress.
            // This should always be performed so it can be passed to downstream.
            self._outputDueEnd.set(self._settedOutputEnd.get().unwrap_or(self._dueEnd.get()));
            self._dueIndex.set(self._outputDueEnd.get());
        }

        self.unfinished()
    }

    /// See `EC_TASK_DIRTY` in upstream:
    /// Task `dirty()` calls typically originate from a trigger of EC_FULL_UPDATE_CYCLE and
    /// EC_PARTIAL_UPDATE_CYCLE) (See comments in EC_CYCLE. Generally, task dirty propagates
    /// to downstream tasks.
    /// Task dirty leads to the `StageHandler['reset']` or `StageHandler['overallReset']` call,
    /// which discards the previous result and starts over the processing.
    pub fn dirty(&self) {
        self._dirty.set(true);
        if let Some(onDirty) = &self._define.onDirty {
            onDirty(&self.this());
        }
    }

    fn _doProgress(&self, progress: &TaskProgressCallback, start: usize, end: usize, modBy: f64, modDataCount: usize) {
        let iterator = TaskDataIterator::new(start, end, modBy, modDataCount as f64);
        // (With `forceFirstProgress`, a task that has set its output end can start behind the end of its data.)
        progress(&self.this(), &TaskProgressParams { start, end, count: end.saturating_sub(start), iterator });
    }

    fn _doReset(&self, skip: bool) -> bool {
        self._dueIndex.set(0);
        self._outputDueEnd.set(0);
        self._dueEnd.set(0);
        self._settedOutputEnd.set(None);

        let TaskResetCallbackReturn { forceFirstProgress, progress } = match &self._define.reset {
            Some(reset) if !skip => reset(&self.this()),
            _ => TaskResetCallbackReturn::default(),
        };

        self._progress.replace(Rc::new(progress));
        self._modBy.set(None);
        self._modDataCount.set(None);

        if let Some(downstream) = self.getDownstream() {
            downstream.dirty();
        }

        forceFirstProgress
    }

    pub fn unfinished(&self) -> bool {
        !self._progress.borrow().is_empty() && self._dueIndex.get() < self._dueEnd.get()
    }

    /// @param downTask The downstream task.
    pub fn pipe(&self, downTask: &Rc<Task>) {
        debug_assert!(!downTask._disposed.get() && !std::ptr::eq(&**downTask, self));

        // If already downstream, do not dirty downTask.
        let isDownstream = self.getDownstream().is_some_and(|downstream| Rc::ptr_eq(&downstream, downTask));
        if !isDownstream || self._dirty.get() {
            self._downstream.replace(Rc::downgrade(downTask));
            downTask._upstream.replace(self.this.clone());
            downTask.dirty();
        }
    }

    pub fn dispose(&self) {
        if self._disposed.get() {
            return;
        }

        if let Some(upstream) = self.getUpstream() {
            upstream._downstream.take();
        }
        if let Some(downstream) = self.getDownstream() {
            downstream._upstream.take();
        }

        self._dirty.set(false);
        self._disposed.set(true);
    }

    pub fn getUpstream(&self) -> Option<Rc<Task>> {
        self._upstream.borrow().upgrade()
    }

    pub fn getDownstream(&self) -> Option<Rc<Task>> {
        self._downstream.borrow().upgrade()
    }

    pub fn setOutputEnd(&self, end: usize) {
        // This only happens in dataTask, dataZoom, map, currently.
        // where dataZoom do not set end each time, but only set
        // when reset. So we should record the set end, in case
        // that the stub of dataZoom perform again and earse the
        // set end by upstream.
        self._settedOutputEnd.set(Some(end));
        self._outputDueEnd.set(end);
    }
}

struct TaskDataIterator {
    end: usize,
    current: Cell<usize>,
    modBy: f64,
    modDataCount: f64,
    winCount: f64,
}

impl TaskDataIterator {
    fn new(start: usize, end: usize, sStep: f64, sCount: f64) -> TaskDataIterator {
        TaskDataIterator { current: Cell::new(start), end, modBy: sStep, modDataCount: sCount, winCount: (sCount / sStep).ceil() }
    }

    fn next(&self) -> Option<usize> {
        if self.modBy > 1.0 && self.modDataCount > 0.0 { self.modNext() } else { self.sequentialNext() }
    }

    fn sequentialNext(&self) -> Option<usize> {
        let current = self.current.get();
        if current < self.end {
            self.current.set(current + 1);
            Some(current)
        } else {
            None
        }
    }

    fn modNext(&self) -> Option<usize> {
        let index = self.current.replace(self.current.get() + 1);
        if index >= self.end {
            return None;
        }
        let current = index as f64;
        let dataIndex = (current % self.winCount) * self.modBy + (current / self.winCount).ceil();
        if dataIndex < self.modDataCount {
            Some(dataIndex as usize)
        } else {
            // If modDataCount is smaller than data.count() (consider `appendData` case),
            // Use normal linear rendering mode.
            Some(index)
        }
    }
}
