// Ported from echarts/src/component/visualMap/visualMapAction.ts — keep in sync with upstream

use crate::core::ActionInfo;
use crate::util::model::makeQueryConditionKindA;

/// upstream: `visualMapActionInfo` and `visualMapActionHander`
pub fn visualMapAction() -> ActionInfo {
    ActionInfo::new("selectDataRange", |payload, ecModel, _api| {
        for model in ecModel.queryComponents(&makeQueryConditionKindA(payload, "visualMap", "")) {
            super::visual_map_model::setSelected(&model, payload.get("selected"));
        }
        None
    })
    .event("dataRangeSelected")
    // FIXME use updateView appears wrong
    .update("update")
}
