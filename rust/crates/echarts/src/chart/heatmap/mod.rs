// Ported from echarts/src/chart/heatmap/install.ts — keep in sync with upstream

#[path = "HeatmapLayer.rs"]
mod heatmap_layer;
#[path = "HeatmapSeries.rs"]
mod heatmap_series;
#[path = "HeatmapView.rs"]
mod heatmap_view;

pub use heatmap_layer::{ColorFuncs, HeatmapLayer};

use crate::view::registerChartView;

pub fn install() {
    registerChartView("heatmap", || Box::<heatmap_view::HeatmapView>::default());
    heatmap_series::register();
}
