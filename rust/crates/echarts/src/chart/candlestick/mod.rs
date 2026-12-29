// Ported from echarts/src/chart/candlestick/install.ts — keep in sync with upstream

pub mod candlestickLayout;
pub mod candlestickVisual;
pub mod preprocessor;

#[path = "CandlestickSeries.rs"]
pub mod candlestick_series;
#[path = "CandlestickView.rs"]
mod candlestick_view;

use crate::core::{registerLayout, registerVisual, PRIORITY_VISUAL_CHART, PRIORITY_VISUAL_LAYOUT};
use crate::view::registerChartView;

pub fn install() {
    registerChartView(candlestick_series::SERIES_TYPE_CANDLESTICK, || {
        Box::<candlestick_view::CandlestickView>::default()
    });
    candlestick_series::register();
    crate::extension::registerPreprocessor(preprocessor::candlestickPreprocessor);
    registerVisual(PRIORITY_VISUAL_CHART, candlestickVisual::candlestickVisual());
    registerLayout(PRIORITY_VISUAL_LAYOUT, candlestickLayout::candlestickLayout());

    candlestickLayout::registerCandlestickAxisHandlers();
}
