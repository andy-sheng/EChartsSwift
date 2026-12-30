// Ported from echarts/src/chart/sunburst/sunburstLayout.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::jsMath;

use super::sunburst_series::{getLevelModel, getViewRoot, SERIES_TYPE_SUNBURST};
use crate::core::{Api, StageHandler};
use crate::data::TreeNode;
use crate::model::SeriesModel;
use crate::util::model::createSimpleOverallStageHandler;
use crate::util::number::parsePercent;

// let PI2 = Math.PI * 2;
const RADIAN: f64 = PI / 180.0;

pub fn sunburstLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_SUNBURST, |ecModel, api, _| {
        ecModel.eachSeriesByType(SERIES_TYPE_SUNBURST, |seriesModel, _| sunburstLayout(seriesModel, api));
    })
}

fn sunburstLayout(seriesModel: &Rc<SeriesModel>, api: &Api) {
    let mut center = seriesModel.get("center");
    let mut radius = seriesModel.get("radius");

    if !radius.is_array() {
        radius = vec![Value::Num(0.0), radius].into();
    }
    if !center.is_array() {
        center = vec![center.clone(), center].into();
    }

    let width = api.getWidth();
    let height = api.getHeight();
    let size = width.min(height);
    let cx = parsePercent(center.at(0), width, 0.0);
    let cy = parsePercent(center.at(1), height, 0.0);
    let r0 = parsePercent(radius.at(0), size / 2.0, 0.0);
    let r = parsePercent(radius.at(1), size / 2.0, 0.0);

    let startAngle = -seriesModel.get("startAngle").to_number() * RADIAN;
    let minAngle = seriesModel.get("minAngle").to_number() * RADIAN;

    let virtualRoot = seriesModel.getData().tree().expect("the data of a sunburst series hosts a tree").root();
    let treeRoot = getViewRoot(seriesModel);
    let rootDepth = treeRoot.depth.get() as f64;

    let sort = seriesModel.get("sort");
    if !sort.is_nullish() {
        initChildren(&treeRoot, &sort);
    }

    let validDataCount = treeRoot.children.borrow().iter().filter(|child| !child.getValue(None).is_nan()).count();

    let sum = treeRoot.getValue(None);
    // Sum may be 0
    let unitRadian = PI / if sum == 0.0 || sum.is_nan() { validDataCount as f64 } else { sum } * 2.0;

    let renderRollupNode = treeRoot.depth.get() > 0;
    let levels = treeRoot.height.get() as f64 - if renderRollupNode { -1.0 } else { 1.0 };
    let rPerLevel = (r - r0) / if levels == 0.0 { 1.0 } else { levels };

    let clockwise = seriesModel.get("clockwise");

    let stillShowZeroSum = seriesModel.get("stillShowZeroSum").truthy();

    // In the case some sector angle is smaller than minAngle
    // let restAngle = PI2;
    // let valueSumLargerThanMinAngle = 0;

    let dir = if clockwise.truthy() { 1.0 } else { -1.0 };

    /// Render a tree
    /// @return increased angle
    fn renderNode(
        node: &Rc<TreeNode>, startAngle: f64, renderSelf: &dyn Fn(&Rc<TreeNode>, f64) -> f64,
    ) -> f64 {
        // Render self
        let endAngle = renderSelf(node, startAngle);

        // Render children
        // currentAngle = startAngle;
        let mut siblingAngle = 0.0;
        for node in node.children.borrow().iter() {
            siblingAngle += renderNode(node, startAngle + siblingAngle, renderSelf);
        }

        endAngle - startAngle
    }

    let renderSelf = |node: &Rc<TreeNode>, startAngle: f64| {
        let mut endAngle = startAngle;

        if !Rc::ptr_eq(node, &virtualRoot) {
            // Tree node is virtual, so it doesn't need to be drawn
            let value = node.getValue(None);

            let mut angle = if sum == 0.0 && stillShowZeroSum { unitRadian } else { value * unitRadian };
            if angle < minAngle {
                angle = minAngle;
                // restAngle -= minAngle;
            }
            // else {
            //     valueSumLargerThanMinAngle += value;
            // }

            endAngle = startAngle + dir * angle;

            let depth = node.depth.get() as f64 - rootDepth - if renderRollupNode { -1.0 } else { 1.0 };
            let mut rStart = r0 + rPerLevel * depth;
            let mut rEnd = r0 + rPerLevel * (depth + 1.0);

            if let Some(levelModel) = getLevelModel(seriesModel, node) {
                let mut r0 = levelModel.getIgnoreParent("r0");
                let mut r = levelModel.getIgnoreParent("r");
                let radius = levelModel.getIgnoreParent("radius");

                if !radius.is_nullish() {
                    r0 = radius.at(0).clone();
                    r = radius.at(1).clone();
                }

                if !r0.is_nullish() {
                    rStart = parsePercent(&r0, size / 2.0, 0.0);
                }
                if !r.is_nullish() {
                    rEnd = parsePercent(&r, size / 2.0, 0.0);
                }
            }

            node.setLayout(
                &obj! {
                    angle: angle,
                    startAngle: startAngle,
                    endAngle: endAngle,
                    clockwise: clockwise.clone(),
                    cx: cx,
                    cy: cy,
                    r0: rStart,
                    r: rEnd
                },
                false,
            );
        }

        endAngle
    };

    // Virtual root node for roll up
    if renderRollupNode {
        let rStart = r0;
        let rEnd = r0 + rPerLevel;

        let angle = PI * 2.0;
        virtualRoot.setLayout(
            &obj! {
                angle: angle,
                startAngle: startAngle,
                endAngle: startAngle + angle,
                clockwise: clockwise.clone(),
                cx: cx,
                cy: cy,
                r0: rStart,
                r: rEnd
            },
            false,
        );
    }

    renderNode(&treeRoot, startAngle, &renderSelf);
}

/// Init node children by order and update visual
fn initChildren(node: &Rc<TreeNode>, sortOrder: &Value) {
    let mut children = node.children.take();
    sort(&mut children, sortOrder);
    node.children.replace(children.clone());

    // Init children recursively
    for child in &children {
        initChildren(child, sortOrder);
    }
}

/// Sort children nodes
///
/// @param children children of node to be sorted
/// @param sort string | function | null. sort method
///                                   See SunburstSeries.js for details.
fn sort(children: &mut Vec<Rc<TreeNode>>, sortOrder: &Value) {
    if let Some(sortOrder) = sortOrder.as_func() {
        let params = |child: &Rc<TreeNode>| -> Value {
            let value = child.getValue(None);
            obj! {
                depth: child.depth.get() as f64,
                height: child.height.get() as f64,
                dataIndex: child.dataIndex.get() as f64,
                getValue: Value::func(move |_| value.into())
            }
            .into()
        };
        jsMath::sort(children, |a, b| (sortOrder.0)(&[params(a), params(b)]).to_number());
    } else {
        let isAsc = sortOrder.is("asc");
        jsMath::sort(children, |a, b| {
            let diff = (a.getValue(None) - b.getValue(None)) * if isAsc { 1.0 } else { -1.0 };
            if diff == 0.0 {
                (a.dataIndex.get() - b.dataIndex.get()) as f64 * if isAsc { -1.0 } else { 1.0 }
            } else {
                diff
            }
        });
    }
}
