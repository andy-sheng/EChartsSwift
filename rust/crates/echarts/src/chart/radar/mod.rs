// Ported from echarts/src/chart/radar/install.ts — keep in sync with upstream

mod backwardCompat;
mod radarLayout;

#[path = "RadarSeries.rs"]
mod radar_series;
#[path = "RadarView.rs"]
mod radar_view;

use crate::core::{registerLayout, registerProcessor, PRIORITY_PROCESSOR_DEFAULT, PRIORITY_VISUAL_LAYOUT};
use crate::extension::registerPreprocessor;
use crate::processor::dataFilter::dataFilter;
use crate::view::registerChartView;

pub use radar_series::SERIES_TYPE_RADAR;

pub fn install() {
    crate::extension::install(&[crate::component::radar::install]);

    registerChartView(SERIES_TYPE_RADAR, || Box::<radar_view::RadarView>::default());
    radar_series::register();

    registerLayout(PRIORITY_VISUAL_LAYOUT, radarLayout::radarLayoutStageHandler());
    registerProcessor(PRIORITY_PROCESSOR_DEFAULT, dataFilter("radar"));
    registerPreprocessor(backwardCompat::radarBackwardCompat);
}
