// Ported from echarts/src/chart/sunburst/sunburstAction.ts — keep in sync with upstream
//! Sunburst action

use crate::chart::helper::treeHelper::{aboveViewRoot, retrieveTargetInfo};
use crate::core::{registerAction, ActionInfo};
use crate::util::model::makeQueryConditionKindA;
use crate::util::types::COMPONENT_MAIN_TYPE_SERIES;

use super::sunburst_series::{getViewRoot, resetViewRoot, SERIES_TYPE_SUNBURST};

pub const ROOT_TO_NODE_ACTION: &str = "sunburstRootToNode";

const HIGHLIGHT_ACTION: &str = "sunburstHighlight";

const UNHIGHLIGHT_ACTION: &str = "sunburstUnhighlight";

pub fn installSunburstAction() {
    registerAction(
        ActionInfo::new(ROOT_TO_NODE_ACTION, |payload, ecModel, _api| {
            let mut event = payload.as_object().cloned().unwrap_or_default();

            let condition = makeQueryConditionKindA(payload, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_SUNBURST);
            for model in ecModel.queryComponents(&condition) {
                if let Some(targetNode) = retrieveTargetInfo(payload, &[ROOT_TO_NODE_ACTION], &model) {
                    let originViewRoot = getViewRoot(&model);
                    let direction = if aboveViewRoot(&originViewRoot, &targetNode) { "rollUp" } else { "drillDown" };
                    // (Upstream sets `payload.direction`, which the event has as well.)
                    event.set("direction", direction);
                    resetViewRoot(&model, Some(targetNode));
                }
            }

            Some(event)
        })
        .update("updateView"),
    );

    registerAction(
        ActionInfo::new(HIGHLIGHT_ACTION, |payload, ecModel, api| {
            // Clone
            let mut newPayload = payload.as_object().cloned().unwrap_or_default();

            let condition = makeQueryConditionKindA(payload, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_SUNBURST);
            for model in ecModel.queryComponents(&condition) {
                if let Some(targetNode) = retrieveTargetInfo(payload, &[HIGHLIGHT_ACTION], &model) {
                    newPayload.set("dataIndex", targetNode.dataIndex.get() as f64);
                }
            }

            // Fast forward action
            newPayload.set("type", "highlight");
            api.dispatchAction(newPayload.into());

            None
        })
        .update("none"),
    );

    registerAction(
        ActionInfo::new(UNHIGHLIGHT_ACTION, |payload, _ecModel, api| {
            let mut newPayload = payload.as_object().cloned().unwrap_or_default();

            newPayload.set("type", "downplay");
            api.dispatchAction(newPayload.into());

            None
        })
        .update("updateView"),
    );
}
