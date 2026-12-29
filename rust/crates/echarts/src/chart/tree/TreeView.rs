// Ported from echarts/src/chart/tree/TreeView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::bbox;
use zrender::core::vector::VectorArray;
use zrender::core::PathProxy;
use zrender::graphic::shape::{BezierCurveShape, BuildOptions, Points};
use zrender::graphic::{Group, Path};
use zrender::El;

use crate::animation::basicTransition::{removeElement, updateProps, AnimateOrSetPropsOption};
use crate::chart::helper::{FadeOutOpt, Symbol, SymbolOpts};
use crate::component::helper::roamHelper::{
    createIsInSelfByPointerCheckerEl, createViewCoordSysSimply, isRoamPayloadHasZoom, updateRoamControllerSimply,
};
use crate::component::helper::RoamController;
use crate::coord::view::{
    applyViewCoordSysTransToElement, calcCompensationScaleToPreserveNodeSize, VIEW_COORD_SYS_TRANS_OVERALL,
};
use crate::core::Api;
use crate::data::{DiffOp, SeriesData, TreeNode};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::innerStore::getECData;
use crate::util::number::parsePercent;
use crate::util::states::{setDefaultStateProxy, setStatesFlag, setStatesStylesFromModel, HOVER_STATE_BLUR};
use crate::util::types::getECElement;
use crate::view::{View, ViewHooks};
use crate::visual::tokens;

use super::layoutHelper::radialCoordinate;
use super::tree_series::{getOrient, treeSeriesState};

/// upstream: the members that `TreeSymbol` adds to the symbol element
struct TreeSymbolMembers {
    __edge: RefCell<Option<El>>,

    __radialOldRawX: Cell<f64>,
    __radialOldRawY: Cell<f64>,
    __radialRawX: Cell<f64>,
    __radialRawY: Cell<f64>,

    __oldX: Cell<f64>,
    __oldY: Cell<f64>,
}

impl Default for TreeSymbolMembers {
    fn default() -> TreeSymbolMembers {
        // (NaN mirrors the undefined that the members of upstream start as.)
        TreeSymbolMembers {
            __edge: RefCell::default(),
            __radialOldRawX: Cell::new(f64::NAN),
            __radialOldRawY: Cell::new(f64::NAN),
            __radialRawX: Cell::new(f64::NAN),
            __radialRawY: Cell::new(f64::NAN),
            __oldX: Cell::new(f64::NAN),
            __oldY: Cell::new(f64::NAN),
        }
    }
}

fn treeSymbol(el: &El) -> Rc<TreeSymbolMembers> {
    el.inner()
}

zrender::shape! {
    /// upstream: `TreeEdgeShape`; `el.type` is `"path"`, that of the plain `Path` the upstream class extends
    TreeEdgeShape, "path" {
        /// `[x, y]`
        parentPoint: Value = Value::from(Vec::<Value>::new()),
        childPoints: Points = Rc::new(Vec::new()),
        orient: Str = Str::default(),
        forkPosition: Value = Value::Undefined,
    }
    {
        // upstream: `getDefaultStyle` returns `{stroke: tokens.color.neutral99, fill: null}`;
        // `neutral99` is `#000` in the default theme, which is what this flag stands for
        fn strokedByDefault(&self) -> bool {
            true
        }

        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let childPoints = &self.childPoints;
            let childLen = childPoints.len();
            if childLen == 0 {
                // (Upstream would throw on the missing points.)
                return;
            }
            let parentPoint = [self.parentPoint.at(0).to_number(), self.parentPoint.at(1).to_number()];
            let firstChildPos = childPoints[0];
            let lastChildPos = childPoints[childLen - 1];

            if childLen == 1 {
                ctx.moveTo(parentPoint[0], parentPoint[1]);
                ctx.lineTo(firstChildPos[0], firstChildPos[1]);
                return;
            }

            let orient = &self.orient;
            let forkDim = if orient == "TB" || orient == "BT" { 0 } else { 1 };
            let otherDim = 1 - forkDim;
            let forkPosition = parsePercent(&self.forkPosition, 1.0, 0.0);
            let mut tmpPoint = [0.0; 2];
            tmpPoint[forkDim] = parentPoint[forkDim];
            tmpPoint[otherDim] = parentPoint[otherDim] + (lastChildPos[otherDim] - parentPoint[otherDim]) * forkPosition;

            ctx.moveTo(parentPoint[0], parentPoint[1]);
            ctx.lineTo(tmpPoint[0], tmpPoint[1]);
            ctx.moveTo(firstChildPos[0], firstChildPos[1]);
            tmpPoint[forkDim] = firstChildPos[forkDim];
            ctx.lineTo(tmpPoint[0], tmpPoint[1]);
            tmpPoint[forkDim] = lastChildPos[forkDim];
            ctx.lineTo(tmpPoint[0], tmpPoint[1]);
            ctx.lineTo(lastChildPos[0], lastChildPos[1]);

            for i in 1..childLen - 1 {
                let point = childPoints[i];
                ctx.moveTo(point[0], point[1]);
                tmpPoint[forkDim] = point[forkDim];
                ctx.lineTo(tmpPoint[0], tmpPoint[1]);
            }
        }
    }
}

/// upstream: `TreeNodeLayout`
#[derive(Clone, Copy)]
struct TreeNodeLayout {
    x: f64,
    y: f64,
    rawX: f64,
    rawY: f64,
}

fn nodeLayout(layout: &Value) -> TreeNodeLayout {
    TreeNodeLayout {
        x: layout.get("x").to_number(),
        y: layout.get("y").to_number(),
        rawX: layout.get("rawX").to_number(),
        rawY: layout.get("rawY").to_number(),
    }
}

pub struct TreeView {
    _mainGroup: El,

    _controller: RefCell<Option<Rc<RoamController>>>,

    _data: RefCell<Option<Rc<SeriesData>>>,

    _min: Cell<Option<VectorArray>>,
    _max: Cell<Option<VectorArray>>,
    _firstRender: Cell<bool>,
}

impl Default for TreeView {
    fn default() -> TreeView {
        TreeView {
            _mainGroup: Group::new(),
            _controller: RefCell::default(),
            _data: RefCell::default(),
            _min: Cell::new(None),
            _max: Cell::new(None),
            _firstRender: Cell::new(false),
        }
    }
}

impl ViewHooks for TreeView {
    fn init(&self, this: &Rc<View>, _ecModel: &Rc<GlobalModel>, api: &Api) {
        self._controller.replace(Some(RoamController::new(&api.getZr())));
        this.group.add(&self._mainGroup);
        self._firstRender.set(true);
    }

    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value) {
        let data = seriesModel.getData();

        let layoutInfo = (*treeSeriesState(seriesModel).layoutInfo.borrow()).expect("the tree layout has run");

        let group = &self._mainGroup;

        let layout = seriesModel.get("layout");

        {
            let mut tf = group.tfMut();
            if layout.is("radial") {
                tf.x = layoutInfo.x + layoutInfo.width / 2.0;
                tf.y = layoutInfo.y + layoutInfo.height / 2.0;
            } else {
                tf.x = layoutInfo.x;
                tf.y = layoutInfo.y;
            }
        }
        group.dirty();

        self._updateViewCoordSys(this, seriesModel, api);

        updateRoamControllerSimply(
            seriesModel,
            api,
            self._controller.borrow().as_ref().expect("`init` created the controller"),
            createIsInSelfByPointerCheckerEl(&this.group),
            None,
            None,
            Value::Undefined,
            false,
        );

        let oldData = self._data.borrow().clone();

        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(newIdx) => {
                    if symbolNeedsDraw(&data, newIdx) {
                        // Create node and edge
                        updateNode(&data, newIdx, None, group, seriesModel);
                    }
                }
                DiffOp::Update(newIdx, oldIdx) => {
                    let oldData = oldData.as_ref().expect("an update op has old data");
                    let symbolEl = oldData.getItemGraphicEl(oldIdx);
                    if !symbolNeedsDraw(&data, newIdx) {
                        if let Some(symbolEl) = &symbolEl {
                            removeNode(oldData, oldIdx, symbolEl, group, seriesModel);
                        }
                        continue;
                    }
                    // Update node and edge
                    updateNode(&data, newIdx, symbolEl, group, seriesModel);
                }
                DiffOp::Remove(oldIdx) => {
                    let oldData = oldData.as_ref().expect("a remove op has old data");
                    let symbolEl = oldData.getItemGraphicEl(oldIdx);
                    // When remove a collapsed node of subtree, since the collapsed
                    // node haven't been initialized with a symbol element,
                    // you can't found it's symbol element through index.
                    // so if we want to remove the symbol element we should insure
                    // that the symbol element is not null.
                    if let Some(symbolEl) = &symbolEl {
                        removeNode(oldData, oldIdx, symbolEl, group, seriesModel);
                    }
                }
                _ => {}
            }
        }

        self._updateNodeAndLinkScale(seriesModel);

        if matches!(seriesModel.get("expandAndCollapse"), Value::Bool(true)) {
            data.eachItemGraphicEl(|el, dataIndex| {
                el.events.off(Some("click"), None);
                // (The listener must not own the chart: it keeps a `Weak` of the api.)
                let weakApi = Rc::downgrade(api);
                let seriesId = seriesModel.id.clone();
                el.events.on("click", move |_| {
                    let Some(api) = weakApi.upgrade() else { return };
                    api.dispatchAction(
                        obj! {
                            type: "treeExpandAndCollapse",
                            seriesId: seriesId.clone(),
                            dataIndex: dataIndex as f64
                        }
                        .into(),
                    );
                });
            });
        }
        self._data.replace(Some(data));

        self._firstRender.set(false);
    }

    fn __updateOnOwnRoam(&self, this: &Rc<View>, payload: &Value, seriesModel: &Rc<ComponentModel>, _api: &Api) {
        let coordSys = treeSeriesState(seriesModel).coordinateSystem.borrow().clone();
        if let Some(coordSys) = coordSys {
            applyViewCoordSysTransToElement(&this.group, VIEW_COORD_SYS_TRANS_OVERALL, &coordSys, None);
        }

        if isRoamPayloadHasZoom(payload) {
            self._updateNodeAndLinkScale(seriesModel);
        }
    }

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        if let Some(controller) = self._controller.borrow().as_ref() {
            controller.dispose();
        }
    }

    fn remove(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        self._mainGroup.removeAll();
        self._data.replace(None);
    }
}

impl TreeView {
    fn _updateViewCoordSys(&self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, api: &Api) {
        let data = seriesModel.getData();
        let mut points: Vec<VectorArray> = Vec::new();
        data.each::<&str>(&[], |_, idx| {
            let layout = data.getItemLayout(idx);
            if layout.truthy() {
                let x = layout.get("x").to_number();
                let y = layout.get("y").to_number();
                if !x.is_nan() && !y.is_nan() {
                    points.push([x, y]);
                }
            }
        });
        let (mut min, mut max) = bbox::fromPoints(&points).unwrap_or(([f64::NAN; 2], [f64::NAN; 2]));

        // If don't Store min max when collapse the root node after roam,
        // the root node will disappear.
        let oldMin = self._min.get();
        let oldMax = self._max.get();

        // If width or height is 0
        if max[0] - min[0] == 0.0 {
            min[0] = oldMin.map_or(min[0] - 1.0, |oldMin| oldMin[0]);
            max[0] = oldMax.map_or(max[0] + 1.0, |oldMax| oldMax[0]);
        }
        if max[1] - min[1] == 0.0 {
            min[1] = oldMin.map_or(min[1] - 1.0, |oldMin| oldMin[1]);
            max[1] = oldMax.map_or(max[1] + 1.0, |oldMax| oldMax[1]);
        }

        // Here we use viewCoordSys just for computing the 'position' and 'scale' of the group,
        // and 'treeRoam' action.
        let ownCoordSys =
            createViewCoordSysSimply(seriesModel, api, min[0], min[1], max[0] - min[0], max[1] - min[1], None);
        treeSeriesState(seriesModel).coordinateSystem.replace(Some(ownCoordSys.clone()));
        seriesModel.series.coordinateSystem.replace(Some(ownCoordSys.clone()));

        applyViewCoordSysTransToElement(
            &this.group,
            VIEW_COORD_SYS_TRANS_OVERALL,
            &ownCoordSys,
            if self._firstRender.get() { None } else { Some(&**seriesModel) },
        );

        self._min.set(Some(min));
        self._max.set(Some(max));
    }

    fn _updateNodeAndLinkScale(&self, seriesModel: &Rc<SeriesModel>) {
        let data = seriesModel.getData();
        let coordSys = treeSeriesState(seriesModel)
            .coordinateSystem
            .borrow()
            .clone()
            .expect("the view coord sys was created in render");
        let nodeScale = calcCompensationScaleToPreserveNodeSize(&coordSys, seriesModel);

        data.eachItemGraphicEl(|el, _idx| {
            Symbol::setSymbolScale(el, nodeScale);
        });
    }
}

fn symbolNeedsDraw(data: &SeriesData, dataIndex: usize) -> bool {
    let layout = data.getItemLayout(dataIndex);

    layout.truthy() && !layout.get("x").to_number().is_nan() && !layout.get("y").to_number().is_nan()
}

fn updateNode(data: &Rc<SeriesData>, dataIndex: usize, symbolEl: Option<El>, group: &El, seriesModel: &Rc<SeriesModel>) {
    // upstream: `isInit = !symbolEl`, which the match below branches on
    let tree = data.tree().expect("the data of a tree series hosts a tree");
    let node = tree.getNodeByDataIndex(dataIndex).expect("the drawn data index has a node");
    let itemModel = node.getModel().expect("the drawn node is not removed");
    let visualColor = node.getVisual("style").get("fill").clone();
    let symbolInnerColor = if !node.isExpand.get() && !node.children.borrow().is_empty() {
        visualColor
    } else {
        tokens::color::neutral00.into()
    };

    let virtualRoot = tree.root();

    let parentNode = node.parentNode.borrow().upgrade();
    let source = match &parentNode {
        Some(parentNode) if Rc::ptr_eq(parentNode, &virtualRoot) => node.clone(),
        Some(parentNode) => parentNode.clone(),
        None => node.clone(),
    };
    let sourceSymbolEl =
        (source.dataIndex.get() >= 0).then(|| data.getItemGraphicEl(source.dataIndex.get() as usize)).flatten();
    let sourceLayout = nodeLayout(&source.getLayout());
    let sourceOldLayout = match &sourceSymbolEl {
        Some(sourceSymbolEl) => {
            let sourceMembers = treeSymbol(sourceSymbolEl);
            TreeNodeLayout {
                x: sourceMembers.__oldX.get(),
                y: sourceMembers.__oldY.get(),
                rawX: sourceMembers.__radialOldRawX.get(),
                rawY: sourceMembers.__radialOldRawY.get(),
            }
        }
        None => sourceLayout,
    };
    let targetLayout = nodeLayout(&node.getLayout());

    let symbolEl = match symbolEl {
        None => {
            let symbolEl = Symbol::new(
                data,
                dataIndex,
                None,
                &SymbolOpts { symbolInnerColor, useNameLabel: true, ..Default::default() },
            );
            let mut tf = symbolEl.tfMut();
            tf.x = sourceOldLayout.x;
            tf.y = sourceOldLayout.y;
            drop(tf);
            symbolEl
        }
        Some(symbolEl) => {
            Symbol::updateData(
                &symbolEl,
                data,
                dataIndex,
                None,
                &SymbolOpts { symbolInnerColor, useNameLabel: true, ..Default::default() },
            );
            symbolEl
        }
    };

    let members = treeSymbol(&symbolEl);
    members.__radialOldRawX.set(members.__radialRawX.get());
    members.__radialOldRawY.set(members.__radialRawY.get());
    members.__radialRawX.set(targetLayout.rawX);
    members.__radialRawY.set(targetLayout.rawY);

    group.add(&symbolEl);
    data.setItemGraphicEl(dataIndex, Some(&symbolEl));

    members.__oldX.set(symbolEl.tf().x);
    members.__oldY.set(symbolEl.tf().y);

    updateProps(&symbolEl, &obj! { x: targetLayout.x, y: targetLayout.y }, &**seriesModel, None);

    let symbolPath = Symbol::getSymbolPath(&symbolEl);

    if seriesModel.get("layout").is("radial") {
        let realRoot = virtualRoot.children.borrow()[0].clone();
        let rootLayout = nodeLayout(&realRoot.getLayout());
        let length = realRoot.children.borrow().len();
        let mut rad;
        let isLeft;

        if targetLayout.x == rootLayout.x && node.isExpand.get() && !realRoot.children.borrow().is_empty() {
            let realRootChildren = realRoot.children.borrow();
            let center = [
                (nodeLayout(&realRootChildren[0].getLayout()).x + nodeLayout(&realRootChildren[length - 1].getLayout()).x)
                    / 2.0,
                (nodeLayout(&realRootChildren[0].getLayout()).y + nodeLayout(&realRootChildren[length - 1].getLayout()).y)
                    / 2.0,
            ];
            rad = (center[1] - rootLayout.y).atan2(center[0] - rootLayout.x);
            if rad < 0.0 {
                rad += PI * 2.0;
            }
            isLeft = center[0] < rootLayout.x;
            if isLeft {
                rad -= PI;
            }
        } else {
            rad = (targetLayout.y - rootLayout.y).atan2(targetLayout.x - rootLayout.x);
            if rad < 0.0 {
                rad += PI * 2.0;
            }
            if node.children.borrow().is_empty() || (!node.children.borrow().is_empty() && !node.isExpand.get()) {
                isLeft = targetLayout.x < rootLayout.x;
                if isLeft {
                    rad -= PI;
                }
            } else {
                isLeft = targetLayout.x > rootLayout.x;
                if !isLeft {
                    rad -= PI;
                }
            }
        }

        let textPosition = if isLeft { "left" } else { "right" };
        let normalLabelModel = itemModel.getModel("label");
        let rotate = normalLabelModel.get("rotate");
        let labelRotateRadian = rotate.to_number() * (PI / 180.0);

        if let Some(textContent) = symbolPath.getTextContent() {
            symbolPath.setTextConfig(&obj! {
                position: normalLabelModel.get("position").or_falsy(textPosition),
                rotation: if rotate.is_nullish() { -rad } else { labelRotateRadian },
                origin: "center"
            });
            textContent.setStyleValue("verticalAlign", "middle");
        }
    }

    // Handle status
    let focus = itemModel.get(["emphasis", "focus"]);
    let focusDataIndices: Option<Vec<isize>> = match focus.as_str() {
        Some("relative") => {
            Some(node.getAncestorsIndices().into_iter().chain(node.getDescendantIndices()).collect())
        }
        Some("ancestor") => Some(node.getAncestorsIndices()),
        Some("descendant") => Some(node.getDescendantIndices()),
        _ => None,
    };

    if let Some(focusDataIndices) = focusDataIndices {
        // Modify the focus to data indices.
        getECData(&symbolEl).borrow_mut().focus =
            focusDataIndices.into_iter().map(|idx| Value::from(idx as f64)).collect::<Vec<_>>().into();
    }

    drawEdge(seriesModel, &node, &virtualRoot, &symbolEl, &sourceOldLayout, &sourceLayout, &targetLayout, group);

    if members.__edge.borrow().is_some() {
        let weakData = Rc::downgrade(data);
        let node = node.clone();
        getECElement(&symbolEl).onHoverStateChange.replace(Some(Rc::new(move |symbolEl, toState| {
            if toState != "blur" {
                // NOTE: Ensure the parent elements will been blurred firstly.
                // According to the return of getAncestorsIndices and getDescendantIndices
                // TODO: A bit tricky.
                let Some(data) = weakData.upgrade() else { return };
                let parentEl = node
                    .parentNode
                    .borrow()
                    .upgrade()
                    .filter(|parentNode| parentNode.dataIndex.get() >= 0)
                    .and_then(|parentNode| data.getItemGraphicEl(parentNode.dataIndex.get() as usize));
                let parentBlurred =
                    parentEl.is_some_and(|parentEl| getECElement(&parentEl).hoverState.get() == HOVER_STATE_BLUR);
                if !parentBlurred {
                    if let Some(edge) = treeSymbol(symbolEl).__edge.borrow().as_ref() {
                        setStatesFlag(edge, toState);
                    }
                }
            }
        })));
    }
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::collapsible_if, clippy::nonminimal_bool)] // mirrors the upstream control flow
fn drawEdge(
    seriesModel: &Rc<SeriesModel>,
    node: &Rc<TreeNode>,
    virtualRoot: &Rc<TreeNode>,
    symbolEl: &El,
    sourceOldLayout: &TreeNodeLayout,
    sourceLayout: &TreeNodeLayout,
    targetLayout: &TreeNodeLayout,
    group: &El,
) {
    let itemModel = node.getModel().expect("the drawn node is not removed");
    let edgeShape = seriesModel.get("edgeShape");
    let layout = seriesModel.get("layout");
    let orient = getOrient(seriesModel);
    let curvature = seriesModel.get(["lineStyle", "curveness"]).to_number();
    let edgeForkPosition = seriesModel.get("edgeForkPosition");
    let lineStyle = itemModel.getModel("lineStyle").getLineStyle(&[]);
    let members = treeSymbol(symbolEl);
    // curve edge from node -> parent
    // polyline edge from node -> children
    if edgeShape.is("curve") {
        let parentNode = node.parentNode.borrow().upgrade();
        if let Some(_parentNode) = parentNode.filter(|parentNode| !Rc::ptr_eq(parentNode, virtualRoot)) {
            let edge = members.__edge.borrow().clone();
            let edge = edge.unwrap_or_else(|| {
                let edge = Path::new(BezierCurveShape::default());
                edge.setShape(&getEdgeShape(&layout, &orient, curvature, sourceOldLayout, sourceOldLayout));
                members.__edge.replace(Some(edge.clone()));
                edge
            });

            updateProps(
                &edge,
                &obj! { shape: getEdgeShape(&layout, &orient, curvature, sourceLayout, targetLayout) },
                &**seriesModel,
                None,
            );
        }
    } else if edgeShape.is("polyline") {
        if layout.is("orthogonal") {
            if !Rc::ptr_eq(node, virtualRoot) && !node.children.borrow().is_empty() && node.isExpand.get() {
                let children = node.children.borrow().clone();
                let mut childPoints: Vec<VectorArray> = Vec::new();
                for child in &children {
                    let childLayout = child.getLayout();
                    childPoints.push([childLayout.get("x").to_number(), childLayout.get("y").to_number()]);
                }

                let edge = members.__edge.borrow().clone();
                let edge = edge.unwrap_or_else(|| {
                    let edge = Path::new(TreeEdgeShape {
                        parentPoint: vec![targetLayout.x, targetLayout.y].into(),
                        childPoints: Rc::new(vec![[targetLayout.x, targetLayout.y]]),
                        orient: orient.clone(),
                        forkPosition: edgeForkPosition.clone(),
                    });
                    members.__edge.replace(Some(edge.clone()));
                    edge
                });
                updateProps(
                    &edge,
                    &obj! {
                        shape: obj! {
                            parentPoint: vec![targetLayout.x, targetLayout.y],
                            childPoints: Value::from(
                                childPoints
                                    .iter()
                                    .map(|point| Value::from(vec![point[0], point[1]]))
                                    .collect::<Vec<_>>()
                            )
                        }
                    },
                    &**seriesModel,
                    None,
                );
            }
        }
        // (Upstream throws in dev mode otherwise: the polyline edgeShape can only be used in orthogonal layout.)
    }

    // show all edge when edgeShape is 'curve', filter node `isExpand` is false when edgeShape is 'polyline'
    let edge = members.__edge.borrow().clone();
    if let Some(edge) = edge {
        if !(edgeShape.is("polyline") && !node.isExpand.get()) {
            let mut style = obj! { strokeNoScale: true, fill: Value::Null };
            style.defaults(&lineStyle);
            edge.useStyle(style);

            setStatesStylesFromModel(&edge, &itemModel, "lineStyle", None);
            setDefaultStateProxy(&edge);

            group.add(&edge);
        }
    }
}

fn removeNodeEdge(
    node: &Rc<TreeNode>,
    data: &Rc<SeriesData>,
    group: &El,
    seriesModel: &Rc<SeriesModel>,
    removeAnimationOpt: &Object,
) {
    let tree = data.tree().expect("the data of a tree series hosts a tree");
    let virtualRoot = tree.root();
    let (source, sourceLayout) = getSourceNode(&virtualRoot, node);

    let symbolEl =
        (node.dataIndex.get() >= 0).then(|| data.getItemGraphicEl(node.dataIndex.get() as usize)).flatten();

    let Some(symbolEl) = symbolEl else {
        return;
    };

    let sourceSymbolEl =
        (source.dataIndex.get() >= 0).then(|| data.getItemGraphicEl(source.dataIndex.get() as usize)).flatten();
    let sourceEdge = sourceSymbolEl.and_then(|sourceSymbolEl| treeSymbol(&sourceSymbolEl).__edge.borrow().clone());

    // 1. when expand the sub tree, delete the children node should delete the edge of
    // the source at the same time. because the polyline edge shape is only owned by the source.
    // 2.when the node is the only children of the source, delete the node should delete the edge of
    // the source at the same time. the same reason as above.
    let edge = treeSymbol(&symbolEl).__edge.borrow().clone().or_else(|| {
        if !source.isExpand.get() || source.children.borrow().len() == 1 {
            sourceEdge
        } else {
            None
        }
    });

    let edgeShape = seriesModel.get("edgeShape");
    let layoutOpt = seriesModel.get("layout");
    let orient: Str = seriesModel.get("orient").to_js_string().into();
    let curvature = seriesModel.get(["lineStyle", "curveness"]).to_number();

    if let Some(edge) = edge {
        let removedEdge = Rc::downgrade(&edge);
        let removedGroup = Rc::downgrade(group);
        let cb: Rc<dyn Fn()> = Rc::new(move || {
            if let (Some(edge), Some(group)) = (removedEdge.upgrade(), removedGroup.upgrade()) {
                group.remove(&edge);
            }
        });
        if edgeShape.is("curve") {
            removeElement(
                &edge,
                &obj! {
                    shape: getEdgeShape(&layoutOpt, &orient, curvature, &sourceLayout, &sourceLayout),
                    style: obj! {
                        opacity: 0.0
                    }
                },
                &**seriesModel,
                AnimateOrSetPropsOption {
                    cb: Some(cb),
                    removeOpt: Some(removeAnimationOpt.clone()),
                    ..Default::default()
                },
            );
        } else if edgeShape.is("polyline") && seriesModel.get("layout").is("orthogonal") {
            removeElement(
                &edge,
                &obj! {
                    shape: obj! {
                        parentPoint: vec![sourceLayout.x, sourceLayout.y],
                        childPoints: vec![Value::from(vec![sourceLayout.x, sourceLayout.y])]
                    },
                    style: obj! {
                        opacity: 0.0
                    }
                },
                &**seriesModel,
                AnimateOrSetPropsOption {
                    cb: Some(cb),
                    removeOpt: Some(removeAnimationOpt.clone()),
                    ..Default::default()
                },
            );
        }
    }
}

fn getSourceNode(virtualRoot: &Rc<TreeNode>, node: &Rc<TreeNode>) -> (Rc<TreeNode>, TreeNodeLayout) {
    let parentOrSelf = |node: &Rc<TreeNode>| {
        let parentNode = node.parentNode.borrow().upgrade();
        match parentNode {
            Some(parentNode) if Rc::ptr_eq(&parentNode, virtualRoot) => node.clone(),
            Some(parentNode) => parentNode,
            None => node.clone(),
        }
    };
    let mut source = parentOrSelf(node);
    loop {
        let sourceLayout = source.getLayout();
        if !sourceLayout.is_nullish() {
            return (source, nodeLayout(&sourceLayout));
        }
        source = parentOrSelf(&source);
    }
}

fn removeNode(data: &Rc<SeriesData>, dataIndex: usize, symbolEl: &El, group: &El, seriesModel: &Rc<SeriesModel>) {
    let tree = data.tree().expect("the data of a tree series hosts a tree");
    // (Upstream looks the old index up in the new data the same way; a vanished mapping would crash there.)
    let Some(node) = tree.getNodeByDataIndex(dataIndex) else { return };
    let virtualRoot = tree.root();

    let (_source, sourceLayout) = getSourceNode(&virtualRoot, &node);

    // Use same duration and easing with update to have more consistent animation.
    let removeAnimationOpt = obj! {
        duration: seriesModel.get("animationDurationUpdate").clone(),
        easing: seriesModel.get("animationEasingUpdate").clone()
    };

    let removedSymbol = Rc::downgrade(symbolEl);
    let removedGroup = Rc::downgrade(group);
    let removedData = Rc::downgrade(data);
    removeElement(
        symbolEl,
        &obj! {
            x: sourceLayout.x + 1.0,
            y: sourceLayout.y + 1.0
        },
        &**seriesModel,
        AnimateOrSetPropsOption {
            cb: Some(Rc::new(move || {
                if let (Some(symbolEl), Some(group)) = (removedSymbol.upgrade(), removedGroup.upgrade()) {
                    group.remove(&symbolEl);
                }
                if let Some(data) = removedData.upgrade() {
                    data.setItemGraphicEl(dataIndex, None);
                }
            })),
            removeOpt: Some(removeAnimationOpt.clone()),
            ..Default::default()
        },
    );

    Symbol::fadeOut(
        symbolEl,
        Rc::new(|| {}),
        &**seriesModel,
        FadeOutOpt { fadeLabel: true, animation: Some(removeAnimationOpt.clone()) },
    );

    // remove edge as parent node
    for childNode in node.children.borrow().clone() {
        removeNodeEdge(&childNode, data, group, seriesModel, &removeAnimationOpt);
    }
    // remove edge as child node
    removeNodeEdge(&node, data, group, seriesModel, &removeAnimationOpt);
}

fn getEdgeShape(
    layoutOpt: &Value,
    orient: &Str,
    curvature: f64,
    sourceLayout: &TreeNodeLayout,
    targetLayout: &TreeNodeLayout,
) -> Object {
    // upstream: `v || 0`
    let orZero = |v: f64| if v != 0.0 && !v.is_nan() { v } else { 0.0 };
    let x1;
    let x2;
    let y1;
    let y2;

    if layoutOpt.is("radial") {
        x1 = sourceLayout.rawX;
        y1 = sourceLayout.rawY;
        x2 = targetLayout.rawX;
        y2 = targetLayout.rawY;

        let radialCoor1 = radialCoordinate(x1, y1);
        let radialCoor2 = radialCoordinate(x1, y1 + (y2 - y1) * curvature);
        let radialCoor3 = radialCoordinate(x2, y2 + (y1 - y2) * curvature);
        let radialCoor4 = radialCoordinate(x2, y2);

        return obj! {
            x1: orZero(radialCoor1.x),
            y1: orZero(radialCoor1.y),
            x2: orZero(radialCoor4.x),
            y2: orZero(radialCoor4.y),
            cpx1: orZero(radialCoor2.x),
            cpy1: orZero(radialCoor2.y),
            cpx2: orZero(radialCoor3.x),
            cpy2: orZero(radialCoor3.y)
        };
    }

    // (NaN mirrors the undefined control points that upstream leaves on an unknown orient.)
    let mut cpx1 = f64::NAN;
    let mut cpy1 = f64::NAN;
    let mut cpx2 = f64::NAN;
    let mut cpy2 = f64::NAN;
    x1 = sourceLayout.x;
    y1 = sourceLayout.y;
    x2 = targetLayout.x;
    y2 = targetLayout.y;

    if orient == "LR" || orient == "RL" {
        cpx1 = x1 + (x2 - x1) * curvature;
        cpy1 = y1;
        cpx2 = x2 + (x1 - x2) * curvature;
        cpy2 = y2;
    }
    if orient == "TB" || orient == "BT" {
        cpx1 = x1;
        cpy1 = y1 + (y2 - y1) * curvature;
        cpx2 = x2;
        cpy2 = y2 + (y1 - y2) * curvature;
    }

    obj! {
        x1: x1,
        y1: y1,
        x2: x2,
        y2: y2,
        cpx1: cpx1,
        cpy1: cpy1,
        cpx2: cpx2,
        cpy2: cpy2
    }
}
