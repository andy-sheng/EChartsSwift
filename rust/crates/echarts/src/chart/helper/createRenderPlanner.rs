// Ported from echarts/src/chart/helper/createRenderPlanner.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::core::StageHandlerPlan;
use crate::model::SeriesModel;

/// What each planner has seen last of a series. upstream: `inner(seriesModel)` of each planner
#[derive(Default)]
struct RenderPlannerState {
    /// id of the planner -> `large`, `progressiveRender`
    fields: RefCell<HashMap<usize, [bool; 2]>>,
}

thread_local!(static NEXT_ID: Cell<usize> = const { Cell::new(0) });

/// @return {string} If large mode changed, return string 'reset';
pub fn createRenderPlanner() -> StageHandlerPlan {
    let id = NEXT_ID.replace(NEXT_ID.get() + 1);

    Rc::new(move |seriesModel: &Rc<SeriesModel>| {
        // FIXME: if the planner works on a filtered series, `pipelineContext` does not
        // exists. See #11611 . Probably we need to modify this structure, see the comment
        // on `performRawSeries` in `Schedular.js`.
        let pipelineContext = seriesModel.series.pipelineContext.get();
        let current = [pipelineContext.large, pipelineContext.progressiveRender];

        let state = seriesModel.inner::<RenderPlannerState>();
        let original = state.fields.borrow_mut().insert(id, current).unwrap_or_default();

        // else no need to reset
        original != current
    })
}
