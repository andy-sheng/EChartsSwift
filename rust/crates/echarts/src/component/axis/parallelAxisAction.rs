// Ported from echarts/src/component/axis/parallelAxisAction.ts — keep in sync with upstream

use crate::coord::parallel::{setActiveIntervals, setAxisExpand};
use crate::core::{registerAction, ActionInfo};
use crate::util::model::makeQueryConditionKindA;

pub fn installParallelActions() {
    registerAction(
        ActionInfo::new("axisAreaSelect", |payload, ecModel, _| {
            for parallelAxisModel in ecModel.queryComponents(&makeQueryConditionKindA(payload, "parallelAxis", "")) {
                setActiveIntervals(&parallelAxisModel, payload.get("intervals"));
            }
            None
        })
        .event("axisAreaSelected"), // update: 'updateVisual'
    );

    // @payload
    registerAction(ActionInfo::new("parallelAxisExpand", |payload, ecModel, _| {
        for parallelModel in ecModel.queryComponents(&makeQueryConditionKindA(payload, "parallel", "")) {
            setAxisExpand(&parallelModel, payload);
        }
        None
    }));
}
