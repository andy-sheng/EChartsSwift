// Ported from echarts/src/chart/effectScatter/install.ts — keep in sync with upstream

#[path = "EffectScatterSeries.rs"]
mod effect_scatter_series;
#[path = "EffectScatterView.rs"]
mod effect_scatter_view;

use crate::core::{registerLayout, PRIORITY_VISUAL_LAYOUT};
use crate::layout::points::pointsLayout;
use crate::view::registerChartView;

pub fn install() {
    registerChartView("effectScatter", || Box::<effect_scatter_view::EffectScatterView>::default());
    effect_scatter_series::register();

    registerLayout(PRIORITY_VISUAL_LAYOUT, pointsLayout("effectScatter", false));
}
