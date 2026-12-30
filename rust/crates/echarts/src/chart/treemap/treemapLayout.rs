// Ported from echarts/src/chart/treemap/treemapLayout.ts — keep in sync with upstream
/*
* A third-party license is embedded for some of the code in this file:
* The treemap layout implementation was originally copied from
* "d3.js" with some modifications made for this project.
* (See more details in the comment of the method "squarify" below.)
* The use of the source code of this file is also subject to the terms
* and consitions of the license of "d3.js" (BSD-3Clause, see
* </licenses/LICENSE-d3>).
*/

use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath::{self, max as mathMax, min as mathMin};
use zrender::core::BoundingRect;

use super::treemapAction::TARGET_PAYLOAD_TYPES;
use super::treemap_series::{getViewRoot, setLayoutInfo, SERIES_TYPE_TREEMAP};
use crate::chart::helper::treeHelper::{getPathToRoot, retrieveTargetInfo};
use crate::coord::view::clampByZoomLimit;
use crate::core::{Api, StageHandler};
use crate::data::TreeNode;
use crate::model::{GlobalModel, Model, SeriesModel};
use crate::util::layout::{getLayoutRect, getRefContainer};
use crate::util::model::initExtentForUnion;
use crate::util::number::MAX_SAFE_INTEGER;
use crate::util::types::DimensionLoose;

const PATH_BORDER_WIDTH: [&str; 2] = ["itemStyle", "borderWidth"];
const PATH_GAP_WIDTH: [&str; 2] = ["itemStyle", "gapWidth"];
const PATH_UPPER_LABEL_SHOW: [&str; 2] = ["upperLabel", "show"];
const PATH_UPPER_LABEL_HEIGHT: [&str; 2] = ["upperLabel", "height"];

#[derive(Clone, Copy, PartialEq)]
enum OrderBy {
    Asc,
    Desc,
}

struct LayoutOptions {
    squareRatio: f64,
    sort: Option<OrderBy>,
    leafDepth: Option<f64>,
}

/// upstream: `Pick<RectLike, 'width' | 'height'>`
#[derive(Clone, Copy)]
pub(super) struct Size {
    pub width: f64,
    pub height: f64,
}

fn getModel(node: &TreeNode) -> Model {
    node.getModel().expect("the node is not removed")
}

fn layoutNumber(node: &TreeNode, key: &str) -> f64 {
    node.getLayout().get(key).to_number()
}

pub fn treemapLayout() -> StageHandler {
    StageHandler::series(Some(SERIES_TYPE_TREEMAP), reset)
}

fn reset(seriesModel: &Rc<SeriesModel>, _ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
    // Layout result in each node:
    // {x, y, width, height, area, borderWidth}
    let refContainer = getRefContainer(seriesModel, api);
    let layoutInfo = getLayoutRect(&seriesModel.getBoxLayoutParams(), &refContainer, &Value::Undefined);

    // Fetch payload info.
    let payloadType = payload.get("type");
    let targetInfo = retrieveTargetInfo(payload, &TARGET_PAYLOAD_TYPES, seriesModel);
    let rootRect = if payloadType.is("treemapRender") || payloadType.is("treemapMove") {
        payload.get("rootRect").as_object()
    } else {
        None
    };
    let viewRoot = getViewRoot(seriesModel);
    let viewAbovePath = getPathToRoot(&viewRoot);

    if !payloadType.is("treemapMove") {
        let mut needClampZoom = false;
        let layoutSize = Size { width: layoutInfo.width, height: layoutInfo.height };
        let mut rootSize = if payloadType.is("treemapZoomToNode") {
            needClampZoom = true;
            estimateRootSize(seriesModel, targetInfo.as_ref(), &viewRoot, layoutSize)
        } else if let Some(rootRect) = rootRect {
            needClampZoom = true;
            Size { width: rootRect.at("width").to_number(), height: rootRect.at("height").to_number() }
        } else {
            layoutSize
        };

        if needClampZoom {
            let mut zoom = calculateCurrentZoom(layoutSize, rootSize);
            zoom = treemapClampZoom(zoom, seriesModel);
            rootSize.width = layoutInfo.width * zoom;
            rootSize.height = layoutInfo.height * zoom;
        }

        let options = {
            let seriesOption = seriesModel.option();
            let sort = seriesOption.get("sort");
            LayoutOptions {
                squareRatio: seriesOption.get("squareRatio").to_number(),
                sort: match sort.as_str() {
                    Some("asc") => Some(OrderBy::Asc),
                    // Default to be desc order.
                    _ if sort.truthy() => Some(OrderBy::Desc),
                    _ => None,
                },
                leafDepth: Some(seriesOption.get("leafDepth")).filter(|depth| !depth.is_nullish()).map(Value::to_number),
            }
        };

        // layout should be cleared because using updateView but not update.
        viewRoot.hostTree.upgrade().expect("the host tree of the view root exists").clearLayouts();

        // TODO
        // optimize: if out of view clip, do not layout.
        // But take care that if do not render node out of view clip,
        // how to calculate start po

        viewRoot.setLayout(
            &obj! {
                x: 0.0,
                y: 0.0,
                width: rootSize.width,
                height: rootSize.height,
                area: rootSize.width * rootSize.height
            },
            false,
        );

        squarify(&viewRoot, &options, false, 0);

        // Supplement layout.
        let viewRootLayout = viewRoot.getLayout().as_object().cloned().unwrap_or_default();
        for (index, node) in viewAbovePath.iter().enumerate() {
            let childValue = viewAbovePath.get(index + 1).unwrap_or(&viewRoot).getValue(None);
            let mut layout = obj! { dataExtent: vec![childValue, childValue], borderWidth: 0.0, upperHeight: 0.0 };
            layout.extend(&viewRootLayout);
            node.setLayout(&layout, false);
        }
    }

    let treeRoot = seriesModel.getData().tree().expect("the data of a treemap series hosts a tree").root();

    treeRoot.setLayout(
        &calculateRootPosition(Size { width: layoutInfo.width, height: layoutInfo.height }, rootRect, targetInfo.as_ref()),
        true,
    );

    setLayoutInfo(seriesModel, layoutInfo);

    // FIXME: narrow down pruning boungding rect.
    // Currently ec width/height is used becuases clip is not supported.
    prunning(
        &treeRoot,
        // Transform to base element coordinate system.
        BoundingRect::new(-layoutInfo.x, -layoutInfo.y, api.getWidth(), api.getHeight()),
        &viewAbovePath,
        &viewRoot,
        0,
    );
}

/// Layout treemap with squarify algorithm.
/// The original presentation of this algorithm
/// was made by Mark Bruls, Kees Huizing, and Jarke J. van Wijk
/// <https://graphics.ethz.ch/teaching/scivis_common/Literature/squarifiedTreeMaps.pdf>.
/// The implementation of this algorithm was originally copied from "d3.js"
/// <https://github.com/d3/d3/blob/9cc9a875e636a1dcf36cc1e07bdf77e1ad6e2c74/src/layout/treemap.js>
/// with some modifications made for this program.
/// See the license statement at the head of this file.
fn squarify(node: &Rc<TreeNode>, options: &LayoutOptions, mut hideChildren: bool, depth: usize) {
    if node.isRemoved() {
        return;
    }

    let thisLayout = node.getLayout();
    let mut width = thisLayout.get("width").to_number();
    let mut height = thisLayout.get("height").to_number();

    // Considering border and gap
    let nodeModel = getModel(node);
    let borderWidth = nodeModel.get(PATH_BORDER_WIDTH).to_number();
    let halfGapWidth = nodeModel.get(PATH_GAP_WIDTH).to_number() / 2.0;
    let upperLabelHeight = getUpperLabelHeight(&nodeModel);
    let upperHeight = mathMax(borderWidth, upperLabelHeight);
    let layoutOffset = borderWidth - halfGapWidth;
    let layoutOffsetUpper = upperHeight - halfGapWidth;

    node.setLayout(
        &obj! { borderWidth: borderWidth, upperHeight: upperHeight, upperLabelHeight: upperLabelHeight },
        true,
    );

    width = mathMax(width - 2.0 * layoutOffset, 0.0);
    height = mathMax(height - layoutOffset - layoutOffsetUpper, 0.0);

    let totalArea = width * height;
    let viewChildren = initChildren(node, &nodeModel, totalArea, options, hideChildren, depth);

    if viewChildren.is_empty() {
        return;
    }

    let mut rect = LayoutRowRect { xy: [layoutOffset, layoutOffsetUpper], wh: [width, height] };
    let mut rowFixedLength = mathMin(width, height);
    let mut best = f64::INFINITY; // the best row score so far
    let mut row = LayoutRow::default();

    let len = viewChildren.len();
    let mut i = 0;
    while i < len {
        let child = &viewChildren[i];

        let area = layoutNumber(child, "area");
        row.nodes.push(child.clone());
        row.area += area;
        let score = worst(&row, rowFixedLength, options.squareRatio);

        // continue with this orientation
        // (NaN, the result of an infinite size or an invalid `squareRatio`, gets no better in the other orientation:
        // with `score <= best` upstream tries forever.)
        if score <= best || score.is_nan() {
            i += 1;
            best = score;
        }
        // abort, and try a different orientation
        else {
            row.nodes.pop();
            row.area -= area;
            position(&row, rowFixedLength, &mut rect, halfGapWidth, false);
            rowFixedLength = mathMin(rect.wh[0], rect.wh[1]);
            row = LayoutRow::default();
            best = f64::INFINITY;
        }
    }

    if !row.nodes.is_empty() {
        position(&row, rowFixedLength, &mut rect, halfGapWidth, true);
    }

    if !hideChildren {
        let childrenVisibleMin = nodeModel.get("childrenVisibleMin");
        if !childrenVisibleMin.is_nullish() && totalArea < childrenVisibleMin.to_number() {
            hideChildren = true;
        }
    }

    for child in &viewChildren {
        squarify(child, options, hideChildren, depth + 1);
    }
}

/// Set area to each child, and calculate data extent for visual coding.
fn initChildren(
    node: &Rc<TreeNode>, nodeModel: &Model, totalArea: f64, options: &LayoutOptions, hideChildren: bool, depth: usize,
) -> Vec<Rc<TreeNode>> {
    let orderBy = options.sort;

    let overLeafDepth = options.leafDepth.is_some_and(|leafDepth| leafDepth <= depth as f64);

    let noChildren = || {
        node.viewChildren.replace(Vec::new());
        Vec::new()
    };

    // leafDepth has higher priority.
    if hideChildren && !overLeafDepth {
        return noChildren();
    }

    // Sort children, order by desc.
    let mut viewChildren: Vec<Rc<TreeNode>> =
        node.children.borrow().iter().filter(|child| !child.isRemoved()).cloned().collect();

    sort(&mut viewChildren, orderBy);

    let mut info = statistic(nodeModel, &viewChildren, orderBy);

    if info.sum == 0.0 {
        return noChildren();
    }

    info.sum = filterByThreshold(nodeModel, totalArea, info.sum, orderBy, &mut viewChildren);

    if info.sum == 0.0 {
        return noChildren();
    }

    // Set area to each child.
    for child in &viewChildren {
        let area = child.getValue(None) / info.sum * totalArea;
        // Do not use setLayout({...}, true), because it is needed to clear last layout.
        child.setLayout(&obj! { area: area }, false);
    }

    if overLeafDepth {
        if !viewChildren.is_empty() {
            node.setLayout(&obj! { isLeafRoot: true }, true);
        }
        viewChildren.clear();
    }

    node.viewChildren.replace(viewChildren.clone());
    node.setLayout(&obj! { dataExtent: info.dataExtent.to_vec() }, true);

    viewChildren
}

/// Consider 'visibleMin'. Modify viewChildren and get new sum.
fn filterByThreshold(
    nodeModel: &Model, totalArea: f64, mut sum: f64, orderBy: Option<OrderBy>, orderedChildren: &mut Vec<Rc<TreeNode>>,
) -> f64 {
    // visibleMin is not supported yet when no option.sort.
    let Some(orderBy) = orderBy else { return sum };

    let visibleMin = nodeModel.get("visibleMin").to_number();
    let len = orderedChildren.len();
    let mut deletePoint = len;

    // Always travel from little value to big value.
    for i in (0..len).rev() {
        let value = orderedChildren[if orderBy == OrderBy::Asc { len - i - 1 } else { i }].getValue(None);

        if value / sum * totalArea < visibleMin {
            deletePoint = i;
            sum -= value;
        }
    }

    if orderBy == OrderBy::Asc {
        orderedChildren.drain(..len - deletePoint);
    } else {
        orderedChildren.truncate(deletePoint);
    }

    sum
}

/// Sort
fn sort(viewChildren: &mut Vec<Rc<TreeNode>>, orderBy: Option<OrderBy>) {
    if let Some(orderBy) = orderBy {
        jsMath::sort(viewChildren, |a, b| {
            let (a, b) = if orderBy == OrderBy::Asc { (a, b) } else { (b, a) };
            let diff = a.getValue(None) - b.getValue(None);
            if diff == 0.0 { (a.dataIndex.get() - b.dataIndex.get()) as f64 } else { diff }
        });
    }
}

struct Statistic {
    sum: f64,
    dataExtent: [f64; 2],
}

/// Statistic
fn statistic(nodeModel: &Model, children: &[Rc<TreeNode>], orderBy: Option<OrderBy>) -> Statistic {
    // Calculate sum.
    let mut sum = 0.0;
    for child in children {
        sum += child.getValue(None);
    }

    // Statistic data extent for latter visual coding.
    // Notice: data extent should be calculate based on raw children
    // but not filtered view children, otherwise visual mapping will not
    // be stable when zoom (where children is filtered by visibleMin).

    let dimension = nodeModel.get("visualDimension");
    let mut dataExtent;

    // The same as area dimension.
    if children.is_empty() {
        dataExtent = [f64::NAN, f64::NAN];
    } else if let (true, Some(orderBy)) = (dimension.is("value"), orderBy) {
        dataExtent = [children[children.len() - 1].getValue(None), children[0].getValue(None)];
        if orderBy == OrderBy::Asc {
            dataExtent.reverse();
        }
    }
    // Other dimension.
    else {
        dataExtent = initExtentForUnion();
        for child in children {
            let value = child.getValue(visualDimension(&dimension));
            if value < dataExtent[0] {
                dataExtent[0] = value;
            }
            if value > dataExtent[1] {
                dataExtent[1] = value;
            }
        }
    }

    Statistic { sum, dataExtent }
}

/// The `visualDimension` for `node.getValue`, where upstream has `dimension || 'value'`
pub(super) fn visualDimension(dimension: &Value) -> Option<DimensionLoose> {
    dimension.truthy().then(|| dimension.into())
}

#[derive(Default)]
struct LayoutRow {
    nodes: Vec<Rc<TreeNode>>,
    area: f64,
}

struct LayoutRowRect {
    xy: [f64; 2],
    wh: [f64; 2],
}

/// Computes the score for the specified row,
/// as the worst aspect ratio.
fn worst(row: &LayoutRow, rowFixedLength: f64, ratio: f64) -> f64 {
    let mut areaMax = 0.0;
    let mut areaMin = f64::INFINITY;

    for node in &row.nodes {
        let area = layoutNumber(node, "area");
        if area != 0.0 && !area.is_nan() {
            if area < areaMin {
                areaMin = area;
            }
            if area > areaMax {
                areaMax = area;
            }
        }
    }

    let squareArea = row.area * row.area;
    let f = rowFixedLength * rowFixedLength * ratio;

    if squareArea != 0.0 && !squareArea.is_nan() {
        mathMax((f * areaMax) / squareArea, squareArea / (f * areaMin))
    } else {
        f64::INFINITY
    }
}

/// Positions the specified row of nodes. Modifies `rect`.
fn position(row: &LayoutRow, rowFixedLength: f64, rect: &mut LayoutRowRect, halfGapWidth: f64, flush: bool) {
    // When rowFixedLength === rect.width,
    // it is horizontal subdivision,
    // rowFixedLength is the width of the subdivision,
    // rowOtherLength is the height of the subdivision,
    // and nodes will be positioned from left to right.

    // wh[idx0WhenH] means: when horizontal,
    //      wh[idx0WhenH] => wh[0] => 'width'.
    //      xy[idx1WhenH] => xy[1] => 'y'.
    let idx0WhenH = if rowFixedLength == rect.wh[0] { 0 } else { 1 };
    let idx1WhenH = 1 - idx0WhenH;
    let xy = ["x", "y"];
    let wh = ["width", "height"];

    let mut last = rect.xy[idx0WhenH];
    let mut rowOtherLength = if rowFixedLength != 0.0 { row.area / rowFixedLength } else { 0.0 };

    if flush || rowOtherLength > rect.wh[idx1WhenH] {
        rowOtherLength = rect.wh[idx1WhenH]; // over+underflow
    }
    let rowLen = row.nodes.len();
    for (i, node) in row.nodes.iter().enumerate() {
        let mut nodeLayout = Object::new();
        let step = if rowOtherLength != 0.0 { layoutNumber(node, "area") / rowOtherLength } else { 0.0 };

        let wh1 = mathMax(rowOtherLength - 2.0 * halfGapWidth, 0.0);
        nodeLayout.set(wh[idx1WhenH], wh1);

        // We use Math.max/min to avoid negative width/height when considering gap width.
        let remain = rect.xy[idx0WhenH] + rect.wh[idx0WhenH] - last;
        let modWH = if i == rowLen - 1 || remain < step { remain } else { step };
        let wh0 = mathMax(modWH - 2.0 * halfGapWidth, 0.0);
        nodeLayout.set(wh[idx0WhenH], wh0);

        nodeLayout.set(xy[idx1WhenH], rect.xy[idx1WhenH] + mathMin(halfGapWidth, wh1 / 2.0));
        nodeLayout.set(xy[idx0WhenH], last + mathMin(halfGapWidth, wh0 / 2.0));

        last += modWH;
        node.setLayout(&nodeLayout, true);
    }

    rect.xy[idx1WhenH] += rowOtherLength;
    rect.wh[idx1WhenH] -= rowOtherLength;
}

// Return containerSize as default.
fn estimateRootSize(
    seriesModel: &SeriesModel, targetInfo: Option<&Rc<TreeNode>>, viewRoot: &Rc<TreeNode>, containerSize: Size,
) -> Size {
    // If targetInfo.node exists, we zoom to the node,
    // so estimate whole width and height by target node.
    let Some(mut currNode) = targetInfo.filter(|node| !Rc::ptr_eq(node, viewRoot)).cloned() else {
        return containerSize;
    };
    let containerWidth = containerSize.width;
    let containerHeight = containerSize.height;

    let viewArea = containerWidth * containerHeight;
    let mut area = viewArea * seriesModel.option().get("zoomToNodeRatio").to_number();

    loop {
        let Some(parent) = currNode.parentNode.borrow().upgrade() else { break };
        let mut sum = 0.0;
        for sibling in parent.children.borrow().iter() {
            sum += sibling.getValue(None);
        }
        let currNodeValue = currNode.getValue(None);
        if currNodeValue == 0.0 {
            return containerSize;
        }
        area *= sum / currNodeValue;

        // Considering border, suppose aspect ratio is 1.
        let parentModel = getModel(&parent);
        let borderWidth = parentModel.get(PATH_BORDER_WIDTH).to_number();
        let upperHeight = mathMax(borderWidth, getUpperLabelHeight(&parentModel));
        area += 4.0 * borderWidth * borderWidth + (3.0 * borderWidth + upperHeight) * area.powf(0.5);

        if area > MAX_SAFE_INTEGER {
            area = MAX_SAFE_INTEGER;
        }

        currNode = parent;
    }

    if area < viewArea {
        area = viewArea;
    }
    let scale = (area / viewArea).powf(0.5);

    Size { width: containerWidth * scale, height: containerHeight * scale }
}

// Root position based on coord of containerGroup
fn calculateRootPosition(layoutInfo: Size, rootRect: Option<&Object>, targetInfo: Option<&Rc<TreeNode>>) -> Object {
    if let Some(rootRect) = rootRect {
        return obj! { x: rootRect.at("x").clone(), y: rootRect.at("y").clone() };
    }

    // If targetInfo is fetched by 'retrieveTargetInfo',
    // old tree and new tree are the same tree,
    // so the node still exists and we can visit it.

    let layout = targetInfo.map(|targetNode| targetNode.getLayout()).unwrap_or_default();
    if !layout.truthy() {
        return obj! { x: 0.0, y: 0.0 };
    }

    // Transform coord from local to container.
    let mut targetCenter = [layout.get("width").to_number() / 2.0, layout.get("height").to_number() / 2.0];
    let mut node = targetInfo.cloned();
    while let Some(current) = node {
        let nodeLayout = current.getLayout();
        targetCenter[0] += nodeLayout.get("x").to_number();
        targetCenter[1] += nodeLayout.get("y").to_number();
        node = current.parentNode.borrow().upgrade();
    }

    obj! { x: layoutInfo.width / 2.0 - targetCenter[0], y: layoutInfo.height / 2.0 - targetCenter[1] }
}

// Mark nodes visible for prunning when visual coding and rendering.
// Prunning depends on layout and root position, so we have to do it after layout.
fn prunning(
    node: &Rc<TreeNode>, clipRect: BoundingRect, viewAbovePath: &[Rc<TreeNode>], viewRoot: &Rc<TreeNode>, depth: usize,
) {
    let nodeLayout = node.getLayout();
    let nodeInViewAbovePath = viewAbovePath.get(depth);
    let isAboveViewRoot = nodeInViewAbovePath.is_some_and(|nodeInViewAbovePath| Rc::ptr_eq(nodeInViewAbovePath, node));

    if (nodeInViewAbovePath.is_some() && !isAboveViewRoot)
        || (depth == viewAbovePath.len() && !Rc::ptr_eq(node, viewRoot))
    {
        return;
    }

    let number = |key: &str| nodeLayout.get(key).to_number();
    let nodeRect = BoundingRect { x: number("x"), y: number("y"), width: number("width"), height: number("height") };

    node.setLayout(
        &obj! {
            // isInView means: viewRoot sub tree + viewAbovePath
            isInView: true,
            // invisible only means: outside view clip so that the node can not
            // see but still layout for animation preparation but not render.
            invisible: !isAboveViewRoot
                && !BoundingRect::intersect(&clipRect, &nodeRect, None, &Default::default(), None),
            isAboveViewRoot: isAboveViewRoot
        },
        true,
    );

    // Transform to child coordinate.
    let childClipRect =
        BoundingRect::new(clipRect.x - nodeRect.x, clipRect.y - nodeRect.y, clipRect.width, clipRect.height);

    let viewChildren = node.viewChildren.borrow().clone();
    for child in &viewChildren {
        prunning(child, childClipRect, viewAbovePath, viewRoot, depth + 1);
    }
}

fn getUpperLabelHeight(model: &Model) -> f64 {
    if model.get(PATH_UPPER_LABEL_SHOW).truthy() { model.get(PATH_UPPER_LABEL_HEIGHT).to_number() } else { 0.0 }
}

pub(super) fn calculateCurrentZoom(baseSize: Size, currSize: Size) -> f64 {
    // width ratio and height ratio are suppposed to be the same.
    let ratios = [currSize.width / baseSize.width, currSize.height / baseSize.height];
    ratios.into_iter().find(|ratio| *ratio != 0.0 && !ratio.is_nan()).unwrap_or(1.0)
}

pub(super) fn treemapClampZoom(zoom: f64, seriesModel: &SeriesModel) -> f64 {
    clampByZoomLimit(zoom, &seriesModel.getIgnoreParent("scaleLimit"))
}
