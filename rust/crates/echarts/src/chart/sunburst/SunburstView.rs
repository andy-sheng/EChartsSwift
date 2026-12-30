// Ported from echarts/src/chart/sunburst/SunburstView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Str, Value};
use zrender::core::platform::openLink;
use zrender::El;

use super::sunburstAction::ROOT_TO_NODE_ACTION;
use super::sunburst_piece::SunburstPiece;
use super::sunburst_series::getViewRoot;
use crate::core::{Api, ExtensionAPI};
use crate::data::{DataDiffer, DiffOp, SeriesData, TreeNode};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::view::{View, ViewHooks};

/// upstream: `node.piece`. The view keeps the nodes, so the addresses are of no other ones.
type Pieces = HashMap<*const TreeNode, El>;

pub struct SunburstView(Rc<SunburstViewState>);

struct SunburstViewState {
    this: Weak<SunburstViewState>,
    uid: RefCell<Str>,

    seriesModel: RefCell<Option<Rc<SeriesModel>>>,
    // (Weak: the api is the chart, which owns the view.)
    api: RefCell<Option<Weak<dyn ExtensionAPI>>>,

    virtualPiece: RefCell<Option<El>>,

    _pieces: RefCell<Pieces>,
    _oldChildren: RefCell<Vec<Rc<TreeNode>>>,
    /// (The data, which upstream's nodes own through their tree)
    _oldData: RefCell<Option<Rc<SeriesData>>>,
}

impl Default for SunburstView {
    fn default() -> SunburstView {
        SunburstView(Rc::new_cyclic(|this| SunburstViewState {
            this: this.clone(),
            uid: RefCell::default(),
            seriesModel: RefCell::default(),
            api: RefCell::default(),
            virtualPiece: RefCell::default(),
            _pieces: RefCell::default(),
            _oldChildren: RefCell::default(),
            _oldData: RefCell::default(),
        }))
    }
}

impl ViewHooks for SunburstView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value) {
        let view = &self.0;

        view.uid.replace(this.uid.clone());
        view.seriesModel.replace(Some(seriesModel.clone()));
        view.api.replace(Some(Rc::downgrade(api)));

        let data = seriesModel.getData();
        let virtualRoot = data.tree().expect("the data of a sunburst series hosts a tree").root();

        let newRoot = getViewRoot(seriesModel);

        let group = &this.group;

        let renderLabelForZeroData = seriesModel.get("renderLabelForZeroData").truthy();

        let mut newChildren = Vec::new();
        newRoot.eachNodeSimply(|node| newChildren.push(node.clone()));
        let oldChildren = view._oldChildren.take();

        // (dualTravel)
        let getKeys = |nodes: &[Rc<TreeNode>]| nodes.iter().map(|node| node.getId()).collect();
        for op in DataDiffer::new(getKeys(&oldChildren), getKeys(&newChildren), Default::default()).execute() {
            // (processNode)
            let (newNode, oldNode) = match op {
                DiffOp::Add(newIdx) => (Some(&newChildren[newIdx]), None),
                DiffOp::Update(newIdx, oldIdx) => (Some(&newChildren[newIdx]), Some(&oldChildren[oldIdx])),
                DiffOp::Remove(oldIdx) => (None, Some(&oldChildren[oldIdx])),
                _ => continue,
            };
            view.doRenderNode(newNode, oldNode, renderLabelForZeroData, &virtualRoot, group, seriesModel, api);
        }

        view.renderRollUp(&virtualRoot, &newRoot, group, seriesModel, api);

        view._initEvents(group);

        view._pieces.borrow_mut().retain(|node, _| {
            std::ptr::eq(*node, Rc::as_ptr(&virtualRoot)) || newChildren.iter().any(|child| Rc::as_ptr(child) == *node)
        });
        view._oldChildren.replace(newChildren);
        view._oldData.replace(Some(data));
    }

    fn containPoint(&self, _: &Rc<View>, point: [f64; 2], seriesModel: &Rc<SeriesModel>) -> Option<bool> {
        let treeRoot = seriesModel.getData();
        let itemLayout = treeRoot.getItemLayout(0);
        if !itemLayout.truthy() {
            return None;
        }
        let number = |key: &str| itemLayout.get(key).to_number();
        let dx = point[0] - number("cx");
        let dy = point[1] - number("cy");
        let radius = (dx * dx + dy * dy).sqrt();
        Some(radius <= number("r") && radius >= number("r0"))
    }
}

impl SunburstViewState {
    fn pieceOf(&self, node: &Rc<TreeNode>) -> Option<El> {
        self._pieces.borrow().get(&Rc::as_ptr(node)).cloned()
    }

    fn setPiece(&self, node: &Rc<TreeNode>, piece: &El) {
        self._pieces.borrow_mut().insert(Rc::as_ptr(node), piece.clone());
    }

    #[allow(clippy::too_many_arguments)]
    fn doRenderNode(
        &self, newNode: Option<&Rc<TreeNode>>, oldNode: Option<&Rc<TreeNode>>, renderLabelForZeroData: bool,
        virtualRoot: &Rc<TreeNode>, group: &El, seriesModel: &Rc<SeriesModel>, api: &Api,
    ) {
        let newNode = newNode.filter(|newNode| {
            let value = newNode.getValue(None);
            // Not render data with value 0
            renderLabelForZeroData || !(value == 0.0 || value.is_nan())
        });

        let isVirtualRoot = |node: Option<&Rc<TreeNode>>| node.is_some_and(|node| Rc::ptr_eq(node, virtualRoot));
        if isVirtualRoot(newNode) || isVirtualRoot(oldNode) {
            return;
        }

        let data = seriesModel.getData();
        let oldPiece = oldNode.and_then(|oldNode| self.pieceOf(oldNode));
        match (oldPiece, newNode) {
            (Some(piece), Some(newNode)) => {
                // Update
                SunburstPiece::updateData(&piece, false, newNode, seriesModel, api);
                self.setPiece(newNode, &piece);

                // For tooltip
                data.setItemGraphicEl(newNode.dataIndex.get() as usize, Some(&piece));
            }
            (Some(piece), None) => {
                // Remove
                group.remove(&piece);
                if let Some(oldNode) = oldNode {
                    self._pieces.borrow_mut().remove(&Rc::as_ptr(oldNode));
                }
            }
            (None, Some(newNode)) => {
                // Add
                let piece = SunburstPiece::new(newNode, seriesModel, api);
                self.setPiece(newNode, &piece);
                group.add(&piece);

                // For tooltip
                data.setItemGraphicEl(newNode.dataIndex.get() as usize, Some(&piece));
            }
            (None, None) => {}
        }
    }

    fn renderRollUp(
        &self, virtualRoot: &Rc<TreeNode>, viewRoot: &Rc<TreeNode>, group: &El, seriesModel: &Rc<SeriesModel>,
        api: &Api,
    ) {
        if viewRoot.depth.get() > 0 {
            // Render
            let virtualPiece = self.virtualPiece.borrow().clone();
            let virtualPiece = match virtualPiece {
                Some(virtualPiece) => {
                    // Update
                    SunburstPiece::updateData(&virtualPiece, false, virtualRoot, seriesModel, api);
                    virtualPiece
                }
                None => {
                    // Add
                    let virtualPiece = SunburstPiece::new(virtualRoot, seriesModel, api);
                    self.virtualPiece.replace(Some(virtualPiece.clone()));
                    group.add(&virtualPiece);
                    virtualPiece
                }
            };
            self.setPiece(virtualRoot, &virtualPiece);

            // TODO event scope
            if let Some(piece) = self.pieceOf(viewRoot) {
                piece.events.off(Some("click"), None);
            }
            let this = self.this.clone();
            let parentNode = viewRoot.parentNode.borrow().upgrade();
            virtualPiece.events.on("click", move |_| {
                if let (Some(this), Some(parentNode)) = (this.upgrade(), &parentNode) {
                    this._rootToNode(parentNode);
                }
            });
        } else if let Some(virtualPiece) = self.virtualPiece.take() {
            // Remove
            group.remove(&virtualPiece);
        }
    }

    fn _initEvents(&self, group: &El) {
        group.events.off(Some("click"), None);
        let this = self.this.clone();
        group.events.on("click", move |e| {
            let Some(this) = this.upgrade() else { return };
            let Some(seriesModel) = this.seriesModel.borrow().clone() else { return };
            let mut targetNode = None;
            getViewRoot(&seriesModel).eachNodeSimply(|node| {
                if targetNode.is_none()
                    && this.pieceOf(node).is_some_and(|piece| e.target.as_ref().is_some_and(|el| Rc::ptr_eq(el, &piece)))
                {
                    targetNode = Some(node.clone());
                }
            });

            let Some(node) = targetNode else { return };
            let Some(itemModel) = node.getModel() else { return };
            let nodeClick = itemModel.get("nodeClick");
            if nodeClick.is("rootToNode") {
                this._rootToNode(&node);
            } else if nodeClick.is("link") {
                let link = itemModel.get("link");
                if link.truthy() {
                    let linkTarget = itemModel.getIgnoreParent("target").or_falsy("_blank");
                    openLink(&link.to_js_string(), &linkTarget.to_js_string());
                }
            }
        });
    }

    fn _rootToNode(&self, node: &Rc<TreeNode>) {
        let Some(seriesModel) = self.seriesModel.borrow().clone() else { return };
        if !Rc::ptr_eq(node, &getViewRoot(&seriesModel)) {
            let api = self.api.borrow().as_ref().and_then(Weak::upgrade);
            if let Some(api) = api {
                api.dispatchAction(
                    obj! {
                        type: ROOT_TO_NODE_ACTION,
                        from: self.uid.borrow().clone(),
                        seriesId: seriesModel.id.clone(),
                        targetNode: Value::Native(node.clone())
                    }
                    .into(),
                );
            }
        }
    }
}
