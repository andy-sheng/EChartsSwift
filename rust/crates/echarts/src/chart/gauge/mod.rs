// Ported from echarts/src/chart/gauge/install.ts — keep in sync with upstream

#[path = "GaugeSeries.rs"]
mod gauge_series;
#[path = "GaugeView.rs"]
mod gauge_view;
#[path = "PointerPath.rs"]
mod pointer_path;

use crate::view::registerChartView;

pub use gauge_series::SERIES_TYPE_GAUGE;

pub fn install() {
    registerChartView(SERIES_TYPE_GAUGE, || Box::<gauge_view::GaugeView>::default());
    gauge_series::register();
}
