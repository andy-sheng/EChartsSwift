// Ported from echarts/src/chart/tree/treeAction.ts — keep in sync with upstream

use crate::component::helper::roamHelper::registerRoamActionSimply;
use crate::core::{registerAction, ActionInfo};
use crate::util::model::makeQueryConditionKindA;
use crate::util::types::COMPONENT_MAIN_TYPE_SERIES;

use super::tree_series::SERIES_TYPE_TREE;

pub fn installTreeAction() {
    registerAction(
        ActionInfo::new("treeExpandAndCollapse", |payload, ecModel, _api| {
            let condition = makeQueryConditionKindA(payload, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_TREE);
            for seriesModel in ecModel.queryComponents(&condition) {
                let dataIndex = payload.get("dataIndex").to_number() as usize;
                let tree = seriesModel.getData().tree().expect("the data of a tree series hosts a tree");
                if let Some(node) = tree.getNodeByDataIndex(dataIndex) {
                    node.isExpand.set(!node.isExpand.get());
                }
            }
            None
        })
        .event("treeExpandAndCollapse"),
    );

    registerRoamActionSimply(COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_TREE);
}
