// Ported from echarts/src/chart/scatter/install.ts — keep in sync with upstream

pub mod jitterLayout;

#[path = "ScatterSeries.rs"]
mod scatter_series;
#[path = "ScatterView.rs"]
mod scatter_view;

use crate::core::{registerLayout, PRIORITY_VISUAL_LAYOUT, PRIORITY_VISUAL_POST_CHART_LAYOUT};
use crate::layout::points::pointsLayout;
use crate::view::registerChartView;

pub fn install() {
    // In case developer forget to include grid component
    crate::extension::install(&[crate::component::grid::installSimple]);

    scatter_series::register();

    registerChartView("scatter", || Box::<scatter_view::ScatterView>::default());

    registerLayout(PRIORITY_VISUAL_LAYOUT, pointsLayout("scatter", false));
}

pub fn installScatterJitter() {
    registerLayout(PRIORITY_VISUAL_POST_CHART_LAYOUT, jitterLayout::jitterLayout());
}
