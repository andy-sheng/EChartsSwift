// Ported from echarts/src/component/legend/legendFilter.ts — keep in sync with upstream

use super::isSelected;
use crate::core::StageHandler;

pub fn legendFilterStageHandler() -> StageHandler {
    StageHandler::overall(|ecModel, _, _| {
        let mut legendModels = Vec::new();
        ecModel.eachComponent("legend", |legendModel, _| legendModels.push(legendModel.clone()));
        if !legendModels.is_empty() {
            ecModel.filterSeries(|series, _| {
                // If in any legend component the status is not selected.
                // Because in legend series is assumed selected when it is not in the legend data.
                let name = series.name().into();
                legendModels.iter().all(|legendModel| isSelected(legendModel, &name))
            });
        }
    })
}
