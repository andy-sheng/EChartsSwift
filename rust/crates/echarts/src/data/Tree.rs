// Ported from echarts/src/data/Tree.ts — keep in sync with upstream
//! Tree data structure

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{Object, Str, Value};

use super::helper::createDimensions::{prepareSeriesDataSchema, PrepareSeriesDataSchemaParams};
use super::helper::linkSeriesData::{linkSeriesData, LinkedStructOpt};
use super::{createSourceFromSeriesDataOption, SeriesData};
use crate::model::{ComponentModel, Model};
use crate::util::model::convertOptionIdName;
use crate::util::types::DimensionLoose;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum TreeTraverseOrder {
    #[default]
    Preorder,
    Postorder,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum TreeTraverseAttr {
    #[default]
    Children,
    ViewChildren,
}

#[derive(Clone, Copy, Default)]
pub struct TreeTraverseOption {
    pub order: TreeTraverseOrder,
    pub attr: TreeTraverseAttr,
}

pub struct TreeNode {
    pub name: Str,

    pub depth: Cell<usize>,

    pub height: Cell<usize>,

    pub parentNode: RefCell<Weak<TreeNode>>,
    /// Reference to list item.
    /// Do not persistent dataIndex outside,
    /// besause it may be changed by list.
    /// If dataIndex -1,
    /// this node is logical deleted (filtered) in list.
    pub dataIndex: Cell<isize>,

    pub children: RefCell<Vec<Rc<TreeNode>>>,

    pub viewChildren: RefCell<Vec<Rc<TreeNode>>>,

    pub isExpand: Cell<bool>,

    pub hostTree: Weak<Tree>,
}

impl TreeNode {
    pub fn new(name: Str, hostTree: Weak<Tree>) -> Rc<TreeNode> {
        Rc::new(TreeNode {
            name,
            depth: Cell::new(0),
            height: Cell::new(0),
            parentNode: RefCell::new(Weak::new()),
            dataIndex: Cell::new(-1),
            children: RefCell::default(),
            viewChildren: RefCell::default(),
            isExpand: Cell::new(false),
            hostTree,
        })
    }

    fn data(&self) -> Rc<SeriesData> {
        self.hostTree.upgrade().expect("the host tree of the node exists").data()
    }

    /// The node is removed.
    pub fn isRemoved(&self) -> bool {
        self.dataIndex.get() < 0
    }

    /// Travel this subtree (include this node).
    ///
    /// @param cb If in preorder and return true (upstream: truthy), its subtree will not be visited.
    pub fn eachNode(self: &Rc<Self>, options: TreeTraverseOption, cb: &mut dyn FnMut(&Rc<TreeNode>) -> bool) {
        let children = match options.attr {
            TreeTraverseAttr::Children => self.children.borrow().clone(),
            TreeTraverseAttr::ViewChildren => self.viewChildren.borrow().clone(),
        };

        let mut suppressVisitSub = false;
        if options.order == TreeTraverseOrder::Preorder {
            suppressVisitSub = cb(self);
        }

        for child in &children {
            if suppressVisitSub {
                break;
            }
            child.eachNode(options, cb);
        }

        if options.order == TreeTraverseOrder::Postorder {
            cb(self);
        }
    }

    /// `eachNode` in preorder over `children`, without the suppression return value
    pub fn eachNodeSimply(self: &Rc<Self>, mut cb: impl FnMut(&Rc<TreeNode>)) {
        self.eachNode(TreeTraverseOption::default(), &mut |node| {
            cb(node);
            false
        });
    }

    /// Update depth and height of this subtree.
    pub fn updateDepthAndHeight(&self, depth: usize) {
        let mut height = 0;
        self.depth.set(depth);
        for child in self.children.borrow().iter() {
            child.updateDepthAndHeight(depth + 1);
            if child.height.get() > height {
                height = child.height.get();
            }
        }
        self.height.set(height + 1);
    }

    pub fn getNodeById(self: &Rc<Self>, id: &str) -> Option<Rc<TreeNode>> {
        if &*self.getId() == id {
            return Some(self.clone());
        }
        for child in self.children.borrow().iter() {
            if let Some(res) = child.getNodeById(id) {
                return Some(res);
            }
        }
        None
    }

    pub fn contains(self: &Rc<Self>, node: &Rc<TreeNode>) -> bool {
        if Rc::ptr_eq(node, self) {
            return true;
        }
        for child in self.children.borrow().iter() {
            if child.contains(node) {
                return true;
            }
        }
        false
    }

    /// @param includeSelf Default false.
    /// @return order: [root, child, grandchild, ...]
    pub fn getAncestors(self: &Rc<Self>, includeSelf: bool) -> Vec<Rc<TreeNode>> {
        let mut ancestors = Vec::new();
        let mut node = if includeSelf { Some(self.clone()) } else { self.parentNode.borrow().upgrade() };
        while let Some(current) = node {
            node = current.parentNode.borrow().upgrade();
            ancestors.push(current);
        }
        ancestors.reverse();
        ancestors
    }

    pub fn getAncestorsIndices(self: &Rc<Self>) -> Vec<isize> {
        let mut indices = Vec::new();
        let mut currNode = Some(self.clone());
        while let Some(current) = currNode {
            indices.push(current.dataIndex.get());
            currNode = current.parentNode.borrow().upgrade();
        }
        indices.reverse();
        indices
    }

    pub fn getDescendantIndices(self: &Rc<Self>) -> Vec<isize> {
        let mut indices = Vec::new();
        self.eachNodeSimply(|childNode| {
            indices.push(childNode.dataIndex.get());
        });
        indices
    }

    /// @param dimension Default 'value'.
    pub fn getValue(&self, dimension: Option<DimensionLoose>) -> f64 {
        if self.dataIndex.get() < 0 {
            return f64::NAN;
        }
        let data = self.data();
        let dimension = data.getDimensionIndex(dimension.unwrap_or_else(|| "value".into()));
        data.getStore().get(dimension.unwrap_or(usize::MAX), self.dataIndex.get() as usize)
    }

    pub fn setLayout(&self, layout: &Object, merge: bool) {
        if self.dataIndex.get() >= 0 {
            let data = self.data();
            let idx = self.dataIndex.get() as usize;
            if merge {
                data.mergeItemLayout(idx, layout);
            } else {
                data.setItemLayout(idx, layout.clone());
            }
        }
    }

    /// @return layout
    pub fn getLayout(&self) -> Value {
        if self.dataIndex.get() < 0 {
            return Value::Undefined;
        }
        self.data().getItemLayout(self.dataIndex.get() as usize)
    }

    pub fn getModel(&self) -> Option<Model> {
        if self.dataIndex.get() < 0 {
            return None;
        }
        Some(self.data().getItemModel(self.dataIndex.get() as usize))
    }

    pub fn getLevelModel(&self) -> Option<Model> {
        let hostTree = self.hostTree.upgrade()?;
        let levelModels = hostTree.levelModels.borrow();
        levelModels.get(self.depth.get()).cloned()
    }

    /// @example
    ///  setVisual('color', color);
    pub fn setVisual(&self, key: impl Into<Str>, value: impl Into<Value>) {
        if self.dataIndex.get() >= 0 {
            self.data().setItemVisual(self.dataIndex.get() as usize, key, value);
        }
    }

    /// upstream: `setVisual(obj)`
    pub fn setVisuals(&self, obj: &Object) {
        if self.dataIndex.get() >= 0 {
            self.data().setItemVisuals(self.dataIndex.get() as usize, obj);
        }
    }

    /// Get item visual
    pub fn getVisual(&self, key: &str) -> Value {
        if self.dataIndex.get() < 0 {
            return Value::Undefined;
        }
        self.data().getItemVisual(self.dataIndex.get() as usize, key)
    }

    pub fn getRawIndex(&self) -> usize {
        self.data().getRawIndex(self.dataIndex.get().max(0) as usize)
    }

    pub fn getId(&self) -> Str {
        // (A removed node has no id.)
        if self.dataIndex.get() < 0 {
            return Str::default();
        }
        self.data().getId(self.dataIndex.get() as usize)
    }

    /// index in parent's children
    pub fn getChildIndex(self: &Rc<Self>) -> isize {
        if let Some(parentNode) = self.parentNode.borrow().upgrade() {
            for (i, child) in parentNode.children.borrow().iter().enumerate() {
                if Rc::ptr_eq(child, self) {
                    return i as isize;
                }
            }
            return -1;
        }
        -1
    }

    /// if this is an ancestor of another node
    ///
    /// @param node another node
    /// @return if is ancestor
    pub fn isAncestorOf(self: &Rc<Self>, node: &Rc<TreeNode>) -> bool {
        let mut parent = node.parentNode.borrow().upgrade();
        while let Some(current) = parent {
            if Rc::ptr_eq(&current, self) {
                return true;
            }
            parent = current.parentNode.borrow().upgrade();
        }
        false
    }

    /// if this is an descendant of another node
    ///
    /// @param node another node
    /// @return if is descendant
    pub fn isDescendantOf(self: &Rc<Self>, node: &Rc<TreeNode>) -> bool {
        !Rc::ptr_eq(node, self) && node.isAncestorOf(self)
    }
}

pub struct Tree {
    pub root: OnceCell<Rc<TreeNode>>,

    data: RefCell<Weak<SeriesData>>,

    pub hostModel: Weak<ComponentModel>,

    pub levelModels: RefCell<Vec<Model>>,

    _nodes: RefCell<Vec<Rc<TreeNode>>>,
}

impl Tree {
    pub fn new(hostModel: Weak<ComponentModel>) -> Rc<Tree> {
        Rc::new(Tree {
            root: OnceCell::new(),
            data: RefCell::new(Weak::new()),
            hostModel,
            levelModels: RefCell::default(),
            _nodes: RefCell::default(),
        })
    }

    /// `tree.data`
    pub fn data(&self) -> Rc<SeriesData> {
        self.data.borrow().upgrade().expect("the data of the tree exists")
    }

    pub fn root(&self) -> Rc<TreeNode> {
        self.root.get().expect("the tree has a root").clone()
    }

    /// Travel this subtree (include this node), see `TreeNode::eachNode`.
    pub fn eachNode(&self, options: TreeTraverseOption, cb: &mut dyn FnMut(&Rc<TreeNode>) -> bool) {
        self.root().eachNode(options, cb);
    }

    /// `eachNode` in preorder over `children`, without the suppression return value
    pub fn eachNodeSimply(&self, cb: impl FnMut(&Rc<TreeNode>)) {
        self.root().eachNodeSimply(cb);
    }

    pub fn getNodeByDataIndex(&self, dataIndex: usize) -> Option<Rc<TreeNode>> {
        let rawIndex = self.data().getRawIndex(dataIndex);
        self._nodes.borrow().get(rawIndex).cloned()
    }

    pub fn getNodeById(&self, name: &str) -> Option<Rc<TreeNode>> {
        self.root().getNodeById(name)
    }

    /// Update item available by list,
    /// when list has been performed options like 'filterSelf' or 'map'.
    pub fn update(&self) {
        let data = self.data();
        let nodes = self._nodes.borrow();

        for node in nodes.iter() {
            node.dataIndex.set(-1);
        }

        for i in 0..data.count() {
            nodes[data.getRawIndex(i)].dataIndex.set(i as isize);
        }
    }

    /// Clear all layouts
    pub fn clearLayouts(&self) {
        self.data().clearItemLayouts();
    }

    /// data node format:
    /// {
    ///     name: ...
    ///     value: ...
    ///     children: [
    ///         {
    ///             name: ...
    ///             value: ...
    ///             children: ...
    ///         },
    ///         ...
    ///     ]
    /// }
    ///
    /// Returns the tree and its data. (Upstream returns only the tree, whose `data` member holds the list
    /// strongly; the `data` of the Rust `Tree` is weak to avoid a reference cycle, so the caller must take
    /// the strong reference until the series stores it.)
    pub fn createTree(
        dataRoot: &Value, hostModel: &Rc<ComponentModel>, beforeLink: Option<&dyn Fn(&Rc<SeriesData>)>,
    ) -> (Rc<Tree>, Rc<SeriesData>) {
        let tree = Tree::new(Rc::downgrade(hostModel));
        let mut listData: Vec<Value> = Vec::new();
        let mut dimMax = 1;

        fn buildHierarchy(
            dataNode: &Value, parentNode: Option<&Rc<TreeNode>>, tree: &Rc<Tree>, listData: &mut Vec<Value>,
            dimMax: &mut usize,
        ) {
            let value = dataNode.get("value");
            *dimMax = (*dimMax).max(if let Value::Array(value) = value { value.len() } else { 1 });

            listData.push(dataNode.clone());

            let node = TreeNode::new(convertOptionIdName(dataNode.get("name")).unwrap_or_default(), Rc::downgrade(tree));
            match parentNode {
                Some(parentNode) => addChild(&node, parentNode),
                None => {
                    let _ = tree.root.set(node.clone());
                }
            }

            tree._nodes.borrow_mut().push(node.clone());

            if let Some(children) = dataNode.get("children").as_array() {
                for child in children {
                    buildHierarchy(child, Some(&node), tree, listData, dimMax);
                }
            }
        }

        buildHierarchy(dataRoot, None, &tree, &mut listData, &mut dimMax);

        tree.root().updateDepthAndHeight(0);

        let listData = Value::from(listData.into_iter().collect::<Vec<Value>>());
        let source = createSourceFromSeriesDataOption(&listData);
        let schema = prepareSeriesDataSchema(
            &source,
            PrepareSeriesDataSchemaParams {
                coordDimensions: vec!["value".into()],
                dimensionsCount: Some(dimMax),
                ..Default::default()
            },
        );

        let list = Rc::new(SeriesData::fromDimensions(schema.dimensions, Rc::downgrade(hostModel)));
        list.initData(source, Vec::new(), None);

        if let Some(beforeLink) = beforeLink {
            beforeLink(&list);
        }

        let update = {
            let tree = Rc::downgrade(&tree);
            Rc::new(move || {
                if let Some(tree) = tree.upgrade() {
                    tree.update();
                }
            })
        };
        let setData = {
            let tree = Rc::downgrade(&tree);
            Rc::new(move |_attr: &str /* "data" */, data: &Rc<SeriesData>| {
                if let Some(tree) = tree.upgrade() {
                    tree.data.replace(Rc::downgrade(data));
                }
            })
        };
        linkSeriesData(
            &list,
            Rc::new(LinkedStructOpt { struct_: tree.clone(), update, setData }),
            None,
        );

        tree.update();

        (tree, list)
    }
}

impl SeriesData {
    /// `data.tree`: the host tree if List is used to store tree nodes
    pub fn tree(&self) -> Option<Rc<Tree>> {
        self.linkedStruct::<Tree>()
    }
}

/// It is needed to consider the mess of 'list', 'hostModel' when creating a TreeNote,
/// so this function is not ready and not necessary to be public.
fn addChild(child: &Rc<TreeNode>, node: &Rc<TreeNode>) {
    if child.parentNode.borrow().upgrade().is_some_and(|parent| Rc::ptr_eq(&parent, node)) {
        return;
    }

    node.children.borrow_mut().push(child.clone());
    child.parentNode.replace(Rc::downgrade(node));
}
