// Ported from echarts/src/chart/candlestick/candlestickVisual.ts — keep in sync with upstream

use jsvalue::Value;

use super::candlestick_series::SERIES_TYPE_CANDLESTICK;
use crate::chart::helper::createRenderPlanner::createRenderPlanner;
use crate::core::{StageHandler, StageHandlerProgressExecutor};
use crate::model::Model;

const positiveBorderColorQuery: [&str; 2] = ["itemStyle", "borderColor"];
const negativeBorderColorQuery: [&str; 2] = ["itemStyle", "borderColor0"];
const dojiBorderColorQuery: [&str; 2] = ["itemStyle", "borderColorDoji"];
const positiveColorQuery: [&str; 2] = ["itemStyle", "color"];
const negativeColorQuery: [&str; 2] = ["itemStyle", "color0"];

pub fn getColor(sign: f64, model: &Model) -> Value {
    model.get(if sign > 0.0 { positiveColorQuery } else { negativeColorQuery })
}

pub fn getBorderColor(sign: f64, model: &Model) -> Value {
    model.get(if sign == 0.0 {
        dojiBorderColorQuery
    } else if sign > 0.0 {
        positiveBorderColorQuery
    } else {
        negativeBorderColorQuery
    })
}

pub fn candlestickVisual() -> StageHandler {
    // For legend.
    StageHandler::series(Some(SERIES_TYPE_CANDLESTICK), |seriesModel, ecModel, _, _| {
        // Only visible series has each data be visual encoded
        if ecModel.isSeriesFiltered(seriesModel) {
            return None;
        }

        let isLargeRender = seriesModel.series.pipelineContext.get().large;
        (!isLargeRender).then(|| {
            StageHandlerProgressExecutor::progress(|params, data| {
                while let Some(dataIndex) = params.next() {
                    let itemModel = data.getItemModel(dataIndex);
                    let sign = data.getItemLayout(dataIndex).get("sign").to_number();

                    let mut style = itemModel.getItemStyle(&[], None);
                    style.set("fill", getColor(sign, &itemModel));
                    let stroke = getBorderColor(sign, &itemModel).or_falsy(style.at("fill").clone());
                    style.set("stroke", stroke);

                    data.updateItemVisual(dataIndex, "style", |existsStyle| existsStyle.extend(&style));
                }
            })
        })
    })
    .plan(createRenderPlanner())
    .performRawSeries()
}
