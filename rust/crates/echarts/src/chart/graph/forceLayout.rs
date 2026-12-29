// Ported from echarts/src/chart/graph/forceLayout.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use super::circularLayoutHelper::{circularLayout, BasedOn};
use super::forceHelper::{ForceLayout, LayoutCfg, LayoutEdge, LayoutNode};
use super::graphHelper::{getEdgePoints, getNodePoint, getViewCoordSys, isOnOtherCoordSys, pointToLayout, setEdgePoints};
use super::graph_series::{graphSeriesState, SERIES_TYPE_GRAPH};
use super::simpleLayoutHelper::simpleLayout;
use crate::chart::helper::multipleGraphEdgeHelper::getCurvenessForEdge;
use crate::chart::helper::pointOfLayout;
use crate::core::StageHandler;
use crate::model::SeriesModel;
use crate::util::model::createSimpleOverallStageHandler;
use crate::util::number::linearMap;

pub fn graphForceLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_GRAPH, |ecModel, _, _| {
        ecModel.eachSeriesByType(SERIES_TYPE_GRAPH, |graphSeries, _| graphForceLayout(graphSeries));
    })
}

/// A number, or two of them
fn toRange(value: &Value) -> [f64; 2] {
    if value.is_array() { [value.at(0).to_number(), value.at(1).to_number()] } else { [value.to_number(); 2] }
}

fn graphForceLayout(graphSeries: &Rc<SeriesModel>) {
    if isOnOtherCoordSys(graphSeries) {
        return;
    }
    let state = graphSeriesState(graphSeries);
    if !graphSeries.get("layout").is("force") {
        // Remove prev injected forceLayout instance
        state.forceLayout.replace(None);
        return;
    }
    let Some(coordSys) = getViewCoordSys(graphSeries) else { return };

    let oldPreservedPoints = state.preservedPoints.borrow().clone();
    let nodeData = graphSeries.getData();
    let graph = nodeData.graph().expect("the data of a graph series hosts a graph");
    let edgeData = graph.edgeData();
    let forceModel = graphSeries.getModel("force");
    let initLayout = forceModel.get("initLayout");
    if let Some(preservedPoints) = &oldPreservedPoints {
        for idx in 0..nodeData.count() {
            let point = preservedPoints.borrow().get(&nodeData.getId(idx)).copied();
            nodeData.setItemLayout(idx, pointToLayout(point.unwrap_or([f64::NAN; 2])));
        }
    } else if !initLayout.truthy() || initLayout.is("none") {
        simpleLayout(graphSeries);
    } else if initLayout.is("circular") {
        circularLayout(graphSeries, BasedOn::Value, None);
    }
    let preservedPoints = oldPreservedPoints.unwrap_or_default();

    let nodeDataExtent = nodeData.getDataExtent("value");
    let edgeDataExtent = edgeData.getDataExtent("value");
    // let edgeDataExtent = edgeData.getDataExtent('value');
    let repulsionArr = toRange(&forceModel.get("repulsion"));
    let edgeLengthArr = toRange(&forceModel.get("edgeLength"));

    // Larger value has smaller length
    let edgeLengthArr = [edgeLengthArr[1], edgeLengthArr[0]];

    let mut nodes = Vec::with_capacity(nodeData.count());
    nodeData.each(&["value"], |value, idx| {
        let point = pointOfLayout(&nodeData.getItemLayout(idx));
        let mut rep = linearMap(value[0], nodeDataExtent, repulsionArr, false);
        if rep.is_nan() {
            rep = (repulsionArr[0] + repulsionArr[1]) / 2.0;
        }
        nodes.push(LayoutNode {
            w: rep,
            rep,
            fixed: nodeData.getItemModel(idx).get("fixed").truthy(),
            p: point.filter(|point| !point[0].is_nan() && !point[1].is_nan()),
            ..Default::default()
        });
    });
    let mut edges = Vec::with_capacity(edgeData.count());
    edgeData.each(&["value"], |value, idx| {
        let edge = graph.getEdgeByIndex(idx).expect("every item of the edge data has an edge");
        let mut d = linearMap(value[0], edgeDataExtent, edgeLengthArr, false);
        if d.is_nan() {
            d = (edgeLengthArr[0] + edgeLengthArr[1]) / 2.0;
        }
        let edgeModel = edge.getModel().expect("the edge is not removed");
        let curveness = edgeModel.get(["lineStyle", "curveness"]);
        let curveness = if curveness.is_nullish() {
            -getCurvenessForEdge(&edge, graphSeries, idx, true).unwrap_or(0.0)
        } else {
            curveness.to_number()
        };
        edges.push(LayoutEdge {
            n1: edge.node1().dataIndex.get() as usize,
            n2: edge.node2().dataIndex.get() as usize,
            d,
            curveness,
            ignoreForceLayout: edgeModel.get("ignoreForceLayout").truthy(),
        });
    });

    // let coordSys = graphSeries.coordinateSystem;
    let rect = coordSys.getBoundingRect();
    let cfg = LayoutCfg { rect, gravity: forceModel.get("gravity"), friction: forceModel.get("friction") };
    let forceInstance = Rc::new(ForceLayout::new(nodes, edges, cfg));
    {
        // (The graph lives as long as its data.)
        let nodeData = nodeData.clone();
        forceInstance.beforeStep(move |nodes, _| {
            let Some(graph) = nodeData.graph() else { return };
            for (i, node) in nodes.iter_mut().enumerate().filter(|(_, node)| node.fixed) {
                // Write back to layout instance
                node.p = graph.getNodeByIndex(i).map(|node| getNodePoint(&node)).or(node.p);
            }
        });
    }
    {
        let preservedPoints = preservedPoints.clone();
        forceInstance.afterStep(move |nodes, edges, _| {
            let Some(graph) = nodeData.graph() else { return };
            for (i, node) in nodes.iter().enumerate() {
                if !node.fixed {
                    nodeData.setItemLayout(i, pointToLayout(node.point()));
                }
                preservedPoints.borrow_mut().insert(nodeData.getId(i), node.point());
            }
            for (i, e) in edges.iter().enumerate() {
                let Some(edge) = graph.getEdgeByIndex(i) else { continue };
                let p1 = nodes[e.n1].point();
                let p2 = nodes[e.n2].point();
                let mut points = getEdgePoints(&edge);
                points.resize(points.len().max(2), [f64::NAN; 2]);
                points[0] = p1;
                points[1] = p2;
                if e.curveness != 0.0 && !e.curveness.is_nan() {
                    points.truncate(2);
                    points.push([
                        (p1[0] + p2[0]) / 2.0 - (p1[1] - p2[1]) * e.curveness,
                        (p1[1] + p2[1]) / 2.0 - (p2[0] - p1[0]) * e.curveness,
                    ]);
                }
                setEdgePoints(&edge, &points, None);
            }
        });
    }
    state.forceLayout.replace(Some(forceInstance.clone()));
    state.preservedPoints.replace(Some(preservedPoints));

    // Step to get the layout
    forceInstance.step();
}
