// Ported from echarts/src/chart/pie/install.ts — keep in sync with upstream

pub mod labelLayout;
pub mod pieLayout;

#[path = "PieSeries.rs"]
mod pie_series;
#[path = "PieView.rs"]
mod pie_view;

use crate::core::{registerLayout, registerProcessor, PRIORITY_PROCESSOR_DEFAULT, PRIORITY_VISUAL_LAYOUT};
use crate::legacy::dataSelectAction::createLegacyDataSelectAction;
use crate::processor::dataFilter::dataFilter;
use crate::processor::negativeDataFilter::negativeDataFilter;
use crate::view::registerChartView;

pub use pie_series::SERIES_TYPE_PIE;

pub fn install() {
    registerChartView(SERIES_TYPE_PIE, || Box::<pie_view::PieView>::default());
    pie_series::register();

    createLegacyDataSelectAction(SERIES_TYPE_PIE);

    registerLayout(PRIORITY_VISUAL_LAYOUT, pieLayout::pieLayoutStageHandler());
    registerProcessor(PRIORITY_PROCESSOR_DEFAULT, dataFilter(SERIES_TYPE_PIE));
    registerProcessor(PRIORITY_PROCESSOR_DEFAULT, negativeDataFilter(SERIES_TYPE_PIE));
}
