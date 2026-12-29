// Ported from echarts/src/chart/bar/install.ts — keep in sync with upstream

#[path = "BarSeries.rs"]
mod bar_series;
#[path = "BarView.rs"]
mod bar_view;
#[path = "BaseBarSeries.rs"]
pub mod base_bar_series;
pub mod installPictorialBar;
#[path = "PictorialBarSeries.rs"]
mod pictorial_bar_series;
#[path = "PictorialBarView.rs"]
mod pictorial_bar_view;

use jsvalue::Value;

use crate::core::{registerAction, registerLayout, registerProcessor, ActionInfo};
use crate::core::{PRIORITY_PROCESSOR_STATISTICS, PRIORITY_VISUAL_LAYOUT, PRIORITY_VISUAL_PROGRESSIVE_LAYOUT};
use crate::layout::barCommon::SERIES_TYPE_BAR;
use crate::layout::barGrid::{createCrossSeriesLayoutHandler, createProgressiveLayout, registerBarGridAxisHandlers};
use crate::processor::dataSample::dataSample;
use crate::util::model::makeQueryConditionKindA;
use crate::view::registerChartView;

pub fn install() {
    registerChartView(SERIES_TYPE_BAR, || Box::<bar_view::BarView>::default());
    bar_series::register();

    registerLayout(PRIORITY_VISUAL_LAYOUT, createCrossSeriesLayoutHandler(SERIES_TYPE_BAR));
    // Do layout after other overall layout, which can prepare some information.
    registerLayout(PRIORITY_VISUAL_PROGRESSIVE_LAYOUT, createProgressiveLayout(SERIES_TYPE_BAR));

    // Down sample after filter
    registerProcessor(PRIORITY_PROCESSOR_STATISTICS, dataSample(SERIES_TYPE_BAR));

    // @payload
    // @property {string} [componentType=series]
    // @property {number} [dx]
    // @property {number} [dy]
    // @property {number} [zoom]
    // @property {number} [originX]
    // @property {number} [originY]
    let changeAxisOrder = ActionInfo::new("changeAxisOrder", |payload, ecModel, _| {
        let componentType = payload.get("componentType").clone().or_falsy("series").to_js_string();
        let componentModels = ecModel.queryComponents(&makeQueryConditionKindA(payload, &componentType, ""));

        if let Some(ordinalNumbers) = payload.get("sortInfo").get("ordinalNumbers").as_array() {
            let ordinalNumbers: Vec<f64> = ordinalNumbers.iter().map(Value::to_number).collect();
            for axis in componentModels.iter().filter_map(|componentModel| componentModel.axis()) {
                axis.setCategorySortInfo(&ordinalNumbers);
            }
        }
        None
    });
    registerAction(changeAxisOrder.event("changeAxisOrder").update("update"));

    registerBarGridAxisHandlers();
}
