// Ported from echarts/src/chart/sunburst/SunburstSeries.ts — keep in sync with upstream

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Value};

use crate::chart::helper::enableAriaDecalForTree::enableAriaDecalForTree;
use crate::chart::helper::treeHelper::wrapTreePathInfo;
use crate::data::{SeriesData, Tree, TreeNode};
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, Model, SeriesProps};

pub const SERIES_TYPE_SUNBURST: &str = "sunburst";

/// The members that upstream has on the series model instance.
#[derive(Default)]
struct SunburstSeriesState {
    _viewRoot: RefCell<Option<Rc<TreeNode>>>,
    _levelModels: RefCell<Vec<Model>>,
}

fn sunburstSeriesState(this: &ComponentModel) -> Rc<SunburstSeriesState> {
    this.inner()
}

struct SunburstSeriesModel;

impl ComponentHooks for SunburstSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps { ignoreStyleOnData: true, ..Default::default() }
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _ecModel: &GlobalModel) -> Option<Rc<SeriesData>> {
        // Create a virtual root.
        let root = this.updateOption(|option| {
            let children = option.get_mut("data").map(std::mem::take).unwrap_or_default();
            obj! { name: option.at("name").clone(), children: children }
        });
        let mut root = Value::from(root);

        completeTreeValue(&mut root);

        // (Upstream completes the values of the option in place.)
        this.updateOption(|option| option.set("data", root.get("children").clone()));

        let levels = this.option().get("levels").clone();
        let levelModels: Vec<Model> = levels
            .as_array()
            .unwrap_or_default()
            .iter()
            .map(|levelDefine| Model::child(levelDefine.clone(), this))
            .collect();
        sunburstSeriesState(this)._levelModels.replace(levelModels.clone());

        // Make sure always a new tree is created when setOption,
        // in TreemapView, we check whether oldTree === newTree
        // to choose mappings approach among old shapes and new shapes.

        // (`beforeLink` of upstream reads the `tree` const that is only assigned when `createTree` returns;
        //  the cell stands in for that late binding.)
        let treeCell: Rc<OnceCell<Weak<Tree>>> = Rc::default();
        let beforeLink = |nodeData: &Rc<SeriesData>| {
            let treeCell = treeCell.clone();
            let levelModels = levelModels.clone();
            nodeData.wrapItemModel(move |model, idx| {
                let node = treeCell.get().and_then(Weak::upgrade).and_then(|tree| tree.getNodeByDataIndex(idx));
                match node.and_then(|node| levelModels.get(node.depth.get()).cloned()) {
                    Some(levelModel) => model.withParentModel(levelModel),
                    None => model,
                }
            });
        };
        let (tree, data) = Tree::createTree(&root, this, Some(&beforeLink));
        let _ = treeCell.set(Rc::downgrade(&tree));

        Some(data)
    }

    fn optionUpdated(&self, this: &Rc<ComponentModel>, _newCptOption: Option<&Value>, _isInit: bool) {
        resetViewRoot(this, None);
    }

    fn getDataParams(&self, this: &ComponentModel, dataIndex: usize, dataType: Option<&str>) -> Object {
        let mut params = this.baseDataParams(dataIndex, dataType);

        let tree = this.getData().tree().expect("the data of a sunburst series hosts a tree");
        if let Some(node) = tree.getNodeByDataIndex(dataIndex) {
            params.set("treePathInfo", wrapTreePathInfo(&node, this));
        }

        params
    }

    fn enableAriaDecal(&self, this: &Rc<ComponentModel>) -> bool {
        enableAriaDecalForTree(this);
        true
    }
}

pub(super) fn getLevelModel(this: &ComponentModel, node: &TreeNode) -> Option<Model> {
    sunburstSeriesState(this)._levelModels.borrow().get(node.depth.get()).cloned()
}

pub(super) fn getViewRoot(this: &ComponentModel) -> Rc<TreeNode> {
    sunburstSeriesState(this)._viewRoot.borrow().clone().expect("`optionUpdated` has set the view root")
}

pub(super) fn resetViewRoot(this: &ComponentModel, viewRoot: Option<Rc<TreeNode>>) {
    let state = sunburstSeriesState(this);
    if let Some(viewRoot) = viewRoot {
        state._viewRoot.replace(Some(viewRoot));
    }
    let viewRoot = state._viewRoot.borrow().clone();

    let root = this.getRawData().tree().expect("the data of a sunburst series hosts a tree").root();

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
        // TODO First value of array must be a number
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

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.sunburst".into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.sunburst.json"),
        hooks: || Box::new(SunburstSeriesModel),
    });
}
