// Ported from echarts/src/chart/helper/multipleGraphEdgeHelper.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;

use jsvalue::Value;
use zrender::core::jsMath;

use crate::data::{GraphEdge, GraphNode};
use crate::model::SeriesModel;

const KEY_DELIMITER: &str = "-->";

/// An array of `__edgeMap`, whose member `isForward` it has in upstream, too
#[derive(Default)]
struct EdgeArray {
    edges: Vec<usize>,
    isForward: bool,
}

/// upstream: the members that this file adds to the series model
#[derive(Default)]
struct CurvenessState {
    __curvenessList: RefCell<Vec<f64>>,
    __edgeMap: RefCell<HashMap<String, EdgeArray>>,
}

/// params handler
fn getAutoCurvenessParams(seriesModel: &SeriesModel) -> Option<Value> {
    Some(seriesModel.get("autoCurveness")).filter(Value::truthy)
}

/// Generate a list of edge curvatures, 20 is the default
///
/// 20 => [0, -0.2, 0.2, -0.4, 0.4, -0.6, 0.6, -0.8, 0.8, -1, 1, -1.2, 1.2, -1.4, 1.4, -1.6, 1.6, -1.8, 1.8, -2]
fn createCurveness(seriesModel: &SeriesModel, appendLength: Option<usize>) {
    let autoCurvenessParmas = getAutoCurvenessParams(seriesModel).unwrap_or_default();
    let mut length = 20.0;

    let state = seriesModel.inner::<CurvenessState>();
    // handler the function set
    if let Some(number) = autoCurvenessParmas.as_f64() {
        length = number;
    } else if let Some(list) = autoCurvenessParmas.as_array() {
        state.__curvenessList.replace(list.iter().map(Value::to_number).collect());
        return;
    }

    // append length
    if let Some(appendLength) = appendLength.map(|length| length as f64).filter(|append| *append > length) {
        length = appendLength;
    }

    // make sure the length is even
    let len = if length % 2.0 != 0.0 { length + 2.0 } else { length + 3.0 };
    // (Upstream has no limit. An `autoCurveness` is meant to be the number of the edges between two nodes.)
    let len = jsMath::min(len, 1e5);
    let mut curvenessList = Vec::new();

    let mut i = 0;
    while (i as f64) < len {
        let isOdd = i % 2 != 0;
        curvenessList.push((if isOdd { i + 1 } else { i }) as f64 / 10.0 * (if isOdd { -1.0 } else { 1.0 }));
        i += 1;
    }
    state.__curvenessList.replace(curvenessList);
}

/// Create different cache key data in the positive and negative directions, in order to set the curvature later
fn getKeyOfEdges(n1: &GraphNode, n2: &GraphNode, seriesModel: &SeriesModel) -> String {
    let source = format!("{}.{}", n1.id, n1.dataIndex.get());
    let target = format!("{}.{}", n2.id, n2.dataIndex.get());
    [&*seriesModel.uid, &source, &target].join(KEY_DELIMITER)
}

/// get opposite key
fn getOppositeKey(key: &str) -> String {
    let keys: Vec<&str> = key.split(KEY_DELIMITER).collect();
    [keys[0], keys[2], keys[1]].join(KEY_DELIMITER)
}

/// calculate all cases total length
fn getTotalLengthBetweenNodes(edge: &GraphEdge, seriesModel: &SeriesModel) -> usize {
    let len = getEdgeMapLengthWithKey(&getKeyOfEdges(&edge.node1(), &edge.node2(), seriesModel), seriesModel);
    let lenV = getEdgeMapLengthWithKey(&getKeyOfEdges(&edge.node2(), &edge.node1(), seriesModel), seriesModel);

    len + lenV
}

fn getEdgeMapLengthWithKey(key: &str, seriesModel: &SeriesModel) -> usize {
    seriesModel.inner::<CurvenessState>().__edgeMap.borrow().get(key).map_or(0, |edgeArray| edgeArray.edges.len())
}

/// Count the number of edges between the same two points, used to obtain the curvature table and the parity of the edge
/// @see /graph/GraphSeries.js@getInitialData
pub fn initCurvenessList(seriesModel: &SeriesModel) {
    if getAutoCurvenessParams(seriesModel).is_none() {
        return;
    }

    let state = seriesModel.inner::<CurvenessState>();
    state.__curvenessList.take();
    state.__edgeMap.take();
    // calc the array of curveness List
    createCurveness(seriesModel, None);
}

/// set edgeMap with key
pub fn createEdgeMapForCurveness(n1: &GraphNode, n2: &GraphNode, seriesModel: &SeriesModel, index: usize) {
    if getAutoCurvenessParams(seriesModel).is_none() {
        return;
    }

    let key = getKeyOfEdges(n1, n2, seriesModel);
    let state = seriesModel.inner::<CurvenessState>();
    let mut edgeMap = state.__edgeMap.borrow_mut();
    let oppositeKey = getOppositeKey(&key);
    let hasOpposite = edgeMap.contains_key(&oppositeKey);
    // set direction
    if edgeMap.contains_key(&key) {
        if hasOpposite {
            // (The order counts if both are the same, for an edge from a node to itself.)
            edgeMap.get_mut(&oppositeKey).expect("it is there").isForward = true;
            edgeMap.get_mut(&key).expect("it is there").isForward = false;
        } else {
            edgeMap.get_mut(&key).expect("it is there").isForward = true;
        }
    }

    edgeMap.entry(key).or_default().edges.push(index);
}

/// get curvature for edge
///
/// `None` where upstream returns null or undefined
pub fn getCurvenessForEdge(edge: &GraphEdge, seriesModel: &SeriesModel, index: usize, needReverse: bool) -> Option<f64> {
    let autoCurvenessParams = getAutoCurvenessParams(seriesModel)?;
    let isArrayParam = autoCurvenessParams.is_array();

    let state = seriesModel.inner::<CurvenessState>();
    let curKey = getKeyOfEdges(&edge.node1(), &edge.node2(), seriesModel);
    let (edgeIndex, isForward) = {
        let edgeMap = state.__edgeMap.borrow();
        let edgeArray = edgeMap.get(&curKey)?;
        (edgeArray.edges.iter().position(|known| *known == index).map_or(-1, |i| i as isize), edgeArray.isForward)
    };

    // if totalLen is Longer createCurveness
    let totalLen = getTotalLengthBetweenNodes(edge, seriesModel);
    createCurveness(seriesModel, Some(totalLen));

    // if is opposite edge, must set curvenss to opposite number
    let curvenessList = state.__curvenessList.borrow();
    let curvenessAt = |i: isize| usize::try_from(i).ok().and_then(|i| curvenessList.get(i).copied());
    // if pass array no need parity
    let parityCorrection = if isArrayParam || totalLen % 2 != 0 { 0 } else { 1 };

    if isForward {
        return curvenessAt(parityCorrection + edgeIndex);
    }

    // the opposite edge show outside
    let oppositeKey = getOppositeKey(&curKey);
    let len = getEdgeMapLengthWithKey(&oppositeKey, seriesModel) as isize;
    let resValue = curvenessAt(edgeIndex + len + parityCorrection)?;
    // isNeedReverse, simple, force type need reverse the curveness in the junction of the forword and the opposite
    if !needReverse {
        return Some(resValue);
    }
    // set as array may make the parity handle with the len of opposite
    let parity = if isArrayParam && autoCurvenessParams.at(0).as_f64() != Some(0.0) {
        (if len % 2 != 0 { 0 } else { 1 }) + parityCorrection
    } else {
        len + parityCorrection
    };
    Some(if parity % 2 != 0 { resValue } else { -resValue })
}
