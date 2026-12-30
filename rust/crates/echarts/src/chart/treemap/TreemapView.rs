// Ported from echarts/src/chart/treemap/TreemapView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath::max as mathMax;
use zrender::core::platform::openLink;
use zrender::core::{matrix, BoundingRect};
use zrender::element::ElementHooks;
use zrender::graphic::normalizeCssArray;
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Group, Path};
use zrender::{El, Element};

use super::breadcrumb::Breadcrumb;
use super::treemapAction::TARGET_PAYLOAD_TYPES;
use super::treemapLayout::{calculateCurrentZoom, treemapClampZoom, Size};
use super::treemap_series::{getViewRoot, treemapSeriesState, SERIES_TYPE_TREEMAP};
use crate::animation::basicTransition::parseEasing;
use crate::chart::helper::treeHelper::{aboveViewRoot, retrieveTargetInfo};
use crate::component::helper::{RoamController, RoamEventParams, RoamOption, RoamOptionTriggerInfo, RoamOptionZInfo};
use crate::core::{Api, ExtensionAPI};
use crate::data::{DataDiffMode, DataDiffer, DiffOp, SeriesData, Tree, TreeNode, TreeTraverseAttr, TreeTraverseOption};
use crate::label::labelStyle::{
    getLabelStatesModels, seriesLabelFetcher, setLabelStyle, DefaultText, SetLabelStyleOpt, TextCommonParams,
};
use crate::model::mixin::{makeStyleMapper, StyleKeyMap};
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};
use crate::util::animation as animationUtil;
use crate::util::graphic::rectToObject;
use crate::util::innerStore::getECData;
use crate::util::layout::LayoutRect;
use crate::util::model::{convertOptionIdName, makeQueryConditionKindA};
use crate::util::states::{
    enableHoverFocus, isHighDownDispatcher, setAsHighDownDispatcher, setDefaultStateProxy, Z2_EMPHASIS_LIFT,
};
use crate::util::types::{getECElement, COMPONENT_MAIN_TYPE_SERIES};
use crate::view::{View, ViewHooks};

const DRAG_THRESHOLD: f64 = 3.0;
const PATH_LABEL_NOAMAL: &str = "label";
const PATH_UPPERLABEL_NORMAL: &str = "upperLabel";
// Should larger than emphasis states lift z
const Z2_BASE: f64 = Z2_EMPHASIS_LIFT * 10.0; // Should bigger than every z2.
const Z2_BG: f64 = Z2_EMPHASIS_LIFT * 2.0;
const Z2_CONTENT: f64 = Z2_EMPHASIS_LIFT * 3.0;

const STATE_ITEM_STYLE_KEY_MAP: StyleKeyMap = &[
    ("fill", "color"),
    // `borderColor` and `borderWidth` has been occupied,
    // so use `stroke` to indicate the stroke of the rect.
    ("stroke", "strokeColor"),
    ("lineWidth", "strokeWidth"),
    ("shadowBlur", "shadowBlur"),
    ("shadowOffsetX", "shadowOffsetX"),
    ("shadowOffsetY", "shadowOffsetY"),
    ("shadowColor", "shadowColor"),
    // Option decal is in `DecalObject` but style.decal is in `PatternObject`.
    // So do not transfer decal directly.
];
fn getStateItemStyle(model: &Model) -> Object {
    makeStyleMapper(STATE_ITEM_STYLE_KEY_MAP, model, &[], None, false)
}
fn getItemStyleNormal(model: &Model) -> Object {
    // Normal style props should include emphasis style props.
    let mut itemStyle = getStateItemStyle(model);
    // Clear styles set by emphasis.
    for key in ["stroke", "fill", "lineWidth"] {
        itemStyle.set(key, Value::Null);
    }
    itemStyle
}

/// The members of upstream's `RenderElementStorage` and `LastCfgStorage`
#[derive(Clone, Copy, PartialEq)]
enum StorageName {
    NodeGroup = 0,
    Background = 1,
    Content = 2,
}
use StorageName::{Background, Content, NodeGroup};

/// `{nodeGroup: [], background: [], content: []}`, by raw index. (Upstream has sparse arrays.)
struct Storage<T>([BTreeMap<usize, T>; 3]);

impl<T> Default for Storage<T> {
    fn default() -> Storage<T> {
        Storage(Default::default())
    }
}

impl<T> Storage<T> {
    fn of(&self, name: StorageName) -> &BTreeMap<usize, T> {
        &self.0[name as usize]
    }
    fn ofMut(&mut self, name: StorageName) -> &mut BTreeMap<usize, T> {
        &mut self.0[name as usize]
    }
    fn iter(&self) -> impl Iterator<Item = (StorageName, usize, &T)> {
        let names = [NodeGroup, Background, Content];
        names.into_iter().flat_map(|name| self.of(name).iter().map(move |(rawIndex, item)| (name, *rawIndex, item)))
    }
}

type RenderElementStorage = Storage<El>;

struct FoundTargetInfo {
    node: Rc<TreeNode>,
    // (`offsetX` and `offsetY` of upstream are not used.)
}

struct RenderResult {
    lastsForAnimation: Storage<LastCfg>,
    willDeleteEls: Vec<(StorageName, El)>,
    renderFinally: Rc<dyn Fn()>,
}

struct ReRoot {
    rootNodeGroup: Option<El>,
    /// 'drillDown' or 'rollUp'
    direction: Value,
}

#[derive(Default)]
struct LastCfg {
    oldPosition: Option<[f64; 2]>,
    oldShape: Option<Object>,
    fadein: bool,
}

/// upstream: `inner(el)`
#[derive(Default)]
struct TreemapElementInner {
    nodeWidth: Cell<f64>,
    nodeHeight: Cell<f64>,
    willDelete: Cell<bool>,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Ready,
    Animating,
}

pub struct TreemapView(Rc<TreemapViewState>);

impl Default for TreemapView {
    fn default() -> TreemapView {
        TreemapView(Rc::new_cyclic(|this| TreemapViewState {
            this: this.clone(),
            uid: RefCell::default(),
            _containerGroup: RefCell::default(),
            _breadcrumb: RefCell::default(),
            _controller: RefCell::default(),
            _oldTree: RefCell::default(),
            _state: Cell::new(State::Ready),
            _storage: RefCell::default(),
            seriesModel: RefCell::default(),
            api: RefCell::default(),
        }))
    }
}

/// The members of upstream's `TreemapView`, which its event listeners need as well
struct TreemapViewState {
    this: Weak<TreemapViewState>,
    uid: RefCell<Value>,

    _containerGroup: RefCell<Option<El>>,
    _breadcrumb: RefCell<Option<Breadcrumb>>,
    _controller: RefCell<Option<Rc<RoamController>>>,

    /// (With its data, which upstream's tree owns)
    _oldTree: RefCell<Option<(Rc<Tree>, Rc<SeriesData>)>>,

    _state: Cell<State>,

    _storage: RefCell<RenderElementStorage>,

    seriesModel: RefCell<Option<Rc<SeriesModel>>>,
    // (Weak: the api is the chart, which owns the view.)
    api: RefCell<Option<Weak<dyn ExtensionAPI>>>,
}

impl ViewHooks for TreemapView {
    fn render(
        &self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        let models = ecModel.queryComponents(&makeQueryConditionKindA(
            payload,
            COMPONENT_MAIN_TYPE_SERIES,
            SERIES_TYPE_TREEMAP,
        ));
        if !models.iter().any(|model| Rc::ptr_eq(model, seriesModel)) {
            return;
        }

        let view = &self.0;
        view.uid.replace(this.uid.clone().into());
        view.seriesModel.replace(Some(seriesModel.clone()));
        view.api.replace(Some(Rc::downgrade(api)));

        let targetInfo = retrieveTargetInfo(payload, &TARGET_PAYLOAD_TYPES, seriesModel);
        let payloadType = payload.get("type");
        let layoutInfo = treemapSeriesState(seriesModel).layoutInfo.get().expect("the treemap layout has run");
        let isInit = view._oldTree.borrow().is_none();

        // Mark new root when action is treemapRootToNode.
        let reRoot = targetInfo.as_ref().filter(|_| payloadType.is("treemapRootToNode")).map(|targetNode| ReRoot {
            rootNodeGroup: view._storage.borrow().of(NodeGroup).get(&targetNode.getRawIndex()).cloned(),
            direction: treemapSeriesState(seriesModel).rootToNodeDirection.borrow().clone(),
        });

        let containerGroup = view._giveContainerGroup(&this.group, &layoutInfo);
        let hasAnimation = seriesModel.get("animation").truthy();

        let renderResult = view._doRender(&containerGroup, seriesModel, reRoot.as_ref());
        if hasAnimation
            && !isInit
            && (!payloadType.truthy() || payloadType.is("treemapZoomToNode") || payloadType.is("treemapRootToNode"))
        {
            view._doAnimation(renderResult, seriesModel, reRoot.as_ref());
        } else {
            (renderResult.renderFinally)();
        }

        view._resetController(api);

        view._renderBreadcrumb(&this.group, seriesModel, api, targetInfo.map(|node| FoundTargetInfo { node }));
    }

    fn remove(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        let view = &self.0;
        view._clearController();
        if let Some(containerGroup) = &*view._containerGroup.borrow() {
            containerGroup.removeAll();
        }
        view._storage.replace(Storage::default());
        view._state.set(State::Ready);
        if let Some(breadcrumb) = &*view._breadcrumb.borrow() {
            breadcrumb.remove();
        }
    }

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        self.0._clearController();
    }
}

impl TreemapViewState {
    fn seriesModel(&self) -> Rc<SeriesModel> {
        self.seriesModel.borrow().clone().expect("`render` has set the model")
    }

    fn _giveContainerGroup(&self, group: &El, layoutInfo: &LayoutRect) -> El {
        let containerGroup = self._containerGroup.borrow().clone();
        let containerGroup = containerGroup.unwrap_or_else(|| {
            // FIXME
            // 加一层containerGroup是为了clip，但是现在clip功能并没有实现。
            let containerGroup = Group::new();
            self._containerGroup.replace(Some(containerGroup.clone()));
            self._initEvents(&containerGroup);
            group.add(&containerGroup);
            containerGroup
        });
        {
            let mut tf = containerGroup.tfMut();
            tf.x = layoutInfo.x;
            tf.y = layoutInfo.y;
        }

        containerGroup
    }

    fn _doRender(&self, containerGroup: &El, seriesModel: &Rc<SeriesModel>, reRoot: Option<&ReRoot>) -> RenderResult {
        let thisData = seriesModel.getData();
        let thisTree = thisData.tree().expect("the data of a treemap series hosts a tree");
        let oldTree = self._oldTree.borrow().clone();

        // Clear last shape records.
        let mut rendering = Rendering {
            seriesModel,
            data: thisData.clone(),
            reRoot,
            lastsForAnimation: Storage::default(),
            thisStorage: Storage::default(),
            oldStorage: self._storage.take(),
            willInvisibleEls: Vec::new(),
        };

        // Notice: When thisTree and oldTree are the same tree (see list.cloneShallow),
        // the oldTree is actually losted, so we cannot find all of the old graphic
        // elements from tree. So we use this strategy: make element storage, move
        // from old storage to new storage, clear old storage.

        rendering.dualTravel(
            &[thisTree.root()],
            &oldTree.iter().map(|(oldTree, _)| oldTree.root()).collect::<Vec<_>>(),
            containerGroup,
            oldTree.as_ref().is_none_or(|(oldTree, _)| Rc::ptr_eq(oldTree, &thisTree)),
            0,
        );

        // Process all removing.
        // (upstream: `clearStorage(oldStorage)`)
        let willDeleteEls: Vec<(StorageName, El)> = rendering
            .oldStorage
            .iter()
            .map(|(storageName, _, el)| {
                el.inner::<TreemapElementInner>().willDelete.set(true);
                (storageName, el.clone())
            })
            .collect();

        self._oldTree.replace(Some((thisTree, thisData)));
        self._storage.replace(rendering.thisStorage);

        // (An animation keeps this callback, and the elements keep the animation.)
        let deletedEls: Vec<Weak<Element>> = willDeleteEls.iter().map(|(_, el)| Rc::downgrade(el)).collect();
        let willInvisibleEls: Vec<Weak<Element>> = rendering.willInvisibleEls.iter().map(Rc::downgrade).collect();
        let renderFinally = Rc::new(move || {
            for el in deletedEls.iter().filter_map(Weak::upgrade) {
                if let Some(parent) = el.parent() {
                    parent.remove(&el);
                }
            }
            for el in willInvisibleEls.iter().filter_map(Weak::upgrade) {
                el.invisible.set(true);
                // Setting invisible is for optimizing, so no need to set dirty,
                // just mark as invisible.
                el.dirty();
            }
        });

        RenderResult { lastsForAnimation: rendering.lastsForAnimation, willDeleteEls, renderFinally }
    }

    fn _doAnimation(&self, renderResult: RenderResult, seriesModel: &Rc<SeriesModel>, reRoot: Option<&ReRoot>) {
        let durationOption = seriesModel.get("animationDurationUpdate");
        let easingOption = seriesModel.get("animationEasing");
        // TODO: do not support function until necessary.
        let duration = durationOption.as_f64().unwrap_or(0.0);
        let easing = if let Value::Func(_) = easingOption { Value::Null } else { easingOption };
        let easing = parseEasing(&easing.or_falsy("cubicOut"));
        let mut animationWrap = animationUtil::createWrap();

        // Make delete animations.
        for (storageName, el) in &renderResult.willDeleteEls {
            if el.invisible.get() {
                continue;
            }

            // Always has parent, and parent is nodeGroup.
            // (Not if a preceding animation has been stopped, whose end has already removed the element.)
            let Some(parent) = el.parent() else { continue };
            let innerStore = parent.inner::<TreemapElementInner>();

            let target = if let Some(reRoot) = reRoot.filter(|reRoot| reRoot.direction.is("drillDown")) {
                if reRoot.rootNodeGroup.as_ref().is_some_and(|rootNodeGroup| Rc::ptr_eq(&parent, rootNodeGroup)) {
                    // This is the content element of view root.
                    // Only `content` will enter this branch, because
                    // `background` and `nodeGroup` will not be deleted.
                    obj! {
                        shape: obj! {
                            x: 0.0,
                            y: 0.0,
                            width: innerStore.nodeWidth.get(),
                            height: innerStore.nodeHeight.get()
                        },
                        style: obj! { opacity: 0.0 }
                    }
                } else {
                    // Others.
                    obj! { style: obj! { opacity: 0.0 } }
                }
            } else {
                let mut targetX = 0.0;
                let mut targetY = 0.0;

                if !innerStore.willDelete.get() {
                    // Let node animate to right-bottom corner, cooperating with fadeout,
                    // which is appropriate for user understanding.
                    // Divided by 2 for reRoot rolling up effect.
                    targetX = innerStore.nodeWidth.get() / 2.0;
                    targetY = innerStore.nodeHeight.get() / 2.0;
                }

                if *storageName == NodeGroup {
                    obj! { x: targetX, y: targetY, style: obj! { opacity: 0.0 } }
                } else {
                    obj! {
                        shape: obj! { x: targetX, y: targetY, width: 0.0, height: 0.0 },
                        style: obj! { opacity: 0.0 }
                    }
                }
            };

            // TODO: do not support delay until necessary.
            animationWrap.add(el, target, duration, 0.0, easing.clone());
        }

        // Make other animations
        for (storageName, rawIndex, el) in self._storage.borrow().iter() {
            let Some(last) = renderResult.lastsForAnimation.of(storageName).get(&rawIndex) else {
                continue;
            };
            let mut target = Object::new();

            if el.isGroup() {
                if let Some([oldX, oldY]) = last.oldPosition {
                    let mut tf = el.tfMut();
                    target.set("x", tf.x);
                    target.set("y", tf.y);
                    tf.x = oldX;
                    tf.y = oldY;
                }
            } else {
                if let Some(oldShape) = &last.oldShape {
                    target.set("shape", el.shapeObject());
                    el.setShape(oldShape);
                }

                if last.fadein {
                    el.setStyleValue("opacity", 0.0);
                    target.set("style", obj! { opacity: 1.0 });
                }
                // When animation is stopped for succedent animation starting,
                // el.style.opacity might not be 1
                else if el.styleNumber("opacity") != 1.0 {
                    target.set("style", obj! { opacity: 1.0 });
                }
            }

            animationWrap.add(el, target, duration, 0.0, easing.clone());
        }

        self._state.set(State::Animating);

        let this = self.this.clone();
        let renderFinally = renderResult.renderFinally;
        animationWrap
            .finished(move || {
                if let Some(this) = this.upgrade() {
                    this._state.set(State::Ready);
                }
                renderFinally();
            })
            .start();
    }

    fn _resetController(&self, api: &Api) {
        let seriesModel = self.seriesModel();
        let controller = self._controller.borrow().clone();

        // Init controller.
        let controller = controller.unwrap_or_else(|| {
            let controller = RoamController::new(&api.getZr());
            self._controller.replace(Some(controller.clone()));
            let this = self.this.clone();
            controller.events.on("pan", move |e| {
                if let Some(this) = this.upgrade() {
                    this._onPan(e);
                }
            });
            let this = self.this.clone();
            controller.events.on("zoom", move |e| {
                if let Some(this) = this.upgrade() {
                    this._onZoom(e);
                }
            });
            controller
        });

        let this = self.this.clone();
        controller.enable(
            seriesModel.get("roam"),
            RoamOption::new(
                RoamOptionZInfo { component: seriesModel.clone(), z2: None },
                RoamOptionTriggerInfo {
                    roamTrigger: seriesModel.get("roamTrigger"),
                    isInSelf: Rc::new(move |_e, x, y| {
                        let containerGroup = this.upgrade().and_then(|this| this._containerGroup.borrow().clone());
                        // Currently only x, y exist in tranform.
                        containerGroup.is_some_and(|containerGroup| {
                            let (groupX, groupY) = (containerGroup.tf().x, containerGroup.tf().y);
                            containerGroup.getBoundingRect().contain(x - groupX, y - groupY)
                        })
                    }),
                    isInClip: None,
                },
                api.clone(),
            ),
        );
    }

    fn _clearController(&self) {
        if let Some(controller) = &*self._controller.borrow() {
            controller.dispose();
        }
    }

    /// `treeRoot.getLayout()` of the present tree
    fn _rootLayout(&self) -> Option<BoundingRect> {
        // These param must not be cached.
        let root = self.seriesModel().getData().tree()?.root();

        let rootLayout = root.getLayout();
        let number = |key: &str| rootLayout.get(key).to_number();
        rootLayout.truthy().then(|| BoundingRect {
            x: number("x"),
            y: number("y"),
            width: number("width"),
            height: number("height"),
        })
    }

    /// `this.api.dispatchAction({type, from: this.uid, seriesId: this.seriesModel.id, …})`
    fn _dispatchAction(&self, type_: &'static str, extra: Object) {
        let api = self.api.borrow().as_ref().and_then(Weak::upgrade);
        let Some(api) = api else { return };
        let mut payload = obj! { type: type_, from: self.uid.borrow().clone(), seriesId: self.seriesModel().id.clone() };
        payload.extend(&extra);
        api.dispatchAction(payload.into());
    }

    fn _onPan(&self, e: &RoamEventParams) {
        if self._state.get() != State::Animating && (e.dx.abs() > DRAG_THRESHOLD || e.dy.abs() > DRAG_THRESHOLD) {
            let Some(rootLayout) = self._rootLayout() else { return };

            self._dispatchAction(
                "treemapMove",
                obj! {
                    rootRect: obj! {
                        x: rootLayout.x + e.dx,
                        y: rootLayout.y + e.dy,
                        width: rootLayout.width,
                        height: rootLayout.height
                    }
                },
            );
        }
    }

    fn _onZoom(&self, e: &RoamEventParams) {
        let mut mouseX = e.originX;
        let mut mouseY = e.originY;
        let zoomDelta = e.scale;
        let seriesModel = self.seriesModel();

        if self._state.get() != State::Animating {
            let Some(rootLayout) = self._rootLayout() else { return };

            let mut rect = BoundingRect::new(rootLayout.x, rootLayout.y, rootLayout.width, rootLayout.height);
            let layoutInfo = treemapSeriesState(&seriesModel).layoutInfo.get().expect("the treemap layout has run");

            let currZoom = calculateCurrentZoom(
                Size { width: layoutInfo.width, height: layoutInfo.height },
                Size { width: rootLayout.width, height: rootLayout.height },
            );
            let mut newZoom = currZoom * zoomDelta;
            newZoom = treemapClampZoom(newZoom, &seriesModel);
            let zoomScale = newZoom / currZoom;

            // Transform mouse coord from global to containerGroup.
            mouseX -= layoutInfo.x;
            mouseY -= layoutInfo.y;

            // Scale root bounding rect.
            let m = matrix::create();
            let m = matrix::translate(&m, [-mouseX, -mouseY]);
            let m = matrix::scale(&m, [zoomScale, zoomScale]);
            let m = matrix::translate(&m, [mouseX, mouseY]);

            rect.applyTransform(Some(&m));

            self._dispatchAction("treemapRender", obj! { rootRect: rectToObject(&rect) });
        }
    }

    fn _initEvents(&self, containerGroup: &El) {
        let this = self.this.clone();
        containerGroup.events.on("click", move |e| {
            let Some(this) = this.upgrade() else { return };
            if this._state.get() != State::Ready {
                return;
            }

            let nodeClick = this.seriesModel().getIgnoreParent("nodeClick");

            if !nodeClick.truthy() {
                return;
            }

            let Some(targetInfo) = this.findTarget(e.offsetX, e.offsetY) else { return };

            let node = &targetInfo.node;
            if node.getLayout().get("isLeafRoot").truthy() {
                this._rootToNode(&targetInfo);
            } else if nodeClick.is("zoomToNode") {
                this._zoomToNode(&targetInfo);
            } else if nodeClick.is("link") {
                let Some(itemModel) = node.getModel() else { return };
                let link = itemModel.getIgnoreParent("link");
                let linkTarget = itemModel.getIgnoreParent("target").or_falsy("blank");
                if link.truthy() {
                    openLink(&link.to_js_string(), &linkTarget.to_js_string());
                }
            }
        });
    }

    fn _renderBreadcrumb(
        &self, group: &El, seriesModel: &Rc<SeriesModel>, api: &Api, targetInfo: Option<FoundTargetInfo>,
    ) {
        let targetInfo = targetInfo
            .or_else(|| {
                if !seriesModel.getIgnoreParent("leafDepth").is_nullish() {
                    Some(FoundTargetInfo { node: getViewRoot(seriesModel) })
                } else {
                    // FIXME
                    // better way?
                    // Find breadcrumb tail on center of containerGroup.
                    self.findTarget(api.getWidth() / 2.0, api.getHeight() / 2.0)
                }
            })
            .unwrap_or_else(|| FoundTargetInfo {
                node: seriesModel.getData().tree().expect("the data of a treemap series hosts a tree").root(),
            });

        let this = self.this.clone();
        let onSelect = Rc::new(move |node: &Rc<TreeNode>| {
            let Some(this) = this.upgrade() else { return };
            if this._state.get() != State::Animating {
                let targetInfo = FoundTargetInfo { node: node.clone() };
                if aboveViewRoot(&getViewRoot(&this.seriesModel()), node) {
                    this._rootToNode(&targetInfo);
                } else {
                    this._zoomToNode(&targetInfo);
                }
            }
        });
        let mut breadcrumb = self._breadcrumb.borrow_mut();
        breadcrumb.get_or_insert_with(|| Breadcrumb::new(group)).render(seriesModel, api, &targetInfo.node, onSelect);
    }

    fn _zoomToNode(&self, targetInfo: &FoundTargetInfo) {
        self._dispatchAction("treemapZoomToNode", obj! { targetNode: Value::Native(targetInfo.node.clone()) });
    }

    fn _rootToNode(&self, targetInfo: &FoundTargetInfo) {
        self._dispatchAction("treemapRootToNode", obj! { targetNode: Value::Native(targetInfo.node.clone()) });
    }

    /// @param x Global coord x.
    /// @param y Global coord y.
    /// @return info If not found, return undefined;
    /// @return info.node Target node.
    fn findTarget(&self, x: f64, y: f64) -> Option<FoundTargetInfo> {
        let mut targetInfo = None;
        let viewRoot = getViewRoot(&self.seriesModel());

        let storage = self._storage.borrow();
        viewRoot.eachNode(
            TreeTraverseOption { attr: TreeTraverseAttr::ViewChildren, ..Default::default() },
            &mut |node| {
                let bgEl = storage.of(Background).get(&node.getRawIndex());
                // If invisible, there might be no element.
                if let Some(bgEl) = bgEl {
                    let point = bgEl.tf().transformCoordToLocal(x, y);
                    let shape = bgEl.shape::<RectShape>().expect("the background is a rect");

                    // For performance consideration, don't use 'getBoundingRect'.
                    if shape.x <= point[0]
                        && point[0] <= shape.x + shape.width
                        && shape.y <= point[1]
                        && point[1] <= shape.y + shape.height
                    {
                        targetInfo = Some(FoundTargetInfo { node: node.clone() });
                    }
                }
                // (Upstream returns `false` for a node that is not hit, to "suppress visit subtree". But `eachNode`
                // suppresses it for `true`.)
                false
            },
        );

        targetInfo
    }
}

/// The parameters that `_doRender` of upstream passes on to `renderNode`
struct Rendering<'a> {
    seriesModel: &'a Rc<SeriesModel>,
    data: Rc<SeriesData>,
    thisStorage: RenderElementStorage,
    oldStorage: RenderElementStorage,
    reRoot: Option<&'a ReRoot>,
    lastsForAnimation: Storage<LastCfg>,
    willInvisibleEls: Vec<El>,
}

/// The "closure variables available in Procedures in renderNode" of upstream
struct NodeContext {
    thisNode: Rc<TreeNode>,
    thisLayout: Value,
    nodeModel: Model,
    thisWidth: f64,
    thisHeight: f64,
    borderWidth: f64,
    thisInvisible: bool,
    thisRawIndex: usize,
    oldRawIndex: Option<usize>,
    upperHeight: f64,
    itemStyleNormalModel: Model,
    itemStyleEmphasisModel: Model,
    itemStyleBlurModel: Model,
    itemStyleSelectModel: Model,
    borderRadius: Value,
}

impl Rendering<'_> {
    fn dualTravel(
        &mut self, thisViewChildren: &[Rc<TreeNode>], oldViewChildren: &[Rc<TreeNode>], parentGroup: &El, sameTree: bool,
        depth: usize,
    ) {
        // When 'render' is triggered by action,
        // 'this' and 'old' may be the same tree,
        // we use rawIndex in that case.
        if sameTree {
            for child in thisViewChildren {
                if !child.isRemoved() {
                    self.processNode(Some(child), Some(child), parentGroup, sameTree, depth);
                }
            }
        }
        // Diff hierarchically (diff only in each subtree, but not whole).
        // because, consistency of view is important.
        else {
            // Identify by name or raw index.
            let getKeys = |nodes: &[Rc<TreeNode>]| nodes.iter().map(|node| node.getId()).collect();
            let differ =
                DataDiffer::new(getKeys(oldViewChildren), getKeys(thisViewChildren), DataDiffMode::OneToOne);
            for op in differ.execute() {
                let (thisNode, oldNode) = match op {
                    DiffOp::Add(newIndex) => (Some(newIndex), None),
                    DiffOp::Update(newIndex, oldIndex) => (Some(newIndex), Some(oldIndex)),
                    DiffOp::Remove(oldIndex) => (None, Some(oldIndex)),
                    _ => continue,
                };
                let thisNode = thisNode.map(|index| &thisViewChildren[index]);
                let oldNode = oldNode.map(|index| &oldViewChildren[index]);
                self.processNode(thisNode, oldNode, parentGroup, sameTree, depth);
            }
        }
    }

    fn processNode(
        &mut self, thisNode: Option<&Rc<TreeNode>>, oldNode: Option<&Rc<TreeNode>>, parentGroup: &El, sameTree: bool,
        depth: usize,
    ) {
        let group = self.renderNode(thisNode, oldNode, parentGroup, depth);

        if let Some(group) = group {
            let viewChildren =
                |node: Option<&Rc<TreeNode>>| node.map(|node| node.viewChildren.borrow().clone()).unwrap_or_default();
            self.dualTravel(&viewChildren(thisNode), &viewChildren(oldNode), &group, sameTree, depth + 1);
        }
    }

    /// @return Return undefined means do not travel further.
    fn renderNode(
        &mut self, thisNode: Option<&Rc<TreeNode>>, oldNode: Option<&Rc<TreeNode>>, parentGroup: &El, depth: usize,
    ) -> Option<El> {
        // Whether under viewRoot.
        // Deleting nodes will be performed finally. This method just find
        // element from old storage, or create new element, set them to new
        // storage, and set styles.
        let thisNode = thisNode?;

        // -------------------------------------------------------------------
        // Start of closure variables available in "Procedures in renderNode".

        let thisLayout = thisNode.getLayout();
        let data = self.data.clone();
        let nodeModel = thisNode.getModel()?;
        let thisDataIndex = thisNode.dataIndex.get() as usize;

        // Only for enabling highlight/downplay. Clear firstly.
        // Because some node will not be rendered.
        data.setItemGraphicEl(thisDataIndex, None);

        if !thisLayout.truthy() || !thisLayout.get("isInView").truthy() {
            return None;
        }

        let number = |key: &str| thisLayout.get(key).to_number();
        let itemStyleNormalModel = nodeModel.getModel("itemStyle");
        let context = NodeContext {
            thisWidth: number("width"),
            thisHeight: number("height"),
            borderWidth: number("borderWidth"),
            thisInvisible: thisLayout.get("invisible").truthy(),

            thisRawIndex: thisNode.getRawIndex(),
            oldRawIndex: oldNode.map(|oldNode| oldNode.getRawIndex()),

            upperHeight: number("upperHeight"),
            itemStyleEmphasisModel: nodeModel.getModel(["emphasis", "itemStyle"]),
            itemStyleBlurModel: nodeModel.getModel(["blur", "itemStyle"]),
            itemStyleSelectModel: nodeModel.getModel(["select", "itemStyle"]),
            borderRadius: itemStyleNormalModel.get("borderRadius").or_falsy(0.0),
            itemStyleNormalModel,

            thisNode: thisNode.clone(),
            thisLayout,
            nodeModel,
        };
        let isParent = !thisNode.viewChildren.borrow().is_empty();
        let thisLayout = &context.thisLayout;
        let nodeModel = &context.nodeModel;

        // End of closure ariables available in "Procedures in renderNode".
        // -----------------------------------------------------------------

        // Node group
        let group = self.giveGraphic(&context, NodeGroup, 0, 0.0)?;

        parentGroup.add(&group);
        // x,y are not set when el is above view root.
        {
            let mut tf = group.tfMut();
            tf.x = thisLayout.get("x").clone().or_falsy(0.0).to_number();
            tf.y = thisLayout.get("y").clone().or_falsy(0.0).to_number();
        }
        group.markRedraw();
        let groupInner = group.inner::<TreemapElementInner>();
        groupInner.nodeWidth.set(context.thisWidth);
        groupInner.nodeHeight.set(context.thisHeight);

        if thisLayout.get("isAboveViewRoot").truthy() {
            return Some(group);
        }

        // Background
        let bg = self.giveGraphic(&context, Background, depth, Z2_BG);
        if let Some(bg) = &bg {
            self.renderBackground(&context, &group, bg, isParent && thisLayout.get("upperLabelHeight").truthy());
        }

        let emphasisModel = nodeModel.getModel("emphasis");
        let focus = emphasisModel.get("focus");
        let blurScope = emphasisModel.get("blurScope");
        let isDisabled = emphasisModel.get("disabled").truthy();

        let indices = |indices: Vec<isize>| indices.into_iter().map(|idx| Value::from(idx as f64)).collect::<Vec<_>>();
        let focusOrIndices: Value = match focus.as_str() {
            Some("ancestor") => indices(thisNode.getAncestorsIndices()).into(),
            Some("descendant") => indices(thisNode.getDescendantIndices()).into(),
            _ => focus,
        };

        // No children, render content.
        if isParent {
            // Because of the implementation about "traverse" in graphic hover style, we
            // can not set hover listener on the "group" of non-leaf node. Otherwise the
            // hover event from the descendents will be listenered.
            if isHighDownDispatcher(&group) {
                setAsHighDownDispatcher(&group, false);
            }
            if let Some(bg) = &bg {
                setAsHighDownDispatcher(bg, !isDisabled);
                // Only for enabling highlight/downplay.
                data.setItemGraphicEl(thisDataIndex, Some(bg));

                enableHoverFocus(bg, &focusOrIndices, &blurScope);
            }
        } else {
            let content = self.giveGraphic(&context, Content, depth, Z2_CONTENT);
            if let Some(content) = &content {
                self.renderContent(&context, &group, content);
            }

            if let Some(bg) = &bg {
                getECElement(bg).disableMorphing.set(true);

                if isHighDownDispatcher(bg) {
                    setAsHighDownDispatcher(bg, false);
                }
            }
            setAsHighDownDispatcher(&group, !isDisabled);
            // Only for enabling highlight/downplay.
            data.setItemGraphicEl(thisDataIndex, Some(&group));

            let cursorStyle = nodeModel.getShallow("cursor");
            if let Some(content) = content.filter(|_| cursorStyle.truthy()) {
                content.attrKey("cursor", cursorStyle);
            }

            enableHoverFocus(&group, &focusOrIndices, &blurScope);
        }

        Some(group)
    }

    // ----------------------------
    // | Procedures in renderNode |
    // ----------------------------

    fn renderBackground(&mut self, context: &NodeContext, group: &El, bg: &El, useUpperLabel: bool) {
        {
            let ecData = getECData(bg);
            let mut ecData = ecData.borrow_mut();
            // For tooltip.
            ecData.dataIndex = Some(context.thisNode.dataIndex.get() as usize);
            ecData.seriesIndex = Some(self.seriesModel.seriesIndex());
        }

        bg.setShape(&obj! {
            x: 0.0,
            y: 0.0,
            width: context.thisWidth,
            height: context.thisHeight,
            r: context.borderRadius.clone()
        });

        if context.thisInvisible {
            // If invisible, do not set visual, otherwise the element will
            // change immediately before animation. We think it is OK to
            // remain its origin color when moving out of the view window.
            self.processInvisible(bg);
        } else {
            bg.invisible.set(false);
            let style = context.thisNode.getVisual("style");
            let visualBorderColor = style.get("stroke").clone();

            let mut normalStyle = getItemStyleNormal(&context.itemStyleNormalModel);
            normalStyle.set("fill", visualBorderColor.clone());
            let stateStyle = |model: &Model| {
                let mut stateStyle = getStateItemStyle(model);
                stateStyle.set("fill", model.get("borderColor"));
                stateStyle
            };

            if useUpperLabel {
                let upperLabelWidth = context.thisWidth - 2.0 * context.borderWidth;

                self.prepareText(
                    context,
                    // PENDING: convert ZRColor to ColorString for text.
                    bg,
                    visualBorderColor,
                    style.get("opacity").as_f64(),
                    Some(BoundingRect {
                        x: context.borderWidth,
                        y: 0.0,
                        width: upperLabelWidth,
                        height: context.upperHeight,
                    }),
                );
            }
            // For old bg.
            else {
                bg.removeTextContent();
            }

            bg.setStyle(&normalStyle);

            setStateStyle(bg, "emphasis", stateStyle(&context.itemStyleEmphasisModel));
            setStateStyle(bg, "blur", stateStyle(&context.itemStyleBlurModel));
            setStateStyle(bg, "select", stateStyle(&context.itemStyleSelectModel));

            setDefaultStateProxy(bg);
        }

        group.add(bg);
    }

    fn renderContent(&mut self, context: &NodeContext, group: &El, content: &El) {
        {
            let ecData = getECData(content);
            let mut ecData = ecData.borrow_mut();
            // For tooltip.
            ecData.dataIndex = Some(context.thisNode.dataIndex.get() as usize);
            ecData.seriesIndex = Some(self.seriesModel.seriesIndex());
        }

        let borderWidth = context.borderWidth;
        let contentWidth = mathMax(context.thisWidth - 2.0 * borderWidth, 0.0);
        let contentHeight = mathMax(context.thisHeight - 2.0 * borderWidth, 0.0);

        content.culling.set(true);
        content.setShape(&obj! {
            x: borderWidth,
            y: borderWidth,
            width: contentWidth,
            height: contentHeight,
            r: context.borderRadius.clone()
        });

        if context.thisInvisible {
            // If invisible, do not set visual, otherwise the element will
            // change immediately before animation. We think it is OK to
            // remain its origin color when moving out of the view window.
            self.processInvisible(content);
        } else {
            content.invisible.set(false);
            let nodeStyle = context.thisNode.getVisual("style");
            let visualColor = nodeStyle.get("fill").clone();
            let mut normalStyle = getItemStyleNormal(&context.itemStyleNormalModel);
            normalStyle.set("fill", visualColor.clone());
            normalStyle.set("decal", nodeStyle.get("decal").clone());

            // PENDING: convert ZRColor to ColorString for text.
            self.prepareText(context, content, visualColor, nodeStyle.get("opacity").as_f64(), None);

            content.setStyle(&normalStyle);
            setStateStyle(content, "emphasis", getStateItemStyle(&context.itemStyleEmphasisModel));
            setStateStyle(content, "blur", getStateItemStyle(&context.itemStyleBlurModel));
            setStateStyle(content, "select", getStateItemStyle(&context.itemStyleSelectModel));

            setDefaultStateProxy(content);
        }

        group.add(content);
    }

    fn processInvisible(&mut self, element: &El) {
        // Delay invisible setting utill animation finished,
        // avoid element vanish suddenly before animation.
        if !element.invisible.get() {
            self.willInvisibleEls.push(element.clone());
        }
    }

    fn prepareText(
        &self, context: &NodeContext, rectEl: &El, visualColor: Value, visualOpacity: Option<f64>,
        // Can be null/undefined
        upperLabelRect: Option<BoundingRect>,
    ) {
        let nodeModel = &context.nodeModel;
        let labelName = if upperLabelRect.is_some() { PATH_UPPERLABEL_NORMAL } else { PATH_LABEL_NOAMAL };
        let normalLabelModel = nodeModel.getModel(labelName);

        let defaultText = convertOptionIdName(&nodeModel.get("name"));

        let isShow = normalLabelModel.getShallow("show").truthy();

        setLabelStyle(
            rectEl,
            &getLabelStatesModels(nodeModel, labelName),
            &SetLabelStyleOpt {
                common: TextCommonParams { inheritColor: visualColor, defaultOpacity: visualOpacity, ..Default::default() },
                defaultText: DefaultText::Text(defaultText.filter(|_| isShow).into()),
                labelFetcher: Some(seriesLabelFetcher(self.seriesModel)),
                labelDataIndex: context.thisNode.dataIndex.get() as usize,
                ..Default::default()
            },
            None,
        );

        let Some(textEl) = rectEl.getTextContent() else {
            return;
        };
        let padding = normalizeCssArray(&textEl.styleValue("padding").or_falsy(0.0));
        let textPadding = [0, 1, 2, 3].map(|i| padding.at(i).to_number());

        if let Some(upperLabelRect) = &upperLabelRect {
            rectEl.setTextConfig(&obj! { layoutRect: rectToObject(upperLabelRect) });
            getECElement(&textEl).disableLabelLayout.set(true);
        }
        textEl.setHooks(FitText { rectEl: Rc::downgrade(rectEl), upperLabelRect, textPadding });

        textEl.setStyle(&obj! { truncateMinChar: 2.0, lineOverflow: "truncate" });

        let withDrillDownIcon = |text: Value| self.addDrillDownIcon(text, upperLabelRect.is_some(), &context.thisLayout);
        let text = textEl.styleValue("text");
        textEl.setStyleValue("text", withDrillDownIcon(text));
        if textEl.getState("emphasis").is_some() {
            textEl.ensureState("emphasis", |state| {
                if let Some(style) = state.get_mut("style").and_then(Value::object_mut) {
                    let text = withDrillDownIcon(style.at("text").clone());
                    style.set("text", text);
                }
            });
        }
    }

    /// @param text `style.text`, which upstream changes in place
    fn addDrillDownIcon(&self, text: Value, hasUpperLabelRect: bool, thisLayout: &Value) -> Value {
        if !hasUpperLabelRect && thisLayout.get("isLeafRoot").truthy() && !text.is_nullish() {
            let iconChar = self.seriesModel.getIgnoreParent("drillDownIcon");
            if iconChar.truthy() {
                return format!("{} {}", iconChar.to_js_string(), text.to_js_string()).into();
            }
        }
        text
    }

    fn giveGraphic(&mut self, context: &NodeContext, storageName: StorageName, depth: usize, z: f64) -> Option<El> {
        // Remove from oldStorage
        let element =
            context.oldRawIndex.and_then(|oldRawIndex| self.oldStorage.ofMut(storageName).remove(&oldRawIndex));

        let element = if let Some(element) = element {
            let lastCfg = prepareAnimationWhenHasOld(&element);
            self.lastsForAnimation.ofMut(storageName).insert(context.thisRawIndex, lastCfg);
            element
        }
        // If invisible and no old element, do not create new element (for optimizing).
        else if !context.thisInvisible {
            let element = if storageName == NodeGroup {
                Group::new()
            } else {
                let element = Path::new(RectShape::default());
                element.z2.set(calculateZ2(depth, z));
                element
            };
            let lastCfg = self.prepareAnimationWhenNoOld(context, &element);
            self.lastsForAnimation.ofMut(storageName).insert(context.thisRawIndex, lastCfg);
            element
        } else {
            return None;
        };

        // Set to thisStorage
        self.thisStorage.ofMut(storageName).insert(context.thisRawIndex, element.clone());
        Some(element)
    }

    // If a element is new, we need to find the animation start point carefully,
    // otherwise it will looks strange when 'zoomToNode'.
    fn prepareAnimationWhenNoOld(&self, context: &NodeContext, element: &El) -> LastCfg {
        let mut lastCfg = LastCfg::default();
        let parentNode = context.thisNode.parentNode.borrow().upgrade();
        let isGroup = element.isGroup();

        if let Some(parentNode) =
            parentNode.filter(|_| self.reRoot.is_none_or(|reRoot| reRoot.direction.is("drillDown")))
        {
            let mut parentOldX = 0.0;
            let mut parentOldY = 0.0;

            // New nodes appear from right-bottom corner in 'zoomToNode' animation.
            // For convenience, get old bounding rect from background.
            let parentOldBg = self.lastsForAnimation.of(Background).get(&parentNode.getRawIndex());
            if let (None, Some(oldShape)) = (self.reRoot, parentOldBg.and_then(|bg| bg.oldShape.as_ref())) {
                parentOldX = oldShape.at("width").to_number();
                parentOldY = oldShape.at("height").to_number();
            }

            // When no parent old shape found, its parent is new too,
            // so we can just use {x:0, y:0}.
            if isGroup {
                lastCfg.oldPosition = Some([0.0, parentOldY]);
            } else {
                lastCfg.oldShape = Some(obj! { x: parentOldX, y: parentOldY, width: 0.0, height: 0.0 });
            }
        }

        // Fade in, user can be aware that these nodes are new.
        lastCfg.fadein = !isGroup;
        lastCfg
    }
}

fn prepareAnimationWhenHasOld(element: &El) -> LastCfg {
    let mut lastCfg = LastCfg::default();
    if element.isGroup() {
        lastCfg.oldPosition = Some([element.tf().x, element.tf().y]);
    } else {
        lastCfg.oldShape = Some(element.shapeObject());
    }
    lastCfg
}

fn setStateStyle(el: &El, stateName: &str, style: Object) {
    el.ensureState(stateName, |state| state.set("style", style));
}

/// upstream: `textEl.beforeUpdate` of a label
struct FitText {
    rectEl: Weak<Element>,
    upperLabelRect: Option<BoundingRect>,
    textPadding: [f64; 4],
}

impl ElementHooks for FitText {
    fn beforeUpdate(&self, textEl: &El) {
        let [rectWidth, rectHeight] = match (&self.upperLabelRect, self.rectEl.upgrade()) {
            (Some(rect), _) => [rect.width, rect.height],
            (None, Some(rectEl)) => ["width", "height"].map(|key| rectEl.shapeValue(key).to_number()),
            (None, None) => return,
        };
        let width = mathMax(rectWidth - self.textPadding[1] - self.textPadding[3], 0.0);
        let height = mathMax(rectHeight - self.textPadding[0] - self.textPadding[2], 0.0);
        let same = {
            let textStyle = textEl.style();
            textStyle.at("width").as_f64() == Some(width) && textStyle.at("height").as_f64() == Some(height)
        };
        if !same {
            textEl.setStyle(&obj! { width: width, height: height });
        }
    }
}

// We cannot set all background with the same z, because the behaviour of
// drill down and roll up differ background creation sequence from tree
// hierarchy sequence, which cause lower background elements to overlap
// upper ones. So we calculate z based on depth.
// Moreover, we try to shrink down z interval to [0, 1] to avoid that
// treemap with large z overlaps other components.
fn calculateZ2(depth: usize, z2InLevel: f64) -> f64 {
    depth as f64 * Z2_BASE + z2InLevel
}
