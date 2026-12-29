// Ported from echarts/src/chart/tree/traversalHelper.ts — keep in sync with upstream

use std::rc::Rc;

use crate::data::TreeNode;

/// Traverse the tree from bottom to top and do something
pub fn eachAfter<T: Copy>(root: &Rc<TreeNode>, callback: &mut dyn FnMut(&Rc<TreeNode>, T), separation: T) {
    let mut nodes = vec![root.clone()];
    let mut next = Vec::new();

    while let Some(node) = nodes.pop() {
        next.push(node.clone());
        if node.isExpand.get() {
            let children = node.children.borrow();
            if !children.is_empty() {
                for child in children.iter() {
                    nodes.push(child.clone());
                }
            }
        }
    }

    while let Some(node) = next.pop() {
        callback(&node, separation);
    }
}

/// Traverse the tree from top to bottom and do something
pub fn eachBefore(root: &Rc<TreeNode>, callback: &mut dyn FnMut(&Rc<TreeNode>)) {
    let mut nodes = vec![root.clone()];
    while let Some(node) = nodes.pop() {
        callback(&node);
        if node.isExpand.get() {
            let children = node.children.borrow();
            if !children.is_empty() {
                for child in children.iter().rev() {
                    nodes.push(child.clone());
                }
            }
        }
    }
}
