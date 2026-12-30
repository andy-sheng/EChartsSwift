// Ported from echarts/src/chart/treemap/treemapAction.ts — keep in sync with upstream

use crate::chart::helper::treeHelper::{aboveViewRoot, retrieveTargetInfo};
use crate::core::{registerAction, ActionInfo};
use crate::util::model::makeQueryConditionKindA;
use crate::util::types::COMPONENT_MAIN_TYPE_SERIES;

use super::treemap_series::{getViewRoot, resetViewRoot, treemapSeriesState, SERIES_TYPE_TREEMAP};

const actionTypes: [&str; 3] = ["treemapZoomToNode", "treemapRender", "treemapMove"];

/// The payload types whose target node is retrieved
pub(super) const TARGET_PAYLOAD_TYPES: [&str; 2] = ["treemapZoomToNode", "treemapRootToNode"];

pub fn installTreemapAction() {
    for type_ in actionTypes {
        registerAction(ActionInfo::new(type_, |_payload, _ecModel, _api| None).update("updateView"));
    }

    registerAction(
        ActionInfo::new("treemapRootToNode", |payload, ecModel, _api| {
            let mut event = payload.as_object().cloned().unwrap_or_default();

            let condition = makeQueryConditionKindA(payload, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_TREEMAP);
            for model in ecModel.queryComponents(&condition) {
                if let Some(targetNode) = retrieveTargetInfo(payload, &TARGET_PAYLOAD_TYPES, &model) {
                    let originViewRoot = getViewRoot(&model);
                    let direction = if aboveViewRoot(&originViewRoot, &targetNode) { "rollUp" } else { "drillDown" };
                    // (Upstream sets `payload.direction`, which the view reads and the event has as well.)
                    event.set("direction", direction);
                    resetViewRoot(&model, Some(targetNode));
                }
                treemapSeriesState(&model).rootToNodeDirection.replace(event.at("direction").clone());
            }

            Some(event)
        })
        .update("updateView"),
    );
}
