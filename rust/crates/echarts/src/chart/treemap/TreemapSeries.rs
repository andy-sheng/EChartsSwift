// Ported from echarts/src/chart/treemap/TreemapSeries.ts — keep in sync with upstream

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str, Value};

use crate::chart::helper::enableAriaDecalForTree::enableAriaDecalForTree;
use crate::chart::helper::treeHelper::wrapTreePathInfo;
use crate::component::tooltip::{TooltipMarkupFragment, TooltipMarkupNameValueBlock};
use crate::data::{SeriesData, Tree, TreeNode};
use crate::model::mixin::TooltipFormatResult;
use crate::model::{
    registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, LayoutMode, Model, SeriesProps,
};
use crate::util::layout::LayoutRect;
use crate::util::model::normalizeToArray;

pub const SERIES_TYPE_TREEMAP: &str = "treemap";

/// The members that upstream has on the series model instance.
#[derive(Default)]
pub(super) struct TreemapSeriesState {
    pub layoutInfo: Cell<Option<LayoutRect>>,

    /// `{itemStyle: designatedVisualItemStyle}`. (Upstream keeps `designatedVisualItemStyle` itself and changes it in
    /// place; here the option of the model is changed.)
    pub designatedVisualModel: RefCell<Option<Model>>,

    _viewRoot: RefCell<Option<Rc<TreeNode>>>,
    _idIndexMap: RefCell<HashMap<Str, usize>>,

    /// upstream: `payload.direction`, which the action `treemapRootToNode` writes into the payload for the view
    pub rootToNodeDirection: RefCell<Value>,
}

pub(super) fn treemapSeriesState(this: &ComponentModel) -> Rc<TreemapSeriesState> {
    this.inner()
}

struct TreemapSeriesModel;

impl ComponentHooks for TreemapSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps { preventUsingHoverLayer: true, ..Default::default() }
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, ecModel: &GlobalModel) -> Option<Rc<SeriesData>> {
        // Create a virtual root.
        let root = this.updateOption(|option| {
            let children = option.get_mut("data").map(std::mem::take).unwrap_or_default();
            obj! { name: option.at("name").clone(), children: children }
        });
        let mut root = Value::from(root);

        completeTreeValue(&mut root);

        let levels = this.option().get("levels").clone();

        // Used in "visual priority" in `treemapVisual.js`.
        // This way is a little tricky, must satisfy the precondition:
        //   1. There is no `treeNode.getModel('itemStyle.xxx')` used.
        //   2. The `Model.prototype.getModel()` will not use any clone-like way.
        let designatedVisualModel = Model::child(obj! { itemStyle: Object::new() }.into(), this);
        treemapSeriesState(this).designatedVisualModel.replace(Some(designatedVisualModel.clone()));

        let levels = setDefault(levels.as_array().map(<[Value]>::to_vec).unwrap_or_default(), ecModel);
        this.updateOption(|option| {
            // (Upstream completes the values of the option in place.)
            option.set("data", root.get("children").clone());
            option.set("levels", levels.clone());
        });
        let levelModels: Vec<Model> = levels
            .into_iter()
            .map(|levelDefine| {
                Model::new(levelDefine, Some(designatedVisualModel.clone()), Rc::downgrade(&this.ecModel()))
            })
            .collect();

        // Make sure always a new tree is created when setOption,
        // in TreemapView, we check whether oldTree === newTree
        // to choose mappings approach among old shapes and new shapes.

        // (`beforeLink` of upstream reads the `tree` const that is only assigned when `createTree` returns;
        //  the cell stands in for that late binding.)
        let treeCell: Rc<OnceCell<Weak<Tree>>> = Rc::default();
        let beforeLink = |nodeData: &Rc<SeriesData>| {
            let treeCell = treeCell.clone();
            let levelModels = levelModels.clone();
            let designatedVisualModel = designatedVisualModel.clone();
            nodeData.wrapItemModel(move |model, idx| {
                let node = treeCell.get().and_then(Weak::upgrade).and_then(|tree| tree.getNodeByDataIndex(idx));
                let levelModel = node.and_then(|node| levelModels.get(node.depth.get()).cloned());
                // If no levelModel, we also need `designatedVisualModel`.
                model.withParentModel(levelModel.unwrap_or_else(|| designatedVisualModel.clone()))
            });
        };
        let (tree, data) = Tree::createTree(&root, this, Some(&beforeLink));
        let _ = treeCell.set(Rc::downgrade(&tree));

        Some(data)
    }

    fn optionUpdated(&self, this: &Rc<ComponentModel>, _newCptOption: Option<&Value>, _isInit: bool) {
        resetViewRoot(this, None);
    }

    fn formatTooltip(
        &self, this: &Rc<ComponentModel>, dataIndex: usize, _multipleSeries: bool, _dataType: Option<&str>,
    ) -> TooltipFormatResult {
        let data = this.getData();
        let value = this.getRawValue(dataIndex, None);
        let name = data.getName(dataIndex);

        TooltipFormatResult::Fragment(TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
            name: name.into(),
            value,
            ..Default::default()
        }))
    }

    /// Add tree path to tooltip param
    fn getDataParams(&self, this: &ComponentModel, dataIndex: usize, dataType: Option<&str>) -> Object {
        let mut params = this.baseDataParams(dataIndex, dataType);

        let tree = this.getData().tree().expect("the data of a treemap series hosts a tree");
        if let Some(node) = tree.getNodeByDataIndex(dataIndex) {
            let treeAncestors = wrapTreePathInfo(&node, this);
            params.set("treeAncestors", treeAncestors.clone());
            // compatitable the previous code.
            params.set("treePathInfo", treeAncestors);
        }

        params
    }

    fn enableAriaDecal(&self, this: &Rc<ComponentModel>) -> bool {
        enableAriaDecalForTree(this);
        true
    }
}

/// @param layoutInfo The x, y, width and height of the containerGroup
pub(super) fn setLayoutInfo(this: &ComponentModel, layoutInfo: LayoutRect) {
    treemapSeriesState(this).layoutInfo.set(Some(layoutInfo));
}

/// @return index
pub(super) fn mapIdToIndex(this: &ComponentModel, id: Str) -> usize {
    // A feature is implemented:
    // index is monotone increasing with the sequence of
    // input id at the first time.
    // This feature can make sure that each data item and its
    // mapped color have the same index between data list and
    // color list at the beginning, which is useful for user
    // to adjust data-color mapping.
    let state = treemapSeriesState(this);
    let mut idIndexMap = state._idIndexMap.borrow_mut();
    let count = idIndexMap.len();
    *idIndexMap.entry(id).or_insert(count)
}

pub(super) fn getViewRoot(this: &ComponentModel) -> Rc<TreeNode> {
    treemapSeriesState(this)._viewRoot.borrow().clone().expect("`optionUpdated` has set the view root")
}

pub(super) fn resetViewRoot(this: &ComponentModel, viewRoot: Option<Rc<TreeNode>>) {
    let state = treemapSeriesState(this);
    if let Some(viewRoot) = viewRoot {
        state._viewRoot.replace(Some(viewRoot));
    }
    let viewRoot = state._viewRoot.borrow().clone();

    let root = this.getRawData().tree().expect("the data of a treemap series hosts a tree").root();

    if viewRoot.is_none_or(|viewRoot| !Rc::ptr_eq(&viewRoot, &root) && !root.contains(&viewRoot)) {
        state._viewRoot.replace(Some(root));
    }
}

/// @return The value of the node
fn completeTreeValue(dataNode: &mut Value) -> f64 {
    // Postorder travel tree.
    // If value of none-leaf node is not set,
    // calculate it by suming up the value of all children.
    let mut sum = 0.0;

    if dataNode.is_array() {
        // (Upstream sets the property `value` of the array, which is read instead of its elements.)
        *dataNode = Object::new().into();
    }
    let Some(dataNode) = dataNode.object_mut() else { return f64::NAN };
    for child in dataNode.get_mut("children").and_then(Value::array_mut).into_iter().flatten() {
        sum += completeTreeValue(child);
    }

    let value = dataNode.at("value");
    let isArray = value.is_array();
    let mut thisValue = (if isArray { value.at(0) } else { value }).clone();
    if thisValue.is_nullish() || thisValue.to_number().is_nan() {
        thisValue = sum.into();
    }
    // Value should not less than 0.
    if thisValue.to_number() < 0.0 {
        thisValue = 0.0.into();
    }

    let result = thisValue.to_number();
    if isArray {
        if let Some(value) = dataNode.get_mut("value").and_then(Value::array_mut) {
            match value.first_mut() {
                Some(first) => *first = thisValue,
                None => value.push(thisValue),
            }
        }
    } else {
        dataNode.set("value", thisValue);
    }
    result
}

/// set default to level configuration
fn setDefault(mut levels: Vec<Value>, ecModel: &GlobalModel) -> Vec<Value> {
    let globalColorList = normalizeToArray(&ecModel.get("color"));
    let globalDecalList = normalizeToArray(&ecModel.get(["aria", "decal", "decals"]));

    let mut hasColorDefine = false;
    let mut hasDecalDefine = false;
    let isDefined = |value: &Value| value.truthy() && !value.is("none");

    for levelDefine in &levels {
        let itemStyle = levelDefine.get("itemStyle");

        if itemStyle.get("color").truthy() || isDefined(levelDefine.get("color")) {
            hasColorDefine = true;
        }

        if itemStyle.get("decal").truthy() || isDefined(levelDefine.get("decal")) {
            hasDecalDefine = true;
        }
    }

    if levels.is_empty() {
        levels.push(Object::new().into());
    }
    if !levels[0].is_object() {
        levels[0] = Object::new().into();
    }
    let level0 = levels[0].object_mut().expect("it is an object");
    if !hasColorDefine {
        level0.set("color", globalColorList);
    }
    if !hasDecalDefine {
        level0.set("decal", globalDecalList);
    }

    levels
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.treemap".into(),
        dependencies: &[],
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/series.treemap.json"),
        hooks: || Box::new(TreemapSeriesModel),
    });
}
