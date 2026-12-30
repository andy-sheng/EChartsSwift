// Ported from echarts/src/processor/dataFilter.ts — keep in sync with upstream

use jsvalue::Str;

use crate::component::legend::isSelected;
use crate::core::StageHandler;

pub fn dataFilter(seriesType: &'static str) -> StageHandler {
    StageHandler::series(Some(seriesType), |seriesModel, ecModel, _, _| {
        let mut legendModels = Vec::new();
        ecModel.eachComponent("legend", |legendModel, _| legendModels.push(legendModel.clone()));
        if legendModels.is_empty() {
            return;
        }
        let data = seriesModel.getData();
        // If in any legend component the status is not selected.
        let isShown: Vec<bool> = (0..data.count())
            .map(|idx| {
                let name = data.getName(idx).into();
                legendModels.iter().all(|legendModel| isSelected(legendModel, &name))
            })
            .collect();
        data.filterSelf::<Str>(&[], |_, idx| isShown[idx]);
    })
}
