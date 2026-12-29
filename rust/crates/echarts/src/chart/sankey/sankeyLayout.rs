// Ported from echarts/src/chart/sankey/sankeyLayout.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::{jsMath, platform};

use super::sankey_series::{getGraph, sankeySeriesState, SERIES_TYPE_SANKEY};
use crate::core::{Api, StageHandler};
use crate::data::{GraphEdge, GraphNode};
use crate::model::SeriesModel;
use crate::util::layout::{getLayoutRect, getRefContainer};
use crate::util::model::{createSimpleOverallStageHandler, groupData};

type Nodes = Vec<Rc<GraphNode>>;

/// `orient === 'vertical'` swaps the attributes of the layout.
#[derive(Clone, Copy, PartialEq)]
enum LayoutOrient {
    Horizontal,
    Vertical,
}

pub fn sankeyLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_SANKEY, |ecModel, api, _| {
        ecModel.eachSeriesByType(SERIES_TYPE_SANKEY, |seriesModel, _| sankeyLayout(seriesModel, api));
    })
}

fn sankeyLayout(seriesModel: &Rc<SeriesModel>, api: &Api) {
    let nodeWidth = seriesModel.get("nodeWidth").to_number();
    let nodeGap = seriesModel.get("nodeGap").to_number();

    let refContainer = getRefContainer(seriesModel, api);
    let layoutInfo = getLayoutRect(&seriesModel.getBoxLayoutParams(), &refContainer, &Value::Undefined);

    let width = layoutInfo.width;
    let height = layoutInfo.height;

    let graph = getGraph(seriesModel);

    let nodes = graph.nodes.borrow().clone();
    let edges = graph.edges.borrow().clone();

    computeNodeValues(&nodes);

    let hasZeroNode = nodes.iter().any(|node| layoutOf(node, "value") == 0.0);

    let iterations = if hasZeroNode { 0.0 } else { seriesModel.get("layoutIterations").to_number() };

    let orient =
        if seriesModel.get("orient").is("vertical") { LayoutOrient::Vertical } else { LayoutOrient::Horizontal };

    let nodeAlign = seriesModel.get("nodeAlign");
    let sort = seriesModel.get("sort");

    // (layoutSankey)
    if !computeNodeBreadths(&nodes, &edges, nodeWidth, width, height, orient, &nodeAlign) {
        // (Upstream throws: nothing of the chart is shown. Here the view leaves the series out.)
        sankeySeriesState(seriesModel).layoutInfo.set(None);
        platform::log("Sankey is a DAG, the original data has cycle!");
        return;
    }
    sankeySeriesState(seriesModel).layoutInfo.set(Some(layoutInfo));
    computeNodeDepths(&nodes, &edges, height, width, nodeGap, iterations, orient, &sort);
    computeEdgeDepths(&nodes, orient);
}

/// `node.getLayout()[key]`
fn layoutOf(node: &GraphNode, key: &str) -> f64 {
    node.getLayout().get(key).to_number()
}

/// `node.setLayout({[key]: value}, true)`
fn setLayoutOf(node: &GraphNode, key: &'static str, value: f64) {
    let mut layout = Object::new();
    layout.set(key, value);
    node.setLayout(layout, true);
}

/// Compute the value of each node by summing the associated edge's value
fn computeNodeValues(nodes: &Nodes) {
    for node in nodes {
        let value1 = sum(&node.outEdges.borrow(), getEdgeValue);
        let value2 = sum(&node.inEdges.borrow(), getEdgeValue);
        let nodeRawValue = node.getValue(None);
        let nodeRawValue = if nodeRawValue.is_nan() { 0.0 } else { nodeRawValue };
        let value = value1.max(value2).max(nodeRawValue);
        setLayoutOf(node, "value", value);
    }
}

/// Compute the x-position for each node.
///
/// Here we use Kahn algorithm to detect cycle when we traverse
/// the node to computer the initial x position.
///
/// Returns false if there is a cycle.
fn computeNodeBreadths(
    nodes: &Nodes, edges: &[Rc<GraphEdge>], nodeWidth: f64, width: f64, height: f64, orient: LayoutOrient,
    nodeAlign: &Value,
) -> bool {
    let indexOfNode = |node: &Rc<GraphNode>| nodes.iter().position(|other| Rc::ptr_eq(other, node));
    // Used to mark whether the edge is deleted. (Upstream has an array of 0 and 1.)
    let mut deletedEdgeCount = 0;
    // Storage each node's indegree.
    let mut indegreeArr: Vec<usize> = nodes.iter().map(|node| node.inEdges.borrow().len()).collect();
    // Used to storage the node with indegree is equal to 0.
    let mut zeroIndegrees: Nodes = nodes.iter().filter(|node| node.inEdges.borrow().is_empty()).cloned().collect();
    let mut nextTargetNode = Nodes::new();
    let mut x = 0.0;
    // let kx = 0;

    let mut maxNodeDepth = -1.0;
    // Traversing nodes using topological sorting to calculate the
    // horizontal(if orient === 'horizontal') or vertical(if orient === 'vertical')
    // position of the nodes.
    while !zeroIndegrees.is_empty() {
        for node in &zeroIndegrees {
            let itemDepth = depthOfItem(node);
            if let Some(itemDepth) = itemDepth.filter(|itemDepth| *itemDepth > maxNodeDepth) {
                maxNodeDepth = itemDepth;
            }
            setLayoutOf(node, "depth", itemDepth.unwrap_or(x));
            setLayoutOf(node, if orient == LayoutOrient::Vertical { "dy" } else { "dx" }, nodeWidth);

            for edge in node.outEdges.borrow().iter() {
                deletedEdgeCount += 1;
                let targetNode = edge.node2();
                let Some(nodeIndex) = indexOfNode(&targetNode) else { continue };
                indegreeArr[nodeIndex] -= 1;
                if indegreeArr[nodeIndex] == 0 && !nextTargetNode.iter().any(|node| Rc::ptr_eq(node, &targetNode)) {
                    nextTargetNode.push(targetNode);
                }
            }
        }
        x += 1.0;
        zeroIndegrees = std::mem::take(&mut nextTargetNode);
    }

    if deletedEdgeCount < edges.len() {
        return false;
    }

    let maxDepth = if maxNodeDepth > x - 1.0 { maxNodeDepth } else { x - 1.0 };
    if nodeAlign.truthy() && !nodeAlign.is("left") {
        adjustNodeWithNodeAlign(nodes, nodeAlign, maxDepth);
    }
    let kx = if orient == LayoutOrient::Vertical { height - nodeWidth } else { width - nodeWidth } / maxDepth;

    scaleNodeBreadths(nodes, kx, orient);
    true
}

/// `depth` of the data item if there is one
fn depthOfItem(node: &GraphNode) -> Option<f64> {
    let hostGraph = node.hostGraph.borrow().upgrade()?;
    let item = hostGraph.data().getRawDataItem(node.dataIndex.get().try_into().ok()?);
    let depth = item.get("depth");
    (!depth.is_nullish() && depth.to_number() >= 0.0).then(|| depth.to_number())
}

fn isNodeDepth(node: &GraphNode) -> bool {
    depthOfItem(node).is_some()
}

fn adjustNodeWithNodeAlign(nodes: &Nodes, nodeAlign: &Value, maxDepth: f64) {
    if nodeAlign.is("right") {
        let mut nextSourceNode = Nodes::new();
        let mut remainNodes = nodes.clone();
        let mut nodeHeight = 0.0;
        while !remainNodes.is_empty() {
            for node in &remainNodes {
                setLayoutOf(node, "skNodeHeight", nodeHeight);
                for edge in node.inEdges.borrow().iter() {
                    let node1 = edge.node1();
                    if !nextSourceNode.iter().any(|node| Rc::ptr_eq(node, &node1)) {
                        nextSourceNode.push(node1);
                    }
                }
            }
            remainNodes = std::mem::take(&mut nextSourceNode);
            nodeHeight += 1.0;
        }

        for node in nodes {
            if !isNodeDepth(node) {
                setLayoutOf(node, "depth", jsMath::max(0.0, maxDepth - layoutOf(node, "skNodeHeight")));
            }
        }
    } else if nodeAlign.is("justify") {
        moveSinksRight(nodes, maxDepth);
    }
}

/// All the node without outEgdes are assigned maximum x-position and
///     be aligned in the last column.
///
/// @param nodes.  node of sankey view.
/// @param maxDepth.  use to assign to node without outEdges as x-position.
fn moveSinksRight(nodes: &Nodes, maxDepth: f64) {
    for node in nodes {
        if !isNodeDepth(node) && node.outEdges.borrow().is_empty() {
            setLayoutOf(node, "depth", maxDepth);
        }
    }
}

/// Scale node x-position to the width
///
/// @param nodes  node of sankey view
/// @param kx   multiple used to scale nodes
fn scaleNodeBreadths(nodes: &Nodes, kx: f64, orient: LayoutOrient) {
    for node in nodes {
        let nodeDepth = layoutOf(node, "depth") * kx;
        setLayoutOf(node, if orient == LayoutOrient::Vertical { "y" } else { "x" }, nodeDepth);
    }
}

/// Using Gauss-Seidel iterations method to compute the node depth(y-position)
///
/// @param nodes  node of sankey view
/// @param edges  edge of sankey view
/// @param height  the whole height of the area to draw the view
/// @param nodeGap  the vertical distance between two nodes
///     in the same column.
/// @param iterations  the number of iterations for the algorithm
/// @param sort  sorting method used when resolving collisions within each column
#[allow(clippy::too_many_arguments)]
fn computeNodeDepths(
    nodes: &Nodes, edges: &[Rc<GraphEdge>], height: f64, width: f64, nodeGap: f64, mut iterations: f64,
    orient: LayoutOrient, sort: &Value,
) {
    let mut nodesByBreadth = prepareNodesByBreadth(nodes, orient);

    initializeNodeDepth(&nodesByBreadth, edges, height, width, nodeGap, orient);
    resolveCollisions(&mut nodesByBreadth, nodeGap, height, width, orient, sort);

    // (Not limited upstream. After so many iterations `alpha` is too small to move a node.)
    iterations = jsMath::min(iterations, 1e3);
    let mut alpha = 1.0;
    while iterations > 0.0 {
        // 0.99 is a experience parameter, ensure that each iterations of
        // changes as small as possible.
        alpha *= 0.99;
        relaxRightToLeft(&nodesByBreadth, alpha, orient);
        resolveCollisions(&mut nodesByBreadth, nodeGap, height, width, orient, sort);
        relaxLeftToRight(&nodesByBreadth, alpha, orient);
        resolveCollisions(&mut nodesByBreadth, nodeGap, height, width, orient, sort);
        iterations -= 1.0;
    }
}

fn prepareNodesByBreadth(nodes: &Nodes, orient: LayoutOrient) -> Vec<Nodes> {
    let keyAttr = if orient == LayoutOrient::Vertical { "y" } else { "x" };

    // (The keys of a `Map`: 0 and -0 are the same.)
    let mut groupResult = groupData(nodes.iter().cloned(), |node| (layoutOf(node, keyAttr) + 0.0).to_bits());
    jsMath::sort(&mut groupResult, |a, b| f64::from_bits(a.0) - f64::from_bits(b.0));

    groupResult.into_iter().map(|(_, nodes)| nodes).collect()
}

/// Compute the original y-position for each node
fn initializeNodeDepth(
    nodesByBreadth: &[Nodes], edges: &[Rc<GraphEdge>], height: f64, width: f64, nodeGap: f64, orient: LayoutOrient,
) {
    let mut minKy = f64::INFINITY;
    for nodes in nodesByBreadth {
        let n = nodes.len() as f64;
        let mut sum = 0.0;
        for node in nodes {
            sum += layoutOf(node, "value");
        }
        let ky = if orient == LayoutOrient::Vertical {
            (width - (n - 1.0) * nodeGap) / sum
        } else {
            (height - (n - 1.0) * nodeGap) / sum
        };

        if ky < minKy {
            minKy = ky;
        }
    }

    for nodes in nodesByBreadth {
        for (i, node) in nodes.iter().enumerate() {
            let nodeDy = layoutOf(node, "value") * minKy;
            if orient == LayoutOrient::Vertical {
                setLayoutOf(node, "x", i as f64);
                setLayoutOf(node, "dx", nodeDy);
            } else {
                setLayoutOf(node, "y", i as f64);
                setLayoutOf(node, "dy", nodeDy);
            }
        }
    }

    for edge in edges {
        let edgeDy = getEdgeValue(edge) * minKy;
        edge.setLayout(obj! { dy: edgeDy }, true);
    }
}

/// Resolve the collision of initialized depth (y-position)
fn resolveCollisions(
    nodesByBreadth: &mut [Nodes], nodeGap: f64, height: f64, width: f64, orient: LayoutOrient, sort: &Value,
) {
    let keyAttr = if orient == LayoutOrient::Vertical { "x" } else { "y" };
    for nodes in nodesByBreadth {
        if !matches!(sort, Value::Null) {
            jsMath::sort(nodes, |a, b| layoutOf(a, keyAttr) - layoutOf(b, keyAttr));
        }
        let mut y0 = 0.0;
        let n = nodes.len();
        let nodeDyAttr = if orient == LayoutOrient::Vertical { "dx" } else { "dy" };
        for node in nodes.iter() {
            let dy = y0 - layoutOf(node, keyAttr);
            if dy > 0.0 {
                let nodeX = layoutOf(node, keyAttr) + dy;
                setLayoutOf(node, keyAttr, nodeX);
            }
            y0 = layoutOf(node, keyAttr) + layoutOf(node, nodeDyAttr) + nodeGap;
        }
        let viewWidth = if orient == LayoutOrient::Vertical { width } else { height };
        // If the bottommost node goes outside the bounds, push it back up
        let dy = y0 - nodeGap - viewWidth;
        if dy > 0.0 {
            let node = &nodes[n - 1];
            let nodeX = layoutOf(node, keyAttr) - dy;
            setLayoutOf(node, keyAttr, nodeX);

            y0 = nodeX;
            for node in nodes[..n - 1].iter().rev() {
                let dy = layoutOf(node, keyAttr) + layoutOf(node, nodeDyAttr) + nodeGap - y0;
                if dy > 0.0 {
                    let nodeX = layoutOf(node, keyAttr) - dy;
                    setLayoutOf(node, keyAttr, nodeX);
                }
                y0 = layoutOf(node, keyAttr);
            }
        }
    }
}

/// Change the y-position of the nodes, except most the right side nodes
/// @param alpha  parameter used to adjust the nodes y-position
fn relaxRightToLeft(nodesByBreadth: &[Nodes], alpha: f64, orient: LayoutOrient) {
    for nodes in nodesByBreadth.iter().rev() {
        for node in nodes {
            let outEdges = node.outEdges.borrow();
            if !outEdges.is_empty() {
                let mut y = sum(&outEdges, |edge| weightedTarget(edge, orient)) / sum(&outEdges, getEdgeValue);

                if y.is_nan() {
                    y = sum(&outEdges, |edge| centerTarget(edge, orient)) / outEdges.len() as f64;
                }

                relax(node, y, alpha, orient);
            }
        }
    }
}

/// The end of the loops of `relaxRightToLeft` and `relaxLeftToRight`
fn relax(node: &GraphNode, y: f64, alpha: f64, orient: LayoutOrient) {
    let keyAttr = if orient == LayoutOrient::Vertical { "x" } else { "y" };
    let nodeX = layoutOf(node, keyAttr) + (y - center(node, orient)) * alpha;
    setLayoutOf(node, keyAttr, nodeX);
}

fn weightedTarget(edge: &GraphEdge, orient: LayoutOrient) -> f64 {
    center(&edge.node2(), orient) * edge.getValue(None)
}
fn centerTarget(edge: &GraphEdge, orient: LayoutOrient) -> f64 {
    center(&edge.node2(), orient)
}

fn weightedSource(edge: &GraphEdge, orient: LayoutOrient) -> f64 {
    center(&edge.node1(), orient) * edge.getValue(None)
}
fn centerSource(edge: &GraphEdge, orient: LayoutOrient) -> f64 {
    center(&edge.node1(), orient)
}

fn center(node: &GraphNode, orient: LayoutOrient) -> f64 {
    if orient == LayoutOrient::Vertical {
        layoutOf(node, "x") + layoutOf(node, "dx") / 2.0
    } else {
        layoutOf(node, "y") + layoutOf(node, "dy") / 2.0
    }
}

fn getEdgeValue(edge: &GraphEdge) -> f64 {
    edge.getValue(None)
}

fn sum(array: &[Rc<GraphEdge>], cb: impl Fn(&GraphEdge) -> f64) -> f64 {
    let mut sum = 0.0;
    for edge in array {
        let value = cb(edge);
        if !value.is_nan() {
            sum += value;
        }
    }
    sum
}

/// Change the y-position of the nodes, except most the left side nodes
fn relaxLeftToRight(nodesByBreadth: &[Nodes], alpha: f64, orient: LayoutOrient) {
    for nodes in nodesByBreadth {
        for node in nodes {
            let inEdges = node.inEdges.borrow();
            if !inEdges.is_empty() {
                let mut y = sum(&inEdges, |edge| weightedSource(edge, orient)) / sum(&inEdges, getEdgeValue);

                if y.is_nan() {
                    y = sum(&inEdges, |edge| centerSource(edge, orient)) / inEdges.len() as f64;
                }

                relax(node, y, alpha, orient);
            }
        }
    }
}

/// Compute the depth(y-position) of each edge
fn computeEdgeDepths(nodes: &Nodes, orient: LayoutOrient) {
    let keyAttr = if orient == LayoutOrient::Vertical { "x" } else { "y" };
    for node in nodes {
        jsMath::sort(&mut node.outEdges.borrow_mut(), |a, b| {
            layoutOf(&a.node2(), keyAttr) - layoutOf(&b.node2(), keyAttr)
        });
        jsMath::sort(&mut node.inEdges.borrow_mut(), |a, b| {
            layoutOf(&a.node1(), keyAttr) - layoutOf(&b.node1(), keyAttr)
        });
    }
    for node in nodes {
        let mut sy = 0.0;
        let mut ty = 0.0;
        for edge in node.outEdges.borrow().iter() {
            edge.setLayout(obj! { sy: sy }, true);
            sy += edge.getLayout().get("dy").to_number();
        }
        for edge in node.inEdges.borrow().iter() {
            edge.setLayout(obj! { ty: ty }, true);
            ty += edge.getLayout().get("dy").to_number();
        }
    }
}
