// Ported from echarts/src/chart/treemap/install.ts — keep in sync with upstream

pub mod treemapAction;
pub mod treemapLayout;
pub mod treemapVisual;

#[path = "Breadcrumb.rs"]
mod breadcrumb;
#[path = "TreemapSeries.rs"]
mod treemap_series;
#[path = "TreemapView.rs"]
mod treemap_view;

use crate::component::helper::interactionMutex;
use crate::core::{registerLayout, registerVisual, PRIORITY_VISUAL_CHART, PRIORITY_VISUAL_LAYOUT};
use crate::view::registerChartView;

pub use treemap_series::SERIES_TYPE_TREEMAP;

pub fn install() {
    // (upstream: `RoamController` registers the mutex action when its module loads)
    interactionMutex::install();

    treemap_series::register();
    registerChartView(SERIES_TYPE_TREEMAP, || Box::<treemap_view::TreemapView>::default());
    registerVisual(PRIORITY_VISUAL_CHART, treemapVisual::treemapVisual());
    registerLayout(PRIORITY_VISUAL_LAYOUT, treemapLayout::treemapLayout());

    treemapAction::installTreemapAction();
}
