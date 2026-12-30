// Ported from echarts/src/processor/negativeDataFilter.ts — keep in sync with upstream

use crate::core::StageHandler;

pub fn negativeDataFilter(seriesType: &'static str) -> StageHandler {
    StageHandler::series(Some(seriesType), |seriesModel, _, _, _| {
        let data = seriesModel.getData();
        if let Some(valueDim) = data.mapDimension("value") {
            // handle negative value condition
            data.filterSelf(&[valueDim], |curValue, _| curValue[0] >= 0.0 || curValue[0].is_nan());
        }
    })
}
