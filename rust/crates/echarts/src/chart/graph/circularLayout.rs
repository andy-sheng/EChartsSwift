// Ported from echarts/src/chart/graph/circularLayout.ts — keep in sync with upstream

use super::circularLayoutHelper::{circularLayout, BasedOn};
use super::graph_series::SERIES_TYPE_GRAPH;
use crate::core::StageHandler;
use crate::util::model::createSimpleOverallStageHandler;

pub fn graphCircularLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_GRAPH, |ecModel, _, _| {
        ecModel.eachSeriesByType(SERIES_TYPE_GRAPH, |seriesModel, _| {
            if seriesModel.get("layout").is("circular") {
                circularLayout(seriesModel, BasedOn::SymbolSize, None);
            }
        });
    })
}
