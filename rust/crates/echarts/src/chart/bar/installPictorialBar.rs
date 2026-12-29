// Ported from echarts/src/chart/bar/installPictorialBar.ts — keep in sync with upstream

use super::{pictorial_bar_series, pictorial_bar_view};
use crate::core::{registerLayout, PRIORITY_VISUAL_LAYOUT, PRIORITY_VISUAL_PROGRESSIVE_LAYOUT};
use crate::layout::barCommon::SERIES_TYPE_PICTORIAL_BAR;
use crate::layout::barGrid::{createCrossSeriesLayoutHandler, createProgressiveLayout, registerBarGridAxisHandlers};
use crate::view::registerChartView;

pub fn install() {
    registerChartView(SERIES_TYPE_PICTORIAL_BAR, || Box::<pictorial_bar_view::PictorialBarView>::default());
    pictorial_bar_series::register();

    registerLayout(PRIORITY_VISUAL_LAYOUT, createCrossSeriesLayoutHandler(SERIES_TYPE_PICTORIAL_BAR));
    // Do layout after other overall layout, which can prepare some information.
    registerLayout(PRIORITY_VISUAL_PROGRESSIVE_LAYOUT, createProgressiveLayout(SERIES_TYPE_PICTORIAL_BAR));

    registerBarGridAxisHandlers();
}
