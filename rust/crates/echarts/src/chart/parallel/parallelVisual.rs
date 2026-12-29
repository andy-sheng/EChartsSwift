// Ported from echarts/src/chart/parallel/parallelVisual.ts — keep in sync with upstream

use super::SERIES_TYPE_PARALLEL;
use crate::coord::parallel::{parallelOf, ParallelActiveState};
use crate::core::StageHandler;

const opacityAccessPath: [&str; 2] = ["lineStyle", "opacity"];

pub fn parallelVisual() -> StageHandler {
    StageHandler::series(Some(SERIES_TYPE_PARALLEL), |seriesModel, _, _, _| {
        let Some(coordSys) = parallelOf(seriesModel) else { return };

        let normal = seriesModel.get(opacityAccessPath);
        let active = seriesModel.get("activeOpacity");
        let inactive = seriesModel.get("inactiveOpacity");

        let data = seriesModel.getData();
        let progress = |activeState, dataIndex| {
            let mut opacity = match activeState {
                ParallelActiveState::Normal => normal.clone(),
                ParallelActiveState::Active => active.clone(),
                ParallelActiveState::Inactive => inactive.clone(),
            };
            if activeState == ParallelActiveState::Normal && data.hasItemOption.get() {
                let itemOpacity = data.getItemModel(dataIndex).getIgnoreParent(opacityAccessPath);
                if !itemOpacity.is_nullish() {
                    opacity = itemOpacity;
                }
            }
            data.updateItemVisual(dataIndex, "style", |existsStyle| existsStyle.set("opacity", opacity));
        };
        coordSys.eachActiveState(&data, progress, None, None);
    })
}
