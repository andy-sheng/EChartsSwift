// Ported from echarts/src/chart/graph/simpleLayout.ts — keep in sync with upstream

use jsvalue::Str;

use super::graphHelper::pointToLayout;
use super::graph_series::{getGraph, SERIES_TYPE_GRAPH};
use super::simpleLayoutHelper::{simpleLayout, simpleLayoutEdge};
use crate::core::StageHandler;
use crate::model::SeriesModel;
use crate::util::model::createSimpleOverallStageHandler;

pub fn graphSimpleLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_GRAPH, |ecModel, _, _| {
        ecModel.eachSeriesByType(SERIES_TYPE_GRAPH, |seriesModel, _| graphSimpleLayout(seriesModel));
    })
}

fn graphSimpleLayout(seriesModel: &SeriesModel) {
    let layout = seriesModel.get("layout");
    match seriesModel.coordinateSystem().filter(|coordSys| coordSys.type_() != "view") {
        Some(coordSys) => {
            let data = seriesModel.getData();

            let dimensions: Vec<Str> =
                coordSys.dimensions().iter().flat_map(|coordDim| data.mapDimensionsAll(coordDim)).collect();

            for dataIndex in 0..data.count() {
                let value = data.getValues(&dimensions, dataIndex);
                let hasValue = value.iter().any(|val| !val.to_number().is_nan());
                let point = if hasValue {
                    coordSys.dataToPoint(&value, false)
                } else {
                    // Also {Array.<number>}, not undefined to avoid if...else... statement
                    [f64::NAN; 2]
                };
                data.setItemLayout(dataIndex, pointToLayout(point));
            }

            simpleLayoutEdge(&getGraph(seriesModel), seriesModel);
        }
        None if !layout.truthy() || layout.is("none") => simpleLayout(seriesModel),
        None => {}
    }
}
