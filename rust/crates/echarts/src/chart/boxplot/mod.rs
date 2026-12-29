// Ported from echarts/src/chart/boxplot/install.ts — keep in sync with upstream

pub mod boxplotLayout;
pub mod boxplotTransform;
pub mod prepareBoxplotData;

#[path = "BoxplotSeries.rs"]
pub mod boxplot_series;
#[path = "BoxplotView.rs"]
mod boxplot_view;

use crate::core::{registerLayout, PRIORITY_VISUAL_LAYOUT};
use crate::data::helper::transform::registerExternalTransform;
use crate::view::registerChartView;

pub fn install() {
    boxplot_series::register();
    registerChartView(boxplot_series::SERIES_TYPE_BOXPLOT, || Box::<boxplot_view::BoxplotView>::default());
    registerLayout(PRIORITY_VISUAL_LAYOUT, boxplotLayout::boxplotLayoutStageHandler());
    registerExternalTransform("echarts:boxplot", boxplotTransform::boxplotTransform);

    boxplotLayout::registerBoxplotAxisHandlers();
}
