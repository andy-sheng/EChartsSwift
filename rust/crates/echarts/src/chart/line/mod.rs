// Ported from echarts/src/chart/line/install.ts — keep in sync with upstream

pub mod helper;
pub mod lineAnimationDiff;
pub mod poly;

#[path = "LineSeries.rs"]
mod line_series;
#[path = "LineView.rs"]
mod line_view;

use crate::core::{registerLayout, registerProcessor, registerVisual, StageHandler};
use crate::core::{PRIORITY_PROCESSOR_STATISTICS, PRIORITY_VISUAL_CHART, PRIORITY_VISUAL_LAYOUT};
use crate::layout::points::pointsLayout;
use crate::processor::dataSample::dataSample;
use crate::view::registerChartView;

pub fn install() {
    registerChartView("line", || Box::<line_view::LineView>::default());
    line_series::register();

    registerLayout(PRIORITY_VISUAL_LAYOUT, pointsLayout("line", true));

    registerVisual(
        PRIORITY_VISUAL_CHART,
        StageHandler::series(Some("line"), |seriesModel, _, _, _| {
            let data = seriesModel.getData();
            // Visual coding for legend
            let mut lineStyle = seriesModel.getModel("lineStyle").getLineStyle(&[]);
            if !lineStyle.at("stroke").truthy() {
                // Fill in visual should be palette color if
                // has color callback
                lineStyle.set("stroke", data.getVisual("style").get("fill").clone());
            }
            data.setVisual("legendLineStyle", lineStyle);
        }),
    );

    // Down sample after filter
    registerProcessor(PRIORITY_PROCESSOR_STATISTICS, dataSample("line"));
}
