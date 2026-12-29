// Ported from echarts/src/chart/graph/edgeVisual.ts — keep in sync with upstream

use jsvalue::Value;

use super::graph_series::{getEdgeData, getGraph, SERIES_TYPE_GRAPH};
use crate::core::StageHandler;
use crate::util::model::createSimpleOverallStageHandler;

fn normalize(a: Value) -> [Value; 2] {
    if a.is_array() { [a.at(0).clone(), a.at(1).clone()] } else { [a.clone(), a] }
}

pub fn graphEdgeVisualStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_GRAPH, |ecModel, _, _| {
        ecModel.eachSeriesByType(SERIES_TYPE_GRAPH, |seriesModel, _| {
            let graph = getGraph(seriesModel);
            let edgeData = getEdgeData(seriesModel);
            let [fromSymbol, toSymbol] = normalize(seriesModel.get("edgeSymbol"));
            let [fromSymbolSize, toSymbolSize] = normalize(seriesModel.get("edgeSymbolSize"));

            // const colorQuery = ['lineStyle', 'color'] as const;
            // const opacityQuery = ['lineStyle', 'opacity'] as const;

            edgeData.setVisual("fromSymbol", fromSymbol);
            edgeData.setVisual("toSymbol", toSymbol);
            edgeData.setVisual("fromSymbolSize", fromSymbolSize);
            edgeData.setVisual("toSymbolSize", toSymbolSize);

            edgeData.setVisual("style", seriesModel.getModel("lineStyle").getLineStyle(&[]));

            for idx in 0..edgeData.count() {
                let itemModel = edgeData.getItemModel(idx);
                let Some(edge) = graph.getEdgeByIndex(idx) else { continue };
                let [fromSymbol, toSymbol] = normalize(itemModel.getShallowIgnoreParent("symbol", true));
                let [fromSymbolSize, toSymbolSize] = normalize(itemModel.getShallowIgnoreParent("symbolSize", true));
                // Edge visual must after node visual
                let style = itemModel.getModel("lineStyle").getLineStyle(&[]);

                edgeData.updateItemVisual(idx, "style", |existsStyle| {
                    existsStyle.extend(&style);

                    let node = match existsStyle.at("stroke").as_str() {
                        Some("source") => edge.node1(),
                        Some("target") => edge.node2(),
                        _ => return,
                    };
                    existsStyle.set("stroke", node.getVisual("style").get("fill").clone());
                });

                for (key, value) in [
                    ("fromSymbol", fromSymbol),
                    ("toSymbol", toSymbol),
                    ("fromSymbolSize", fromSymbolSize),
                    ("toSymbolSize", toSymbolSize),
                ] {
                    if value.truthy() {
                        edge.setVisual(key, value);
                    }
                }
            }
        });
    })
}
