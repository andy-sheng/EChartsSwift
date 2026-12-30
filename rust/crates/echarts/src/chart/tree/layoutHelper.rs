// Ported from echarts/src/chart/tree/layoutHelper.ts — keep in sync with upstream

/*
* A third-party license is embedded for some of the code in this file:
* The tree layoutHelper implementation was originally copied from
* "d3.js"(https://github.com/d3/d3-hierarchy) with
* some modifications made for this project.
* (see more details in the comment of the specific method below.)
* The use of the source code of this file is also subject to the terms
* and consitions of the licence of "d3.js" (BSD-3Clause, see
* </licenses/LICENSE-d3>).
*/

//! The layout algorithm of node-link tree diagrams. Here we using Reingold-Tilford algorithm to drawing
//! the tree.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

use crate::data::TreeNode;

pub struct HierNode {
    pub defaultAncestor: Option<Rc<TreeNode>>,
    pub ancestor: Rc<TreeNode>,
    pub prelim: f64,
    pub modifier: f64,
    pub change: f64,
    pub shift: f64,
    pub i: usize,
    pub thread: Option<Rc<TreeNode>>,
}

/// upstream: `TreeLayoutNode['hierNode']`; the hier nodes live in this table beside the tree while
/// the layout runs, keyed by the node
#[derive(Default)]
pub struct HierTable(HashMap<usize, Rc<RefCell<HierNode>>>);

impl HierTable {
    fn insert(&mut self, node: &Rc<TreeNode>, i: usize) {
        self.0.insert(
            Rc::as_ptr(node) as usize,
            Rc::new(RefCell::new(HierNode {
                defaultAncestor: None,
                ancestor: node.clone(),
                prelim: 0.0,
                modifier: 0.0,
                change: 0.0,
                shift: 0.0,
                i,
                thread: None,
            })),
        );
    }

    /// `node.hierNode`
    pub fn of(&self, node: &Rc<TreeNode>) -> Rc<RefCell<HierNode>> {
        self.0.get(&(Rc::as_ptr(node) as usize)).expect("`init` has prepared the laid out node").clone()
    }
}

pub type SeparationFunc = dyn Fn(&Rc<TreeNode>, &Rc<TreeNode>) -> f64;

/// Initialize all computational message for following algorithm.
pub fn init(inRoot: &Rc<TreeNode>, table: &mut HierTable) {
    let root = inRoot;
    table.insert(root, 0);

    let mut nodes = vec![root.clone()];

    while let Some(node) = nodes.pop() {
        let children = node.children.borrow().clone();
        if node.isExpand.get() && !children.is_empty() {
            let n = children.len();
            for i in (0..n).rev() {
                let child = &children[i];
                table.insert(child, i);
                nodes.push(child.clone());
            }
        }
    }
}

/// The implementation of this function was originally copied from "d3.js"
/// <https://github.com/d3/d3-hierarchy/blob/4c1f038f2725d6eae2e49b61d01456400694bac4/src/tree.js>
/// with some modifications made for this program.
/// See the license statement at the head of this file.
///
/// Computes a preliminary x coordinate for node. Before that, this function is
/// applied recursively to the children of node, as well as the function
/// apportion(). After spacing out the children by calling executeShifts(), the
/// node is placed to the midpoint of its outermost children.
pub fn firstWalk(node: &Rc<TreeNode>, separation: &SeparationFunc, table: &HierTable) {
    let children = if node.isExpand.get() { node.children.borrow().clone() } else { Vec::new() };
    let parentNode = node.parentNode.borrow().upgrade().expect("the laid out node has a parent");
    let siblings = parentNode.children.borrow().clone();
    let i = table.of(node).borrow().i;
    let subtreeW = if i != 0 { Some(siblings[i - 1].clone()) } else { None };
    if !children.is_empty() {
        executeShifts(node, table);
        let midPoint =
            (table.of(&children[0]).borrow().prelim + table.of(&children[children.len() - 1]).borrow().prelim) / 2.0;
        if let Some(subtreeW) = &subtreeW {
            let prelim = table.of(subtreeW).borrow().prelim + separation(node, subtreeW);
            let nodeHier = table.of(node);
            let mut nodeHier = nodeHier.borrow_mut();
            nodeHier.prelim = prelim;
            nodeHier.modifier = prelim - midPoint;
        } else {
            table.of(node).borrow_mut().prelim = midPoint;
        }
    } else if let Some(subtreeW) = &subtreeW {
        let prelim = table.of(subtreeW).borrow().prelim + separation(node, subtreeW);
        table.of(node).borrow_mut().prelim = prelim;
    }
    let defaultAncestor =
        table.of(&parentNode).borrow().defaultAncestor.clone().unwrap_or_else(|| siblings[0].clone());
    let defaultAncestor = apportion(node, subtreeW.as_ref(), &defaultAncestor, separation, table);
    table.of(&parentNode).borrow_mut().defaultAncestor = Some(defaultAncestor);
}

/// The implementation of this function was originally copied from "d3.js"
/// <https://github.com/d3/d3-hierarchy/blob/4c1f038f2725d6eae2e49b61d01456400694bac4/src/tree.js>
/// with some modifications made for this program.
/// See the license statement at the head of this file.
///
/// Computes all real x-coordinates by summing up the modifiers recursively.
pub fn secondWalk(node: &Rc<TreeNode>, table: &HierTable) {
    let parentNode = node.parentNode.borrow().upgrade().expect("the laid out node has a parent");
    let parentModifier = table.of(&parentNode).borrow().modifier;
    let nodeHier = table.of(node);
    let nodeX = nodeHier.borrow().prelim + parentModifier;
    node.setLayout(&jsvalue::obj! { x: nodeX }, true);
    nodeHier.borrow_mut().modifier += parentModifier;
}

pub fn separation(cb: Option<Box<SeparationFunc>>) -> Box<SeparationFunc> {
    cb.unwrap_or_else(|| Box::new(defaultSeparation))
}

/// upstream: the `{x, y}` that `radialCoordinate` returns
#[derive(Clone, Copy)]
pub struct RadialCoordinate {
    pub x: f64,
    pub y: f64,
}

/// Transform the common coordinate to radial coordinate.
pub fn radialCoordinate(rad: f64, r: f64) -> RadialCoordinate {
    let rad = rad - PI / 2.0;
    RadialCoordinate { x: r * rad.cos(), y: r * rad.sin() }
}

/// All other shifts, applied to the smaller subtrees between w- and w+, are
/// performed by this function.
///
/// The implementation of this function was originally copied from "d3.js"
/// <https://github.com/d3/d3-hierarchy/blob/4c1f038f2725d6eae2e49b61d01456400694bac4/src/tree.js>
/// with some modifications made for this program.
/// See the license statement at the head of this file.
fn executeShifts(node: &Rc<TreeNode>, table: &HierTable) {
    let children = node.children.borrow().clone();
    let mut shift = 0.0;
    let mut change = 0.0;
    for child in children.iter().rev() {
        let childHier = table.of(child);
        let mut childHier = childHier.borrow_mut();
        childHier.prelim += shift;
        childHier.modifier += shift;
        change += childHier.change;
        shift += childHier.shift + change;
    }
}

/// The implementation of this function was originally copied from "d3.js"
/// <https://github.com/d3/d3-hierarchy/blob/4c1f038f2725d6eae2e49b61d01456400694bac4/src/tree.js>
/// with some modifications made for this program.
/// See the license statement at the head of this file.
///
/// The core of the algorithm. Here, a new subtree is combined with the
/// previous subtrees. Threads are used to traverse the inside and outside
/// contours of the left and right subtree up to the highest common level.
/// Whenever two nodes of the inside contours conflict, we compute the left
/// one of the greatest uncommon ancestors using the function nextAncestor()
/// and call moveSubtree() to shift the subtree and prepare the shifts of
/// smaller subtrees. Finally, we add a new thread (if necessary).
fn apportion(
    subtreeV: &Rc<TreeNode>, subtreeW: Option<&Rc<TreeNode>>, ancestor: &Rc<TreeNode>, separation: &SeparationFunc,
    table: &HierTable,
) -> Rc<TreeNode> {
    let mut ancestor = ancestor.clone();

    if let Some(subtreeW) = subtreeW {
        let mut nodeOutRight = subtreeV.clone();
        let mut nodeInRight = Some(subtreeV.clone());
        let parentNode = subtreeV.parentNode.borrow().upgrade().expect("the laid out node has a parent");
        let mut nodeOutLeft = parentNode.children.borrow()[0].clone();
        let mut nodeInLeft = Some(subtreeW.clone());

        let mut sumOutRight = table.of(&nodeOutRight).borrow().modifier;
        let mut sumInRight = table.of(subtreeV).borrow().modifier;
        let mut sumOutLeft = table.of(&nodeOutLeft).borrow().modifier;
        let mut sumInLeft = table.of(subtreeW).borrow().modifier;

        loop {
            nodeInLeft = nextRight(nodeInLeft.as_ref().expect("the loop goes on only on a node"), table);
            nodeInRight = nextLeft(nodeInRight.as_ref().expect("the loop goes on only on a node"), table);
            let (Some(inLeft), Some(inRight)) = (&nodeInLeft, &nodeInRight) else { break };

            // (The outer contours are at least as deep as the inner ones.)
            nodeOutRight = nextRight(&nodeOutRight, table).expect("the right outer contour goes on");
            nodeOutLeft = nextLeft(&nodeOutLeft, table).expect("the left outer contour goes on");
            table.of(&nodeOutRight).borrow_mut().ancestor = subtreeV.clone();
            let shift = table.of(inLeft).borrow().prelim + sumInLeft - table.of(inRight).borrow().prelim - sumInRight
                + separation(inLeft, inRight);
            if shift > 0.0 {
                moveSubtree(&nextAncestor(inLeft, subtreeV, &ancestor, table), subtreeV, shift, table);
                sumInRight += shift;
                sumOutRight += shift;
            }
            sumInLeft += table.of(inLeft).borrow().modifier;
            sumInRight += table.of(inRight).borrow().modifier;
            sumOutRight += table.of(&nodeOutRight).borrow().modifier;
            sumOutLeft += table.of(&nodeOutLeft).borrow().modifier;
        }
        if let Some(nodeInLeft) = &nodeInLeft {
            if nextRight(&nodeOutRight, table).is_none() {
                let outRightHier = table.of(&nodeOutRight);
                let mut outRightHier = outRightHier.borrow_mut();
                outRightHier.thread = Some(nodeInLeft.clone());
                outRightHier.modifier += sumInLeft - sumOutRight;
            }
        }
        if let Some(nodeInRight) = &nodeInRight {
            if nextLeft(&nodeOutLeft, table).is_none() {
                let outLeftHier = table.of(&nodeOutLeft);
                let mut outLeftHier = outLeftHier.borrow_mut();
                outLeftHier.thread = Some(nodeInRight.clone());
                outLeftHier.modifier += sumInRight - sumOutLeft;
                ancestor = subtreeV.clone();
            }
        }
    }
    ancestor
}

/// This function is used to traverse the right contour of a subtree.
/// It returns the rightmost child of node or the thread of node. The function
/// returns null if and only if node is on the highest depth of its subtree.
fn nextRight(node: &Rc<TreeNode>, table: &HierTable) -> Option<Rc<TreeNode>> {
    let children = node.children.borrow();
    if !children.is_empty() && node.isExpand.get() {
        Some(children[children.len() - 1].clone())
    } else {
        table.of(node).borrow().thread.clone()
    }
}

/// This function is used to traverse the left contour of a subtree (or a subforest).
/// It returns the leftmost child of node or the thread of node. The function
/// returns null if and only if node is on the highest depth of its subtree.
fn nextLeft(node: &Rc<TreeNode>, table: &HierTable) -> Option<Rc<TreeNode>> {
    let children = node.children.borrow();
    if !children.is_empty() && node.isExpand.get() {
        Some(children[0].clone())
    } else {
        table.of(node).borrow().thread.clone()
    }
}

/// If nodeInLeft’s ancestor is a sibling of node, returns nodeInLeft’s ancestor.
/// Otherwise, returns the specified ancestor.
fn nextAncestor(
    nodeInLeft: &Rc<TreeNode>, node: &Rc<TreeNode>, ancestor: &Rc<TreeNode>, table: &HierTable,
) -> Rc<TreeNode> {
    let leftAncestor = table.of(nodeInLeft).borrow().ancestor.clone();
    let sameParent = match (leftAncestor.parentNode.borrow().upgrade(), node.parentNode.borrow().upgrade()) {
        (Some(a), Some(b)) => Rc::ptr_eq(&a, &b),
        (None, None) => true,
        _ => false,
    };
    if sameParent {
        leftAncestor
    } else {
        ancestor.clone()
    }
}

/// The implementation of this function was originally copied from "d3.js"
/// <https://github.com/d3/d3-hierarchy/blob/4c1f038f2725d6eae2e49b61d01456400694bac4/src/tree.js>
/// with some modifications made for this program.
/// See the license statement at the head of this file.
///
/// Shifts the current subtree rooted at wr.
/// This is done by increasing prelim(w+) and modifier(w+) by shift.
fn moveSubtree(wl: &Rc<TreeNode>, wr: &Rc<TreeNode>, shift: f64, table: &HierTable) {
    let wlHier = table.of(wl);
    let wrHier = table.of(wr);
    let change = shift / (wrHier.borrow().i as f64 - wlHier.borrow().i as f64);
    {
        let mut wrHier = wrHier.borrow_mut();
        wrHier.change -= change;
        wrHier.shift += shift;
        wrHier.modifier += shift;
        wrHier.prelim += shift;
    }
    wlHier.borrow_mut().change += change;
}

/// The implementation of this function was originally copied from "d3.js"
/// <https://github.com/d3/d3-hierarchy/blob/4c1f038f2725d6eae2e49b61d01456400694bac4/src/tree.js>
/// with some modifications made for this program.
/// See the license statement at the head of this file.
fn defaultSeparation(node1: &Rc<TreeNode>, node2: &Rc<TreeNode>) -> f64 {
    let sameParent = match (node1.parentNode.borrow().upgrade(), node2.parentNode.borrow().upgrade()) {
        (Some(a), Some(b)) => Rc::ptr_eq(&a, &b),
        (None, None) => true,
        _ => false,
    };
    if sameParent {
        1.0
    } else {
        2.0
    }
}
