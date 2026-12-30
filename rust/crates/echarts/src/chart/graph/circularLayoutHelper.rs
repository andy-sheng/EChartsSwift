// Ported from echarts/src/chart/graph/circularLayoutHelper.ts — keep in sync with upstream

use std::f64::consts::PI;

use jsvalue::obj;
use zrender::core::jsMath;
use zrender::core::vector as vec2;

use super::graphHelper::{
    getNodeGlobalScale, getNodePoint, getSymbolSize, getViewCoordSys, isNodeFixed, pointToLayout, setEdgePoints,
    setFixedNodePoint,
};
use crate::chart::helper::multipleGraphEdgeHelper::getCurvenessForEdge;
use crate::chart::helper::Symbol;
use crate::data::{Graph, GraphNode, SeriesData};
use crate::model::SeriesModel;

/// - `Value`:
///   This layout is not accurate and have same bad case. For example,
///   if the min value is very smaller than the max value, the nodes
///   with the min value probably overlap even though there is enough
///   space to layout them. So we only use this approach in the as the
///   init layout of the force layout.
///   FIXME
///   Probably we do not need this method any more but use
///   `basedOn: 'symbolSize'` in force layout if
///   delay its init operations to GraphView.
/// - `SymbolSize`:
///   This approach work only if all of the symbol size calculated.
///   That is, the progressive rendering is not applied to graph.
///   FIXME
///   If progressive rendering is applied to graph some day,
///   probably we have to use `basedOn: 'value'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BasedOn {
    Value,
    SymbolSize,
}

/// @param dragging upstream: `draggingNode` and `pointer`. The node is fixed afterwards.
pub fn circularLayout(seriesModel: &SeriesModel, basedOn: BasedOn, dragging: Option<(&GraphNode, [f64; 2])>) {
    let Some(coordSys) = getViewCoordSys(seriesModel) else { return };

    let rect = coordSys.getBoundingRect();

    let nodeData = seriesModel.getData();
    let graph = nodeData.graph().expect("the data of a graph series hosts a graph");

    let cx = rect.width / 2.0 + rect.x;
    let cy = rect.height / 2.0 + rect.y;
    let r = jsMath::min(rect.width, rect.height) / 2.0;
    let count = nodeData.count();

    nodeData.setLayout("cx", cx);
    nodeData.setLayout("cy", cy);

    if count == 0 {
        return;
    }

    if let Some((draggingNode, pointer)) = dragging {
        let [tempX, tempY] = coordSys.pointToData(pointer);
        let v = vec2::scale(vec2::normalize([tempX - cx, tempY - cy]), r);
        setFixedNodePoint(draggingNode, [cx + v[0], cy + v[1]]);

        let circularRotateLabel = seriesModel.get(["circular", "rotateLabel"]).truthy();
        rotateNodeLabel(draggingNode, circularRotateLabel, cx, cy);
    }

    match basedOn {
        BasedOn::Value => layoutNodesBasedOnValue(&graph, &nodeData, r, cx, cy, count),
        BasedOn::SymbolSize => layoutNodesBasedOnSymbolSize(seriesModel, &graph, r, cx, cy, count),
    }

    graph.eachEdge(|edge, index| {
        let Some(edgeModel) = edge.getModel() else { return };
        let curveness = edgeModel.get(["lineStyle", "curveness"]);
        let mut curveness = if curveness.is_nullish() {
            getCurvenessForEdge(edge, seriesModel, index, false).unwrap_or(0.0)
        } else {
            curveness.to_number()
        };
        let p1 = getNodePoint(&edge.node1());
        let p2 = getNodePoint(&edge.node2());
        let mut points = vec![p1, p2];
        let x12 = (p1[0] + p2[0]) / 2.0;
        let y12 = (p1[1] + p2[1]) / 2.0;
        if curveness != 0.0 && !curveness.is_nan() {
            curveness *= 3.0;
            points.push([cx * curveness + x12 * (1.0 - curveness), cy * curveness + y12 * (1.0 - curveness)]);
        }
        setEdgePoints(edge, &points, None);
    });
}

// upstream: `_layoutNodesBasedOn`

fn layoutNodesBasedOnValue(graph: &Graph, nodeData: &SeriesData, r: f64, cx: f64, cy: f64, count: usize) {
    let mut angle = 0.0_f64;
    let sum = nodeData.getSum("value");
    let hasSum = sum != 0.0 && !sum.is_nan();
    let unitAngle = PI * 2.0 / (if hasSum { sum } else { count as f64 });

    graph.eachNode(|node, _| {
        let value = node.getValue(Some("value".into()));
        let radianHalf = unitAngle * (if hasSum { value } else { 1.0 }) / 2.0;

        angle += radianHalf;
        node.setLayout(pointToLayout([r * angle.cos() + cx, r * angle.sin() + cy]), false);
        angle += radianHalf;
    });
}

fn layoutNodesBasedOnSymbolSize(seriesModel: &SeriesModel, graph: &Graph, r: f64, cx: f64, cy: f64, count: usize) {
    let mut sumRadian = 0.0;
    let mut _symbolRadiansHalf = vec![0.0; count];

    let nodeScale = getNodeGlobalScale(seriesModel);

    graph.eachNode(|node, _| {
        let mut symbolSize = getSymbolSize(node);

        // Normally this case will not happen, but we still add
        // some the defensive code (2px is an arbitrary value).
        if symbolSize.is_nan() {
            symbolSize = 2.0;
        }
        if symbolSize < 0.0 {
            symbolSize = 0.0;
        }

        symbolSize *= nodeScale;

        let mut symbolRadianHalf = (symbolSize / 2.0 / r).asin();
        // when `symbolSize / 2` is bigger than `r`.
        if symbolRadianHalf.is_nan() {
            symbolRadianHalf = PI / 2.0;
        }
        _symbolRadiansHalf[node.dataIndex.get() as usize] = symbolRadianHalf;
        sumRadian += symbolRadianHalf * 2.0;
    });

    let halfRemainRadian = (2.0 * PI - sumRadian) / count as f64 / 2.0;

    let mut angle = 0.0_f64;
    graph.eachNode(|node, _| {
        let radianHalf = halfRemainRadian + _symbolRadiansHalf[node.dataIndex.get() as usize];

        angle += radianHalf;
        // init circular layout for
        // 1. layout undefined node
        // 2. not fixed node
        if !isNodeFixed(node) {
            node.setLayout(pointToLayout([r * angle.cos() + cx, r * angle.sin() + cy]), false);
        }
        angle += radianHalf;
    });
}

pub fn rotateNodeLabel(node: &GraphNode, circularRotateLabel: bool, cx: f64, cy: f64) {
    // need to check if el exists. '-' value may not create node element.
    let (Some(el), Some(nodeModel)) = (node.getGraphicEl(), node.getModel()) else { return };
    let labelRotate = nodeModel.get(["label", "rotate"]).or_falsy(0.0).to_number();
    let symbolPath = Symbol::getSymbolPath(&el);
    if circularRotateLabel {
        let pos = getNodePoint(node);
        let mut rad = (pos[1] - cy).atan2(pos[0] - cx);
        if rad < 0.0 {
            rad += PI * 2.0;
        }
        let isLeft = pos[0] < cx;
        if isLeft {
            rad -= PI;
        }
        let textPosition = if isLeft { "left" } else { "right" };

        symbolPath.setTextConfig(&obj! {
            rotation: -rad,
            position: textPosition,
            origin: "center"
        });
        symbolPath.ensureState("emphasis", |emphasisState| {
            let mut textConfig = emphasisState.at("textConfig").as_object().cloned().unwrap_or_default();
            textConfig.set("position", textPosition);
            emphasisState.set("textConfig", textConfig);
        });
    } else {
        symbolPath.setTextConfig(&obj! { rotation: labelRotate * PI / 180.0 });
    }
}
