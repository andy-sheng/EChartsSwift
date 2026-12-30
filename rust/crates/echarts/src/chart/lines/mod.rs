// Ported from echarts/src/chart/lines/install.ts — keep in sync with upstream

pub mod linesLayout;
pub mod linesVisual;

#[path = "LinesSeries.rs"]
mod lines_series;
#[path = "LinesView.rs"]
mod lines_view;

use crate::core::{registerLayout, registerVisual, PRIORITY_VISUAL_CHART, PRIORITY_VISUAL_LAYOUT};
use crate::view::registerChartView;

pub fn install() {
    registerChartView("lines", || Box::<lines_view::LinesView>::default());
    lines_series::register();
    registerLayout(PRIORITY_VISUAL_LAYOUT, linesLayout::linesLayout());
    registerVisual(PRIORITY_VISUAL_CHART, linesVisual::linesVisual());
}
