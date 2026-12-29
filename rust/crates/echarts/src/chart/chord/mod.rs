// Ported from echarts/src/chart/chord/install.ts — keep in sync with upstream

pub mod chordLayout;

#[path = "ChordEdge.rs"]
mod chord_edge;
#[path = "ChordPiece.rs"]
mod chord_piece;
#[path = "ChordSeries.rs"]
mod chord_series;
#[path = "ChordView.rs"]
mod chord_view;

use crate::core::{registerLayout, registerProcessor, PRIORITY_PROCESSOR_DEFAULT, PRIORITY_VISUAL_POST_CHART_LAYOUT};
use crate::processor::dataFilter::dataFilter;
use crate::view::registerChartView;

pub use chord_series::SERIES_TYPE_CHORD;

pub fn install() {
    registerChartView(SERIES_TYPE_CHORD, || Box::<chord_view::ChordView>::default());
    chord_series::register();

    registerLayout(PRIORITY_VISUAL_POST_CHART_LAYOUT, chordLayout::chordCircularLayoutStageHandler());
    // Add data filter processor
    registerProcessor(PRIORITY_PROCESSOR_DEFAULT, dataFilter(SERIES_TYPE_CHORD));
}
