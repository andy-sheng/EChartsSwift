// Ported from echarts/src/chart/chord/chordLayout.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::normalizeArcAngles;

use super::chord_series::{getEdgeData, getGraph, SERIES_TYPE_CHORD};
use crate::core::{Api, StageHandler};
use crate::model::SeriesModel;
use crate::util::layout::getCircleLayout;
use crate::util::model::createSimpleOverallStageHandler;

const RADIAN: f64 = PI / 180.0;

pub fn chordCircularLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_CHORD, |ecModel, api, _| {
        ecModel.eachSeriesByType(SERIES_TYPE_CHORD, |seriesModel, _| chordLayout(seriesModel, api));
    })
}

/// `value || other`
fn orIfZero(value: f64, other: f64) -> f64 {
    if value == 0.0 || value.is_nan() { other } else { value }
}

fn chordLayout(seriesModel: &Rc<SeriesModel>, api: &Api) {
    let nodeData = seriesModel.getData();
    let nodeGraph = getGraph(seriesModel);
    let edgeData = getEdgeData(seriesModel);
    let edgeCount = edgeData.count();

    if edgeCount == 0 {
        return;
    }

    let circleLayout = getCircleLayout(seriesModel, api);
    let [cx, cy, r, r0] = [circleLayout.cx, circleLayout.cy, circleLayout.r, circleLayout.r0];

    let mut padAngle = mathMax(seriesModel.get("padAngle").or_falsy(0.0).to_number() * RADIAN, 0.0);
    let mut minAngle = mathMax(seriesModel.get("minAngle").or_falsy(0.0).to_number() * RADIAN, 0.0);
    let startAngle = -seriesModel.get("startAngle").to_number() * RADIAN;
    let endAngle = startAngle + PI * 2.0;
    let clockwise = seriesModel.get("clockwise").truthy();
    let dir = if clockwise { 1.0 } else { -1.0 };

    // Normalize angles
    let (normalizedStartAngle, normalizedEndAngle) = normalizeArcAngles(startAngle, endAngle, !clockwise);
    let totalAngle = normalizedEndAngle - normalizedStartAngle;

    let allZero = nodeData.getSum("value") == 0.0 && edgeData.getSum("value") == 0.0;

    // Sum of each node's edge values
    let mut nodeValues = vec![0.0; nodeData.count()];
    let mut renderedNodeCount = 0.0;
    nodeGraph.eachEdge(|edge, _| {
        // All links use the same value 1 when allZero is true
        let value = if allZero { 1.0 } else { edge.getValue(None) };
        if allZero && (value > 0.0 || minAngle != 0.0) {
            // When allZero is true, angle is in direct proportion to number
            // of links both in and out of the node.
            renderedNodeCount += 2.0;
        }
        let node1Index = edge.node1().dataIndex.get() as usize;
        let node2Index = edge.node2().dataIndex.get() as usize;
        nodeValues[node1Index] = orIfZero(nodeValues[node1Index], 0.0) + value;
        nodeValues[node2Index] = orIfZero(nodeValues[node2Index], 0.0) + value;
    });

    // Update nodeValues with data.value if exists
    let mut nodeValueSum = 0.0;
    nodeGraph.eachNode(|node, _| {
        let dataIndex = node.dataIndex.get() as usize;
        let dataValue = node.getValue(None);
        if !dataValue.is_nan() {
            nodeValues[dataIndex] = mathMax(dataValue, orIfZero(nodeValues[dataIndex], 0.0));
        }
        if !allZero && (nodeValues[dataIndex] > 0.0 || minAngle != 0.0) {
            // When allZero is false, angle is in direct proportion to node's
            // value
            renderedNodeCount += 1.0;
        }
        nodeValueSum += orIfZero(nodeValues[dataIndex], 0.0);
    });

    if renderedNodeCount == 0.0 || nodeValueSum == 0.0 {
        return;
    }
    if padAngle * renderedNodeCount >= totalAngle.abs() {
        // Not enough angle to render the pad, minAngle has higher priority, and padAngle takes the rest
        padAngle = mathMax(0.0, (totalAngle.abs() - minAngle * renderedNodeCount) / renderedNodeCount);
    }
    if (padAngle + minAngle) * renderedNodeCount >= totalAngle.abs() {
        // Not enough angle to render the minAngle, so ignore the minAngle
        minAngle = (totalAngle.abs() - padAngle * renderedNodeCount) / renderedNodeCount;
    }

    let unitAngle = (totalAngle - padAngle * renderedNodeCount * dir) / nodeValueSum;

    let mut totalDeficit = 0.0; // sum of deficits of nodes with span < minAngle
    let mut totalSurplus = 0.0; // sum of (spans - minAngle) of nodes with span > minAngle
    let mut totalSurplusSpan = 0.0; // sum of spans of nodes with span > minAngle
    // (Upstream has `minSurplus` as well, and does not use it.)
    nodeGraph.eachNode(|node, _| {
        let value = orIfZero(nodeValues[node.dataIndex.get() as usize], 0.0);
        let spanAngle = unitAngle * value * dir;
        if spanAngle.abs() < minAngle {
            totalDeficit += minAngle - spanAngle.abs();
        } else {
            totalSurplus += spanAngle.abs() - minAngle;
            totalSurplusSpan += spanAngle.abs();
        }
        node.setLayout(obj! { angle: spanAngle, value: value }, false);
    });

    let angleOf = |node: &crate::data::GraphNode| node.getLayout().get("angle").to_number();
    let mut surplusAsMuchAsPossible = false;
    if totalDeficit > totalSurplus {
        // Not enough angle to spread the nodes, scale all
        let scale = totalDeficit / totalSurplus;
        nodeGraph.eachNode(|node, _| {
            let spanAngle = angleOf(node);
            if spanAngle.abs() >= minAngle {
                node.setLayout(obj! { angle: spanAngle * scale, ratio: scale }, true);
            } else {
                let ratio = if minAngle == 0.0 { 1.0 } else { spanAngle / minAngle };
                node.setLayout(obj! { angle: minAngle, ratio: ratio }, true);
            }
        });
    } else {
        // For example, if totalDeficit is 60 degrees and totalSurplus is 70
        // degrees but one of the sector can only reduced by 1 degree,
        // if we decrease it with the ratio of value to other surplused nodes,
        // it will have smaller angle than minAngle itself.
        // So we need to borrow some angle from other nodes.
        nodeGraph.eachNode(|node, _| {
            if surplusAsMuchAsPossible {
                return;
            }
            let spanAngle = angleOf(node);
            let borrowRatio = mathMin(spanAngle / totalSurplusSpan, 1.0);
            let borrowAngle = borrowRatio * totalDeficit;
            if spanAngle - borrowAngle < minAngle {
                // It will have less than minAngle after borrowing
                surplusAsMuchAsPossible = true;
            }
        });
    }

    let mut restDeficit = totalDeficit;
    nodeGraph.eachNode(|node, _| {
        if restDeficit <= 0.0 {
            return;
        }

        let spanAngle = angleOf(node);
        if spanAngle > minAngle && minAngle > 0.0 {
            let borrowRatio =
                if surplusAsMuchAsPossible { 1.0 } else { mathMin(spanAngle / totalSurplusSpan, 1.0) };
            let maxBorrowAngle = spanAngle - minAngle;
            let borrowAngle = mathMin(maxBorrowAngle, mathMin(restDeficit, totalDeficit * borrowRatio));
            restDeficit -= borrowAngle;
            node.setLayout(
                obj! { angle: spanAngle - borrowAngle, ratio: (spanAngle - borrowAngle) / spanAngle },
                true,
            );
        } else if minAngle > 0.0 {
            let ratio = if spanAngle == 0.0 { 1.0 } else { minAngle / spanAngle };
            node.setLayout(obj! { angle: minAngle, ratio: ratio }, true);
        }
    });

    let mut angle = normalizedStartAngle;
    let mut edgeAccAngle = vec![0.0; nodeData.count()];
    nodeGraph.eachNode(|node, _| {
        let spanAngle = mathMax(angleOf(node), minAngle);
        node.setLayout(
            obj! {
                cx: cx,
                cy: cy,
                r0: r0,
                r: r,
                startAngle: angle,
                endAngle: angle + spanAngle * dir,
                clockwise: clockwise
            },
            true,
        );
        edgeAccAngle[node.dataIndex.get() as usize] = angle;
        angle += (spanAngle + padAngle) * dir;
    });

    nodeGraph.eachEdge(|edge, _| {
        let value = if allZero { 1.0 } else { edge.getValue(None) };
        let spanAngle = unitAngle * value * dir;
        let point = |angle: f64| Value::from(vec![Value::Num(cx + r0 * angle.cos()), Value::Num(cy + r0 * angle.sin())]);
        let ratioOf = |node: &crate::data::GraphNode| node.getLayout().get("ratio").clone().or_falsy(1.0).to_number();

        let node1Index = edge.node1().dataIndex.get() as usize;
        let sStartAngle = orIfZero(edgeAccAngle[node1Index], 0.0);
        let sSpan = (ratioOf(&edge.node1()) * spanAngle).abs();
        let sEndAngle = sStartAngle + sSpan * dir;
        let s1 = point(sStartAngle);
        let s2 = point(sEndAngle);

        let node2Index = edge.node2().dataIndex.get() as usize;
        let tStartAngle = orIfZero(edgeAccAngle[node2Index], 0.0);
        let tSpan = (ratioOf(&edge.node2()) * spanAngle).abs();
        let tEndAngle = tStartAngle + tSpan * dir;
        let t1 = point(tStartAngle);
        let t2 = point(tEndAngle);

        edge.setLayout(
            obj! {
                s1: s1,
                s2: s2,
                sStartAngle: sStartAngle,
                sEndAngle: sEndAngle,
                t1: t1,
                t2: t2,
                tStartAngle: tStartAngle,
                tEndAngle: tEndAngle,
                cx: cx,
                cy: cy,
                r: r0,
                value: value,
                clockwise: clockwise
            },
            false,
        );

        edgeAccAngle[node1Index] = sEndAngle;
        edgeAccAngle[node2Index] = tEndAngle;
    });
}
