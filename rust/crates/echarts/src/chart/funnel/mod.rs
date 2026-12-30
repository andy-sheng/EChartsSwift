// Ported from echarts/src/chart/funnel/install.ts — keep in sync with upstream

pub mod funnelLayout;

#[path = "FunnelSeries.rs"]
mod funnel_series;
#[path = "FunnelView.rs"]
mod funnel_view;

use crate::core::{registerLayout, registerProcessor, PRIORITY_PROCESSOR_DEFAULT, PRIORITY_VISUAL_LAYOUT};
use crate::processor::dataFilter::dataFilter;
use crate::view::registerChartView;

pub use funnel_series::SERIES_TYPE_FUNNEL;

pub fn install() {
    registerChartView(SERIES_TYPE_FUNNEL, || Box::<funnel_view::FunnelView>::default());
    funnel_series::register();
    registerLayout(PRIORITY_VISUAL_LAYOUT, funnelLayout::funnelLayoutStageHandler());
    registerProcessor(PRIORITY_PROCESSOR_DEFAULT, dataFilter(SERIES_TYPE_FUNNEL));
}
