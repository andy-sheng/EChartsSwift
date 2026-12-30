// Ported from echarts/src/chart/sankey/install.ts — keep in sync with upstream

pub mod sankeyLayout;
pub mod sankeyVisual;

#[path = "SankeySeries.rs"]
mod sankey_series;
#[path = "SankeyView.rs"]
mod sankey_view;

use crate::component::helper::interactionMutex;
use crate::component::helper::roamHelper::registerRoamActionSimply;
use crate::core::{
    registerAction, registerLayout, registerVisual, ActionInfo, PRIORITY_VISUAL_CHART, PRIORITY_VISUAL_LAYOUT,
};
use crate::util::model::makeQueryConditionKindA;
use crate::util::types::COMPONENT_MAIN_TYPE_SERIES;
use crate::view::registerChartView;

pub use sankey_series::SERIES_TYPE_SANKEY;

pub fn install() {
    // (upstream: `RoamController` registers the mutex action when its module loads)
    interactionMutex::install();

    registerChartView(SERIES_TYPE_SANKEY, || Box::<sankey_view::SankeyView>::default());
    sankey_series::register();

    registerLayout(PRIORITY_VISUAL_LAYOUT, sankeyLayout::sankeyLayoutStageHandler());
    registerVisual(PRIORITY_VISUAL_CHART, sankeyVisual::sankeyVisualStageHandler());

    registerAction(
        ActionInfo::new("dragNode", |payload, ecModel, _api| {
            let condition = makeQueryConditionKindA(payload, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_SANKEY);
            for seriesModel in ecModel.queryComponents(&condition) {
                let dataIndex = payload.get("dataIndex").to_number() as usize;
                let localPosition = [payload.get("localX").clone(), payload.get("localY").clone()];
                sankey_series::setNodePosition(&seriesModel, dataIndex, localPosition);
            }
            None
        })
        .event("dragnode")
        // here can only use 'update' now, other value is not support in echarts.
        .update("update"),
    );

    registerRoamActionSimply(COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_SANKEY);
}
