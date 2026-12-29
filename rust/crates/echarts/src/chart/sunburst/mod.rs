// Ported from echarts/src/chart/sunburst/install.ts — keep in sync with upstream

pub mod sunburstAction;
pub mod sunburstLayout;
pub mod sunburstVisual;

#[path = "SunburstPiece.rs"]
mod sunburst_piece;
#[path = "SunburstSeries.rs"]
mod sunburst_series;
#[path = "SunburstView.rs"]
mod sunburst_view;

use crate::core::{registerLayout, registerVisual, PRIORITY_VISUAL_CHART, PRIORITY_VISUAL_LAYOUT};
use crate::view::registerChartView;

pub use sunburst_series::SERIES_TYPE_SUNBURST;

pub fn install() {
    registerChartView(SERIES_TYPE_SUNBURST, || Box::<sunburst_view::SunburstView>::default());
    sunburst_series::register();
    registerLayout(PRIORITY_VISUAL_LAYOUT, sunburstLayout::sunburstLayoutStageHandler());
    registerVisual(PRIORITY_VISUAL_CHART, sunburstVisual::sunburstVisualStageHandler());
    sunburstAction::installSunburstAction();
}
