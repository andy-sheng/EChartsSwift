// Ported from echarts/src/chart/graph/graphHelper.ts — keep in sync with upstream
//!
//! The layouts of a graph are arrays with further members in upstream: `[x, y]` of a node has `fixed`, `[p1, p2, cp1]`
//! of an edge has `__original`. Here they are the elements after those that upstream has, so they are part of the
//! layout in the same way and are gone with it.

use std::rc::Rc;

use jsvalue::Value;
use zrender::core::vector::VectorArray;

use crate::chart::helper::pointOfLayout;
use crate::coord::view::calcCompensationScaleToPreserveNodeSize;
use crate::coord::{downcast, View};
use crate::data::{GraphEdge, GraphNode};
use crate::model::SeriesModel;

/// The coordinate system of the series if it is a `coord/View`
pub fn getViewCoordSys(seriesModel: &SeriesModel) -> Option<Rc<View>> {
    downcast::<View>(seriesModel.coordinateSystem()?)
}

/// upstream: `coordSys && coordSys.type !== 'view'`
pub fn isOnOtherCoordSys(seriesModel: &SeriesModel) -> bool {
    seriesModel.coordinateSystem().is_some_and(|coordSys| coordSys.type_() != "view")
}

pub fn getNodeGlobalScale(seriesModel: &SeriesModel) -> f64 {
    match getViewCoordSys(seriesModel) {
        Some(coordSys) => calcCompensationScaleToPreserveNodeSize(&coordSys, seriesModel),
        // Geo coord sys do not use `Transformable`.
        // PENDING: historially `nodeScaleRatio` has not been applied on
        // geo based graph series.
        None => 1.0,
    }
}

pub fn getSymbolSize(node: &GraphNode) -> f64 {
    let symbolSize = node.getVisual("symbolSize");
    if symbolSize.is_array() {
        return (symbolSize.at(0).to_number() + symbolSize.at(1).to_number()) / 2.0;
    }
    symbolSize.to_number()
}

pub fn pointToLayout(point: VectorArray) -> Value {
    vec![Value::Num(point[0]), Value::Num(point[1])].into()
}

/// Where a node is. NaN if it has no layout.
pub fn getNodePoint(node: &GraphNode) -> VectorArray {
    pointOfLayout(&node.getLayout()).unwrap_or([f64::NAN; 2])
}

/// upstream: `node.getLayout().fixed`
pub fn isNodeFixed(node: &GraphNode) -> bool {
    node.getLayout().at(2).truthy()
}

/// upstream: `node.setLayout(point)` and `node.setLayout({fixed: true}, true)`
pub fn setFixedNodePoint(node: &GraphNode, point: VectorArray) {
    node.setLayout(vec![Value::Num(point[0]), Value::Num(point[1]), true.into()], false);
}

fn pointsToValue(points: &[VectorArray]) -> Value {
    points.iter().map(|point| pointToLayout(*point)).collect::<Vec<_>>().into()
}

/// The start, the end and maybe the control point of an edge. Empty if it has no layout.
pub fn getEdgePoints(edge: &GraphEdge) -> Vec<VectorArray> {
    edge.getLayout().as_array().unwrap_or_default().iter().take(3).map_while(pointOfLayout).collect()
}

/// upstream: `linePoints.__original`
pub fn getOriginalEdgePoints(edge: &GraphEdge) -> Option<Vec<VectorArray>> {
    Some(edge.getLayout().at(3).as_array()?.iter().map_while(pointOfLayout).collect())
}

/// @param original Only `adjustEdge` has it.
pub fn setEdgePoints(edge: &GraphEdge, points: &[VectorArray], original: Option<&[VectorArray]>) {
    let mut layout: Vec<Value> = points.iter().map(|point| pointToLayout(*point)).collect();
    if let Some(original) = original {
        layout.resize(3, Value::Undefined);
        layout.push(pointsToValue(original));
    }
    edge.setLayout(layout, false);
}

/// A number, or a string that stands for one, as an index of an array
pub fn toArrayIndex(value: &Value) -> Option<usize> {
    let key = value.to_js_string();
    key.parse::<usize>().ok().filter(|index| *index.to_string() == *key)
}
