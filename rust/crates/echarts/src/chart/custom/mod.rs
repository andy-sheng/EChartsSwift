// Ported from echarts/src/chart/custom/install.ts — keep in sync with upstream

#[path = "CustomSeries.rs"]
mod custom_series;
#[path = "CustomView.rs"]
mod custom_view;
pub mod customSeriesRegister;

pub use customSeriesRegister::registerCustomSeries;

use crate::view::registerChartView;

pub fn install() {
    registerChartView("custom", || Box::<custom_view::CustomChartView>::default());
    custom_series::register();
}
