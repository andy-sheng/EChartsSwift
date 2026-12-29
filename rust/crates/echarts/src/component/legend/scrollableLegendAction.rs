// Ported from echarts/src/component/legend/scrollableLegendAction.ts — keep in sync with upstream

use super::scrollableLegendModel::setScrollDataIndex;
use crate::core::{registerAction, ActionInfo};
use crate::util::model::makeQueryConditionKindA;

pub fn installScrollableLegendAction() {
    let action = ActionInfo::new("legendScroll", |payload, ecModel, _| {
        let scrollDataIndex = payload.get("scrollDataIndex");

        if !scrollDataIndex.is_nullish() {
            for legendModel in ecModel.queryComponents(&makeQueryConditionKindA(payload, "legend", "scroll")) {
                setScrollDataIndex(&legendModel, scrollDataIndex);
            }
        }
        None
    });
    registerAction(action.event("legendscroll"));
}
