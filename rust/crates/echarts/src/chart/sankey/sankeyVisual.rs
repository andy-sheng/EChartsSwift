// Ported from echarts/src/chart/sankey/sankeyVisual.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::obj;

use super::sankey_series::{getGraph, SERIES_TYPE_SANKEY};
use crate::core::StageHandler;
use crate::model::SeriesModel;
use crate::util::model::createSimpleOverallStageHandler;
use crate::visual::VisualMapping::{VisualMapping, VisualMappingOption};

pub fn sankeyVisualStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_SANKEY, |ecModel, _, _| {
        ecModel.eachSeriesByType(SERIES_TYPE_SANKEY, |seriesModel, _| sankeyVisual(seriesModel));
    })
}

fn sankeyVisual(seriesModel: &Rc<SeriesModel>) {
    let graph = getGraph(seriesModel);
    let nodes = graph.nodes.borrow().clone();
    let edges = graph.edges.borrow().clone();
    if !nodes.is_empty() {
        let mut minValue = f64::INFINITY;
        let mut maxValue = f64::NEG_INFINITY;
        for node in &nodes {
            let nodeValue = node.getLayout().get("value").to_number();
            if nodeValue < minValue {
                minValue = nodeValue;
            }
            if nodeValue > maxValue {
                maxValue = nodeValue;
            }
        }

        // (Upstream makes the same mapping for each of the nodes.)
        let mapping = VisualMapping::new(VisualMappingOption {
            type_: "color".into(),
            mappingMethod: "linear".into(),
            dataExtent: [minValue, maxValue],
            visual: seriesModel.get("color"),
            ..Default::default()
        });

        for node in &nodes {
            let Some(model) = node.getModel() else { continue };
            let mapValueToColor = || mapping.mapValueToVisual(node.getLayout().get("value"));
            let customColor = model.get(["itemStyle", "color"]);
            let color = if !customColor.is_nullish() { customColor } else { mapValueToColor() };
            node.setVisual("color", color.clone());
            node.setVisual("style", obj! { fill: color });
        }
    }
    for edge in &edges {
        let Some(model) = edge.getModel() else { continue };
        let edgeStyle = model.get("lineStyle");
        edge.setVisual("style", edgeStyle);
    }
}
