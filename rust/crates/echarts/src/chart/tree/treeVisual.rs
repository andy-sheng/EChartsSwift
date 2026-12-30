// Ported from echarts/src/chart/tree/treeVisual.ts — keep in sync with upstream

use std::rc::Rc;

use crate::core::StageHandler;
use crate::model::GlobalModel;
use crate::util::model::createSimpleOverallStageHandler;

use super::tree_series::SERIES_TYPE_TREE;

pub fn treeVisualStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_TREE, |ecModel, _api, _payload| treeVisual(ecModel))
}

fn treeVisual(ecModel: &Rc<GlobalModel>) {
    ecModel.eachSeriesByType(SERIES_TYPE_TREE, |seriesModel, _| {
        let data = seriesModel.getData();
        let tree = data.tree().expect("the data of a tree series hosts a tree");
        tree.eachNodeSimply(|node| {
            // (A filtered node has no element that could use the visual.)
            let Some(model) = node.getModel() else { return };
            // TODO Optimize
            let style = model.getModel("itemStyle").getItemStyle(&[], None);
            data.updateItemVisual(node.dataIndex.get() as usize, "style", |existsStyle| existsStyle.extend(&style));
        });
    });
}
