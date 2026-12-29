// Ported from echarts/src/chart/parallel/install.ts — keep in sync with upstream

mod parallelVisual;

#[path = "ParallelSeries.rs"]
mod parallel_series;
#[path = "ParallelView.rs"]
mod parallel_view;

use crate::core::{registerVisual, PRIORITY_VISUAL_BRUSH};
use crate::view::registerChartView;

pub use parallel_series::{getRawIndicesByActiveState, SERIES_TYPE_PARALLEL};

pub fn install() {
    crate::extension::install(&[crate::component::parallel::install]);

    registerChartView(SERIES_TYPE_PARALLEL, || Box::<parallel_view::ParallelView>::default());
    parallel_series::register();

    registerVisual(PRIORITY_VISUAL_BRUSH, parallelVisual::parallelVisual());
}
