// Ported from echarts/src/core/lifecycle.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::Value;

use super::{Api, ECharts};
use crate::model::{GlobalModel, SeriesModel};

#[derive(Clone, Default)]
pub struct UpdateLifecycleParams {
    pub updatedSeries: Vec<Rc<SeriesModel>>,

    /// If this update is from setOption and option is changed.
    pub optionChanged: bool,

    /// Specify series to transition in this setOption.
    ///
    /// upstream: `UpdateLifecycleTransitionOpt`
    pub seriesTransition: Value,

    /// This is a later frame of a progressive rendering. Nothing has changed but the elements of `eachRendered`.
    ///
    /// Upstream does not pass it on, and goes through all elements again.
    pub remain: bool,
}

/// upstream: `keyof LifecycleEvents`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleEvent {
    CoordsysAftercreate,
    SeriesBeforeupdate,
    SeriesLayoutlabels,
    SeriesTransition,
    SeriesAfterupdate,
    Afterupdate,
}

type UpdateHandler = fn(&Rc<GlobalModel>, &Api, &UpdateLifecycleParams);

thread_local! {
    static updateHandlers: RefCell<Vec<(LifecycleEvent, UpdateHandler)>> = const { RefCell::new(Vec::new()) };
    static initHandlers: RefCell<Vec<fn(&Rc<ECharts>)>> = const { RefCell::new(Vec::new()) };
}

pub fn registerUpdateLifecycle(name: LifecycleEvent, cb: UpdateHandler) {
    updateHandlers.with_borrow_mut(|handlers| handlers.push((name, cb)));
}

/// Register postIniter: the event `afterinit`
pub fn registerPostInit(postInitFunc: fn(&Rc<ECharts>)) {
    initHandlers.with_borrow_mut(|handlers| handlers.push(postInitFunc));
}

/// Register postUpdater: the event `afterupdate`
pub fn registerPostUpdate(postUpdateFunc: UpdateHandler) {
    registerUpdateLifecycle(LifecycleEvent::Afterupdate, postUpdateFunc);
}

pub(super) fn trigger(name: LifecycleEvent, ecModel: &Rc<GlobalModel>, api: &Api, params: &UpdateLifecycleParams) {
    for (event, handler) in updateHandlers.with_borrow(Clone::clone) {
        if event == name {
            handler(ecModel, api, params);
        }
    }
}

pub(super) fn triggerAfterInit(chart: &Rc<ECharts>) {
    initHandlers.with_borrow(Clone::clone).iter().for_each(|handler| handler(chart));
}
