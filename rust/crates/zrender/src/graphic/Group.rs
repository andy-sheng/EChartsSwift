// Ported from zrender/src/graphic/Group.ts — keep in sync with upstream
//! Group是一个容器，可以插入子节点，Group的变换也会被应用到子节点上

use super::constants::REDRAW_BIT;
use crate::core::BoundingRect;
use crate::element::{El, Element, Kind};
use std::cell::RefCell;
use std::rc::{Rc, Weak};

pub struct Group;

impl Group {
    pub fn new() -> El {
        Element::create("group", Kind::Group(RefCell::default()), REDRAW_BIT)
    }
}

/// The methods of `Group`. They do nothing for other elements.
impl Element {
    fn groupChildren(&self) -> Option<&RefCell<Vec<El>>> {
        if let Kind::Group(children) = &self.kind { Some(children) } else { None }
    }

    /// Get children copy.
    pub fn children(&self) -> Vec<El> {
        self.groupChildren().map(|c| c.borrow().clone()).unwrap_or_default()
    }

    /// 获取指定 index 的儿子节点
    pub fn childAt(&self, idx: usize) -> Option<El> {
        self.groupChildren()?.borrow().get(idx).cloned()
    }

    /// upstream: `childrenRef()[idx]`, which a text and a path that is being combined have, too.
    pub(crate) fn childRefAt(&self, idx: usize) -> Option<El> {
        match &self.kind {
            Kind::Group(children) => children.borrow().get(idx).cloned(),
            Kind::Text(text) => text._children.borrow().get(idx).cloned(),
            Kind::Path(_) => self._combineMorphingChildren()?.get(idx).cloned(),
            _ => None,
        }
    }

    /// 获取指定名字的儿子节点
    pub fn childOfName(&self, name: &str) -> Option<El> {
        self.groupChildren()?.borrow().iter().find(|child| *child.name.borrow() == *name).cloned()
    }

    pub fn childCount(&self) -> usize {
        self.groupChildren().map_or(0, |c| c.borrow().len())
    }

    fn isParentOf(&self, child: &Element) -> bool {
        child.parent().is_some_and(|p| p.is(self))
    }

    /// 添加子节点到最后
    pub fn add(&self, child: &El) -> &Self {
        // upstream says in a build for development that a `child` with a host has been used as an attachment.
        if let Some(children) = self.groupChildren().filter(|_| !child.is(self) && !self.isParentOf(child)) {
            children.borrow_mut().push(child.clone());
            self._doAdd(child);
        }
        self
    }

    /// 添加子节点在 nextSibling 之前
    pub fn addBefore(&self, child: &El, nextSibling: &El) -> &Self {
        if let Some(children) = self.groupChildren().filter(|_| !child.is(self) && !self.isParentOf(child)) {
            let idx = children.borrow().iter().position(|c| c.is(nextSibling));
            if let Some(idx) = idx {
                children.borrow_mut().insert(idx, child.clone());
                self._doAdd(child);
            }
        }
        self
    }

    pub fn replace(&self, oldChild: &El, newChild: &El) -> &Self {
        let idx = self.groupChildren().and_then(|c| c.borrow().iter().position(|c| c.is(oldChild)));
        if let Some(idx) = idx {
            self.replaceAt(newChild, idx);
        }
        self
    }

    pub fn replaceAt(&self, child: &El, index: usize) -> &Self {
        let Some(children) = self.groupChildren() else { return self };
        let Some(old) = self.childAt(index) else { return self };
        if !child.is(self) && !self.isParentOf(child) && !child.is(&old) {
            children.borrow_mut()[index] = child.clone();

            *old.parent.borrow_mut() = Weak::new();
            if let Some(zr) = self.zr() {
                old.removeSelfFromZr(&zr);
            }

            self._doAdd(child);
        }
        self
    }

    fn _doAdd(&self, child: &El) {
        if let Some(parent) = child.parent() {
            // Parent must be a group
            parent.remove(child);
        }

        *child.parent.borrow_mut() = Rc::downgrade(&self.el());

        if let Some(zr) = self.zr() {
            if !child.zr().is_some_and(|own| Rc::ptr_eq(&own, &zr)) {
                child.addSelfToZr(&zr);
            }

            // NOTE: Group does not mark itself dirty when adding children.
            // Otherwise, a dirty group will dirty all children in _updateAndAddDisplayable,
            // which breaks incremental case.

            zr.refresh();
        }
    }

    /// Remove child
    pub fn remove(&self, child: &Element) -> &Self {
        let Some(children) = self.groupChildren() else { return self };
        let Some(idx) = children.borrow().iter().position(|c| c.is(child)) else { return self };
        let child = children.borrow_mut().remove(idx);

        *child.parent.borrow_mut() = Weak::new();

        if let Some(zr) = self.zr() {
            child.removeSelfFromZr(&zr);
            zr.refresh();
        }
        self
    }

    /// Remove all children
    pub fn removeAll(&self) -> &Self {
        let children = self.groupChildren().map(|c| std::mem::take(&mut *c.borrow_mut())).unwrap_or_default();
        let zr = self.zr();
        for child in children {
            if let Some(zr) = &zr {
                child.removeSelfFromZr(zr);
            }
            *child.parent.borrow_mut() = Weak::new();
        }
        self
    }

    /// 遍历所有子节点
    pub fn eachChild(&self, mut cb: impl FnMut(&El, usize)) -> &Self {
        let mut i = 0;
        while let Some(child) = self.childAt(i) {
            cb(&child, i);
            i += 1;
        }
        self
    }
}

/// upstream: `group.getBoundingRect(includeChildren)`
pub fn groupBoundingRect(children: &[El]) -> BoundingRect {
    // TODO Caching
    // FIXME: if no child or all ignored, the returned boundingRect (0, 0, 0, 0)
    //  is not a correct bounding rect in some scenarios, such as rect union and intersection detection.
    let mut rect: Option<BoundingRect> = None;
    for child in children {
        // TODO invisible?
        if child.ignore.get() || child.invisible.get() {
            continue;
        }

        let mut childRect = child.getBoundingRect();
        // TODO
        // The boundingRect cacluated by transforming original
        // rect may be bigger than the actual bundingRect when rotation
        // is used. (Consider a circle rotated aginst its center, where
        // the actual boundingRect should be the same as that not be
        // rotated.) But we can not find better approach to calculate
        // actual boundingRect yet, considering performance.
        childRect.applyTransform(Some(&child.getLocalTransform()));
        match &mut rect {
            Some(rect) => rect.union(&childRect),
            None => rect = Some(childRect),
        }
    }
    rect.unwrap_or_default()
}
