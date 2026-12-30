// Ported from echarts/src/chart/helper/treeHelper.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Value};

use crate::data::TreeNode;
use crate::model::SeriesModel;

/// `payload.targetNode` is a node id string, or (as a `Native`) the `Rc<TreeNode>` itself.
pub fn retrieveTargetInfo(
    payload: &Value, validPayloadTypes: &[&str], seriesModel: &SeriesModel,
) -> Option<Rc<TreeNode>> {
    if !payload.is_nullish() && validPayloadTypes.iter().any(|type_| payload.get("type").is(type_)) {
        let root = seriesModel.getData().tree().expect("the series data hosts a tree").root();
        let rawTargetNode = payload.get("targetNode");
        let mut targetNode = rawTargetNode.native::<TreeNode>();

        if let Value::Str(id) = rawTargetNode {
            targetNode = root.getNodeById(id);
        }

        if let Some(targetNode) = targetNode {
            if root.contains(&targetNode) {
                return Some(targetNode);
            }
        }

        let targetNodeId = payload.get("targetNodeId");
        if !targetNodeId.is_nullish() {
            if let Some(targetNode) = root.getNodeById(&targetNodeId.to_js_string()) {
                return Some(targetNode);
            }
        }
    }
    None
}

// Not includes the given node at the last item.
pub fn getPathToRoot(node: &Rc<TreeNode>) -> Vec<Rc<TreeNode>> {
    let mut path = Vec::new();
    let mut node = node.parentNode.borrow().upgrade();
    while let Some(current) = node {
        node = current.parentNode.borrow().upgrade();
        path.push(current);
    }
    path.reverse();
    path
}

pub fn aboveViewRoot(viewRoot: &Rc<TreeNode>, node: &Rc<TreeNode>) -> bool {
    let viewPath = getPathToRoot(viewRoot);
    viewPath.iter().any(|pathNode| Rc::ptr_eq(pathNode, node))
}

// From root to the input node (the input node will be included).
pub fn wrapTreePathInfo(node: &Rc<TreeNode>, seriesModel: &SeriesModel) -> Value {
    let mut treePathInfo = Vec::new();

    let mut node = Some(node.clone());
    while let Some(current) = node {
        let nodeDataIndex = current.dataIndex.get();
        treePathInfo.push(Value::from(obj! {
            name: current.name.clone(),
            dataIndex: nodeDataIndex as f64,
            value: seriesModel.getRawValue(nodeDataIndex.max(0) as usize, None)
        }));
        node = current.parentNode.borrow().upgrade();
    }

    treePathInfo.reverse();

    treePathInfo.into()
}
