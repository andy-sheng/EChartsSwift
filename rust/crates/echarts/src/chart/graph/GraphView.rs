// Ported from echarts/src/chart/graph/GraphView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Value};
use zrender::core::platform;
use zrender::graphic::{Group, Path};
use zrender::El;

use super::adjustEdge::adjustEdge;
use super::circularLayoutHelper::{circularLayout, rotateNodeLabel, BasedOn};
use super::forceHelper::ForceLayout;
use super::graphHelper::{getNodeGlobalScale, getViewCoordSys, pointToLayout, setFixedNodePoint};
use super::graph_series::{getEdgeData, getGraph, graphSeriesState};
use super::simpleLayoutHelper::simpleLayoutEdge;
use crate::chart::helper::{LineDraw, Symbol, SymbolDraw};
use crate::component::helper::roamHelper::{isRoamPayloadHasZoom, updateRoamControllerSimply};
use crate::component::helper::thumbnailBridge::{
    getThumbnailBridge, ThumbnailBridge, ThumbnailBridgeRenderContentOpt,
};
use crate::component::helper::RoamController;
use crate::coord::view::{
    applyViewCoordSysTransToElement, getOwnRoamViewCoordSys, viewCoordSysCopyOverallMatrix, VIEW_COORD_SYS_TRANS_OVERALL,
};
use crate::coord::View as ViewCoordSys;
use crate::core::{Api, ExtensionAPI};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::innerStore::getECData;
use crate::view::{View, ViewHooks};

/// The members of the view. The timer and the listeners of the nodes keep a `Weak` of them.
struct GraphViewMembers {
    _symbolDraw: SymbolDraw,
    _lineDraw: LineDraw,

    _controller: RefCell<Option<Rc<RoamController>>>,

    _firstRender: Cell<bool>,

    _model: RefCell<Option<Rc<SeriesModel>>>,

    _api: RefCell<Option<Weak<dyn ExtensionAPI>>>,

    /// A `platform::setTimeout` id; `0` is none.
    _layoutTimeout: Cell<f64>,

    _layouting: Cell<bool>,

    _mainGroup: El,

    _active: Cell<bool>,
}

pub struct GraphView(Rc<GraphViewMembers>);

impl Default for GraphView {
    fn default() -> GraphView {
        GraphView(Rc::new(GraphViewMembers {
            _symbolDraw: SymbolDraw::default(),
            _lineDraw: LineDraw::default(),
            _controller: RefCell::default(),
            _firstRender: Cell::new(false),
            _model: RefCell::default(),
            _api: RefCell::default(),
            _layoutTimeout: Cell::new(0.0),
            _layouting: Cell::new(false),
            _mainGroup: Group::new(),
            _active: Cell::new(false),
        }))
    }
}

impl ViewHooks for GraphView {
    fn init(&self, this: &Rc<View>, _ecModel: &Rc<GlobalModel>, api: &Api) {
        let members = &self.0;
        let mainGroup = &members._mainGroup;
        members._controller.replace(Some(RoamController::new(&api.getZr())));

        mainGroup.add(&members._symbolDraw.group);
        mainGroup.add(&members._lineDraw.group);
        this.group.add(mainGroup);

        members._firstRender.set(true);
    }

    fn render(&self, _this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value) {
        let members = &self.0;
        let ownCoordSys = getOwnRoamViewCoordSys(seriesModel);

        members._model.replace(Some(seriesModel.clone()));
        members._api.replace(Some(Rc::downgrade(api)));
        members._active.set(true);
        let mainGroup = &members._mainGroup;

        if let Some((bridge, _)) = members._getThumbnailInfo() {
            bridge.reset(api);
        }

        let symbolDraw = &members._symbolDraw;
        let lineDraw = &members._lineDraw;
        if let Some(ownCoordSys) = &ownCoordSys {
            applyViewCoordSysTransToElement(
                mainGroup,
                VIEW_COORD_SYS_TRANS_OVERALL,
                ownCoordSys,
                if members._firstRender.get() { None } else { Some(&**seriesModel) },
            );
        }
        // Fix edge contact point with node
        adjustEdge(&getGraph(seriesModel), getNodeGlobalScale(seriesModel));

        let data = seriesModel.getData();
        symbolDraw.updateData(&data, Default::default());

        let edgeData = getEdgeData(seriesModel);
        // TODO: TYPE
        lineDraw.updateData(&edgeData);

        members._updateNodeAndLinkScale();

        if ownCoordSys.is_some() {
            let weakModel = Rc::downgrade(seriesModel);
            updateRoamControllerSimply(
                seriesModel,
                api,
                members._controller.borrow().as_ref().expect("`init` created the controller"),
                Rc::new(move |_, x, y| {
                    let coordSys = weakModel.upgrade().and_then(|seriesModel| seriesModel.coordinateSystem());
                    coordSys.is_some_and(|coordSys| coordSys.containPoint([x, y]))
                }),
                None,
                None,
                Value::Undefined,
                false,
            );
        }

        platform::clearTimeout(members._layoutTimeout.get());
        let forceLayout = graphSeriesState(seriesModel).forceLayout.borrow().clone();
        let layoutAnimation = seriesModel.get(["force", "layoutAnimation"]).truthy();
        if let Some(forceLayout) = &forceLayout {
            members._startForceLayoutIteration(forceLayout, layoutAnimation);
        }

        let layout = seriesModel.get("layout");

        let graph = getGraph(seriesModel);
        graph.eachNode(|node, _| {
            let idx = node.dataIndex.get() as usize;
            let (Some(el), Some(itemModel)) = (node.getGraphicEl(), node.getModel()) else { return };

            // Update draggable
            el.events.off(Some("drag"), None);
            el.events.off(Some("dragend"), None);
            let draggable = itemModel.get("draggable").truthy();
            if draggable {
                // (The data keeps the elements alive, so their listeners must not do that with the data.)
                let weakMembers = Rc::downgrade(members);
                let weakForceLayout = forceLayout.as_ref().map(Rc::downgrade);
                let weakModel = Rc::downgrade(seriesModel);
                let weakData = Rc::downgrade(&data);
                let weakNode = Rc::downgrade(node);
                let weakEl = Rc::downgrade(&el);
                let layout = layout.clone();
                el.events.on("drag", move |e| {
                    let (Some(members), Some(seriesModel)) = (weakMembers.upgrade(), weakModel.upgrade()) else { return };
                    let (Some(data), Some(node), Some(el)) = (weakData.upgrade(), weakNode.upgrade(), weakEl.upgrade())
                    else {
                        return;
                    };
                    let position = || [el.tf().x, el.tf().y];
                    match layout.as_str() {
                        Some("force") => {
                            let Some(forceLayout) = weakForceLayout.as_ref().and_then(Weak::upgrade) else { return };
                            forceLayout.warmUp();
                            if !members._layouting.get() {
                                members._startForceLayoutIteration(&forceLayout, layoutAnimation);
                            }
                            forceLayout.setFixed(idx);
                            // Write position back to layout
                            // (It is where the first step has put the element, if the iteration has started above.)
                            data.setItemLayout(idx, pointToLayout(position()));
                        }
                        Some("circular") => {
                            // mark node fixed
                            setFixedNodePoint(&node, position());
                            // recalculate circular layout
                            circularLayout(&seriesModel, BasedOn::SymbolSize, Some((&node, [e.offsetX, e.offsetY])));
                            members.updateLayout(&seriesModel);
                        }
                        // case 'none':
                        _ => {
                            data.setItemLayout(idx, pointToLayout(position()));
                            // update edge
                            simpleLayoutEdge(&getGraph(&seriesModel), &seriesModel);
                            members.updateLayout(&seriesModel);
                        }
                    }
                });
                let weakForceLayout = forceLayout.as_ref().map(Rc::downgrade);
                el.events.on("dragend", move |_| {
                    if let Some(forceLayout) = weakForceLayout.as_ref().and_then(Weak::upgrade) {
                        forceLayout.setUnfixed(idx);
                    }
                });
            }
            Symbol::setDraggable(&el, draggable, itemModel.get("cursor").truthy());

            let focus = itemModel.get(["emphasis", "focus"]);

            if focus.is("adjacency") {
                getECData(&el).borrow_mut().focus = node.getAdjacentDataIndices().into();
            }
        });

        graph.eachEdge(|edge, _| {
            let (Some(el), Some(edgeModel)) = (edge.getGraphicEl(), edge.getModel()) else { return };
            let focus = edgeModel.get(["emphasis", "focus"]);

            if focus.is("adjacency") {
                getECData(&el).borrow_mut().focus = obj! {
                    edge: vec![Value::Num(edge.dataIndex.get() as f64)],
                    node: vec![
                        Value::Num(edge.node1().dataIndex.get() as f64),
                        Value::Num(edge.node2().dataIndex.get() as f64),
                    ]
                }
                .into();
            }
        });

        let circularRotateLabel = layout.is("circular") && seriesModel.get(["circular", "rotateLabel"]).truthy();
        let cx = data.getLayout("cx").to_number();
        let cy = data.getLayout("cy").to_number();
        graph.eachNode(|node, _| rotateNodeLabel(node, circularRotateLabel, cx, cy));

        members._firstRender.set(false);
        // Force layout will render thumbnail when layout is finished.
        if forceLayout.is_none() {
            members._renderThumbnail(seriesModel, api);
        }
    }

    fn dispose(&self, this: &Rc<View>, ecModel: &Rc<GlobalModel>, api: &Api) {
        self.remove(this, ecModel, api);
        if let Some(controller) = self.0._controller.borrow().as_ref() {
            controller.dispose();
        }
    }

    fn __updateOnOwnRoam(&self, _this: &Rc<View>, payload: &Value, seriesModel: &Rc<ComponentModel>, api: &Api) {
        let members = &self.0;
        let Some(ownCoordSys) = getOwnRoamViewCoordSys(seriesModel).filter(|_| members._active.get()) else { return };

        applyViewCoordSysTransToElement(&members._mainGroup, VIEW_COORD_SYS_TRANS_OVERALL, &ownCoordSys, None);

        if isRoamPayloadHasZoom(payload) {
            members._updateNodeAndLinkScale();
            adjustEdge(&getGraph(seriesModel), getNodeGlobalScale(seriesModel));
            members._lineDraw.updateLayout();
            // Only update label layout on zoom
            api.updateLabelLayout();
        }
        members._updateThumbnailWindow(api);
    }

    fn updateLayout(
        &self, _this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, _api: &Api, _: &Value,
    ) {
        self.0.updateLayout(seriesModel);
    }

    fn remove(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        let members = &self.0;
        members._active.set(false);
        platform::clearTimeout(members._layoutTimeout.replace(0.0));
        members._layouting.set(false);

        members._symbolDraw.remove(false);
        members._lineDraw.remove();
        if let Some(controller) = members._controller.borrow().as_ref() {
            controller.disable();
        }
    }
}

impl GraphViewMembers {
    fn _startForceLayoutIteration(self: &Rc<Self>, forceLayout: &Rc<ForceLayout>, layoutAnimation: bool) {
        self.step(forceLayout, layoutAnimation, false);
    }

    /// upstream: `step` of `_startForceLayoutIteration`
    fn step(self: &Rc<Self>, forceLayout: &Rc<ForceLayout>, layoutAnimation: bool, mut firstRendered: bool) {
        loop {
            let stopped = forceLayout.step();

            let model = self._model.borrow().clone();
            let api = self._api.borrow().as_ref().and_then(Weak::upgrade);
            let (Some(model), Some(api)) = (model, api) else { return };
            self.updateLayout(&model);
            if stopped || !firstRendered {
                firstRendered = true;
                self._renderThumbnail(&model, &api);
            }
            self._layouting.set(!stopped);
            if stopped {
                return;
            }
            if layoutAnimation {
                let this = Rc::downgrade(self);
                let forceLayout = forceLayout.clone();
                let step = move || {
                    if let Some(this) = this.upgrade() {
                        this.step(&forceLayout, layoutAnimation, firstRendered);
                    }
                };
                self._layoutTimeout.set(platform::setTimeout(step, 16.0));
                return;
            }
        }
    }

    fn _updateNodeAndLinkScale(&self) {
        let Some(seriesModel) = self._model.borrow().clone() else { return };
        let data = seriesModel.getData();

        let nodeScale = getNodeGlobalScale(&seriesModel);

        data.eachItemGraphicEl(|el, _| Symbol::setSymbolScale(el, nodeScale));
    }

    fn updateLayout(&self, seriesModel: &SeriesModel) {
        if !self._active.get() {
            return;
        }

        adjustEdge(&getGraph(seriesModel), getNodeGlobalScale(seriesModel));

        self._symbolDraw.updateLayout(&Default::default());
        self._lineDraw.updateLayout();
    }

    /// Get thumbnail data structure only if supported.
    fn _getThumbnailInfo(&self) -> Option<(Rc<dyn ThumbnailBridge>, Rc<ViewCoordSys>)> {
        let model = self._model.borrow().clone()?;
        let coordSys = getViewCoordSys(&model)?;
        Some((getThumbnailBridge(&model)?, coordSys))
    }

    fn _updateThumbnailWindow(&self, api: &Api) {
        if let Some((bridge, coordSys)) = self._getThumbnailInfo() {
            bridge.updateWindow(viewCoordSysCopyOverallMatrix(&coordSys), api);
        }
    }

    fn _renderThumbnail(&self, seriesModel: &SeriesModel, api: &Api) {
        let Some((bridge, coordSys)) = self._getThumbnailInfo() else { return };

        let bridgeGroup = Group::new();
        let symbolNodes = self._symbolDraw.group.children();
        let lineNodes = self._lineDraw.group.children();

        let lineGroup = Group::new();
        let symbolGroup = Group::new();
        bridgeGroup.add(&symbolGroup);
        bridgeGroup.add(&lineGroup);

        // TODO: reuse elements for performance in large graph?
        for node in symbolNodes {
            // (Upstream throws an error for a symbol that is an image.)
            let Some(sub) = node.childAt(0) else { continue };
            let Some(subThumbnail) = cloneForThumbnail(&sub) else { continue };
            let [x, y] = [node.tf().x, node.tf().y];
            let [scaleX, scaleY] = [sub.tf().scaleX, sub.tf().scaleY];
            subThumbnail.setShape(&obj! {
                width: scaleX,
                height: scaleY,
                x: x - scaleX / 2.0,
                y: y - scaleY / 2.0
            });
            symbolGroup.add(&subThumbnail);
        }

        for node in lineNodes {
            if let Some(lineThumbnail) = node.childAt(0).and_then(|line| cloneForThumbnail(&line)) {
                lineGroup.add(&lineThumbnail);
            }
        }

        bridge.renderContent(ThumbnailBridgeRenderContentOpt {
            api: api.clone(),
            roamType: seriesModel.get("roam"),
            viewportRect: None,
            group: bridgeGroup,
            targetTrans: viewCoordSysCopyOverallMatrix(&coordSys),
        });
    }
}

/// A new path with the same shape and style. None if the element is not a path.
fn cloneForThumbnail(el: &El) -> Option<El> {
    let clone = Path::fromShape(el.cloneShape()?);
    clone.setStyle(&el.style().clone());
    clone.z2.set(151.0);
    Some(clone)
}
