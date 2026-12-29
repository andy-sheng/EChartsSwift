// Ported from echarts/src/chart/tree/install.ts — keep in sync with upstream

pub mod layoutHelper;
pub mod traversalHelper;
pub mod treeAction;
pub mod treeLayout;
pub mod treeVisual;

#[path = "TreeSeries.rs"]
mod tree_series;
#[path = "TreeView.rs"]
mod tree_view;

use crate::component::helper::interactionMutex;
use crate::core::{registerLayout, registerVisual, StageHandler, PRIORITY_VISUAL_CHART, PRIORITY_VISUAL_LAYOUT};
use crate::view::registerChartView;

pub use tree_series::SERIES_TYPE_TREE;

pub fn install() {
    // (upstream: `RoamController` registers the mutex action when its module loads)
    interactionMutex::install();

    registerChartView(SERIES_TYPE_TREE, || Box::<tree_view::TreeView>::default());
    tree_series::register();
    registerLayout(
        PRIORITY_VISUAL_LAYOUT,
        StageHandler::overall(|ecModel, api, _payload| treeLayout::treeLayout(ecModel, api)),
    );
    registerVisual(PRIORITY_VISUAL_CHART, treeVisual::treeVisualStageHandler());

    treeAction::installTreeAction();
}
