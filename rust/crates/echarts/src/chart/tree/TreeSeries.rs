// Ported from echarts/src/chart/tree/TreeSeries.ts — keep in sync with upstream

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str};

use crate::chart::helper::treeHelper::wrapTreePathInfo;
use crate::component::tooltip::{TooltipMarkupFragment, TooltipMarkupNameValueBlock};
use crate::coord::View;
use crate::data::{SeriesData, Tree, TreeTraverseOption};
use crate::model::mixin::TooltipFormatResult;
use crate::model::{
    registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, LayoutMode, Model, SeriesProps,
};
use crate::util::layout::LayoutRect;

pub const SERIES_TYPE_TREE: &str = "tree";

/// The members that upstream has on the series model instance.
#[derive(Default)]
pub(super) struct TreeSeriesState {
    /// upstream: `coordinateSystem: View` (it is mirrored into `series.coordinateSystem` as well)
    pub coordinateSystem: RefCell<Option<Rc<View>>>,

    pub layoutInfo: RefCell<Option<LayoutRect>>,
}

pub(super) fn treeSeriesState(this: &ComponentModel) -> Rc<TreeSeriesState> {
    this.inner()
}

struct TreeSeriesModel;

impl ComponentHooks for TreeSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps {
            hasSymbolVisual: true,
            // Do it self.
            ignoreStyleOnData: true,
            ..Default::default()
        }
    }

    /// Init a tree data structure from data in option series
    fn getInitialData(&self, this: &Rc<ComponentModel>, _ecModel: &GlobalModel) -> Option<Rc<SeriesData>> {
        // create a virtual root
        let root = obj! { name: this.get("name"), children: this.get("data") };

        let leaves = this.get("leaves").or_falsy(Object::new());
        let leavesModel = Model::child(leaves, this);

        // (The `beforeLink` wrapper of upstream reads the `tree` const that is only assigned when
        //  `createTree` returns; the cell stands in for that late binding.)
        let treeForWrap: Rc<OnceCell<Weak<Tree>>> = Rc::new(OnceCell::new());

        let beforeLink = |nodeData: &Rc<SeriesData>| {
            let treeCell = treeForWrap.clone();
            let leavesModel = leavesModel.clone();
            nodeData.wrapItemModel(move |model, idx| {
                let node = treeCell.get().and_then(Weak::upgrade).and_then(|tree| tree.getNodeByDataIndex(idx));
                if !node.is_some_and(|node| !node.children.borrow().is_empty() && node.isExpand.get()) {
                    return model.withParentModel(leavesModel.clone());
                }
                model
            });
        };

        let (tree, treeData) = Tree::createTree(&root.into(), this, Some(&beforeLink));
        let _ = treeForWrap.set(Rc::downgrade(&tree));

        let mut treeDepth = 0;

        tree.eachNode(TreeTraverseOption::default(), &mut |node| {
            if node.depth.get() > treeDepth {
                treeDepth = node.depth.get();
            }
            false
        });

        let expandAndCollapse = this.get("expandAndCollapse");
        let initialTreeDepth = this.get("initialTreeDepth").to_number();
        let expandTreeDepth = if expandAndCollapse.truthy() && initialTreeDepth >= 0.0 {
            initialTreeDepth
        } else {
            treeDepth as f64
        };

        tree.root().eachNode(TreeTraverseOption::default(), &mut |node| {
            // upstream: `node.hostTree.data`
            let item = treeData.getRawDataItem(node.dataIndex.get().max(0) as usize);
            let collapsed = item.get("collapsed");
            // Add item.collapsed != null, because users can collapse node original in the series.data.
            node.isExpand.set(if !collapsed.is_nullish() {
                !collapsed.truthy()
            } else {
                node.depth.get() as f64 <= expandTreeDepth
            });
            false
        });

        Some(treeData)
    }

    fn formatTooltip(
        &self, this: &Rc<ComponentModel>, dataIndex: usize, _multipleSeries: bool, _dataType: Option<&str>,
    ) -> TooltipFormatResult {
        let tree = this.getData().tree().expect("the data of a tree series hosts a tree");
        let realRoot = tree.root().children.borrow()[0].clone();
        let mut node = tree.getNodeByDataIndex(dataIndex);
        let value = node.as_ref().map(|node| node.getValue(None)).unwrap_or(f64::NAN);
        let mut name = node.as_ref().map(|node| node.name.to_string()).unwrap_or_default();
        while let Some(current) = node.filter(|node| !Rc::ptr_eq(node, &realRoot)) {
            let parentNode = current.parentNode.borrow().upgrade();
            if let Some(parentNode) = &parentNode {
                name = format!("{}.{name}", parentNode.name);
            }
            node = parentNode;
        }

        TooltipFormatResult::Fragment(TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
            name: name.into(),
            value: value.into(),
            noValue: value.is_nan(),
            ..Default::default()
        }))
    }

    // Add tree path to tooltip param
    fn getDataParams(&self, this: &ComponentModel, dataIndex: usize, dataType: Option<&str>) -> Object {
        let mut params = this.baseDataParams(dataIndex, dataType);

        let node = this
            .getData()
            .tree()
            .expect("the data of a tree series hosts a tree")
            .getNodeByDataIndex(dataIndex)
            .expect("the data index has a node");
        params.set("treeAncestors", wrapTreePathInfo(&node, this));
        params.set("collapsed", !node.isExpand.get());

        params
    }

    fn __ownRoamView(&self, this: &Rc<ComponentModel>) -> Option<Rc<View>> {
        treeSeriesState(this).coordinateSystem.borrow().clone()
    }
}

/// Make the configuration 'orient' backward compatibly, with 'horizontal = LR', 'vertical = TB'.
/// @returns orient
pub(super) fn getOrient(this: &ComponentModel) -> Str {
    let orient = this.get("orient");
    match orient.as_str() {
        Some("horizontal") => "LR".into(),
        Some("vertical") => "TB".into(),
        _ => orient.to_js_string().into(),
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.tree".into(),
        dependencies: &[],
        // can support the position parameters 'left', 'top','right','bottom', 'width',
        // 'height' in the setOption() with 'merge' mode normal.
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/series.tree.json"),
        hooks: || Box::new(TreeSeriesModel),
    });
}
