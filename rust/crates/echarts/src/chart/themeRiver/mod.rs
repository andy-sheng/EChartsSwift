// Ported from echarts/src/chart/themeRiver/install.ts — keep in sync with upstream

pub mod themeRiverLayout;

#[path = "ThemeRiverSeries.rs"]
mod theme_river_series;
#[path = "ThemeRiverView.rs"]
mod theme_river_view;

use crate::core::{registerLayout, registerProcessor, PRIORITY_PROCESSOR_DEFAULT, PRIORITY_VISUAL_LAYOUT};
use crate::processor::dataFilter::dataFilter;
use crate::view::registerChartView;

pub use theme_river_series::SERIES_TYPE_THEME_RIVER;

pub fn install() {
    registerChartView(SERIES_TYPE_THEME_RIVER, || Box::<theme_river_view::ThemeRiverView>::default());
    theme_river_series::register();

    registerLayout(PRIORITY_VISUAL_LAYOUT, themeRiverLayout::themeRiverLayoutStageHandler());
    registerProcessor(PRIORITY_PROCESSOR_DEFAULT, dataFilter(SERIES_TYPE_THEME_RIVER));
}
