// Ported from echarts/src/chart/graph/simpleLayoutHelper.ts — keep in sync with upstream

use super::graphHelper::{getNodePoint, isOnOtherCoordSys, pointToLayout, setEdgePoints};
use super::graph_series::getGraph;
use crate::chart::helper::multipleGraphEdgeHelper::getCurvenessForEdge;
use crate::data::Graph;
use crate::model::SeriesModel;

pub fn simpleLayout(seriesModel: &SeriesModel) {
    if isOnOtherCoordSys(seriesModel) {
        return;
    }
    let graph = getGraph(seriesModel);

    graph.eachNode(|node, _| {
        let Some(model) = node.getModel() else { return };
        node.setLayout(pointToLayout([model.get("x").to_number(), model.get("y").to_number()]), false);
    });

    simpleLayoutEdge(&graph, seriesModel);
}

pub fn simpleLayoutEdge(graph: &Graph, seriesModel: &SeriesModel) {
    graph.eachEdge(|edge, index| {
        let Some(edgeModel) = edge.getModel() else { return };
        let curveness = edgeModel.get(["lineStyle", "curveness"]);
        let curveness = if curveness.is_nullish() {
            -getCurvenessForEdge(edge, seriesModel, index, true).unwrap_or(0.0)
        } else {
            curveness.to_number()
        };
        let p1 = getNodePoint(&edge.node1());
        let p2 = getNodePoint(&edge.node2());
        let mut points = vec![p1, p2];
        if curveness != 0.0 && !curveness.is_nan() {
            points.push([
                (p1[0] + p2[0]) / 2.0 - (p1[1] - p2[1]) * curveness,
                (p1[1] + p2[1]) / 2.0 - (p2[0] - p1[0]) * curveness,
            ]);
        }
        setEdgePoints(edge, &points, None);
    });
}
