// Ported from zrender/src/Storage.ts — keep in sync with upstream

use crate::element::{El, Element, Kind};
use crate::graphic::constants::REDRAW_BIT;
use crate::tool::morphPath::isCombineMorphing;
use std::cell::{Cell, Ref, RefCell};
use std::cmp::Ordering;
use std::rc::Rc;

fn shapeCompareFunc(a: &El, b: &El) -> Ordering {
    let by = |member: fn(&Element) -> f64| member(a).total_cmp(&member(b));
    by(|el| el.zlevel.get() + 0.0).then_with(|| by(|el| el.z.get() + 0.0)).then_with(|| by(|el| el.z2.get() + 0.0))
}

#[derive(Default)]
pub struct Storage {
    _roots: RefCell<Vec<El>>,
    _displayList: RefCell<Vec<El>>,
}

impl Storage {
    /// Of the roots and all their descendants. A callback that returns true leaves out those of its element.
    pub fn traverse(&self, cb: &mut dyn FnMut(&El) -> bool) {
        for root in self.getRoots() {
            root.traverse(cb);
        }
    }

    /// get a list of elements to be rendered
    ///
    /// `update`: whether to update elements before return
    pub fn getDisplayList(&self, update: bool, includeIgnore: bool) -> Ref<'_, Vec<El>> {
        // If displaylist is not created yet. Update force
        if update || self._displayList.borrow().is_empty() {
            self.updateDisplayList(includeIgnore);
        }
        self._displayList.borrow()
    }

    /// 更新图形的绘制队列。
    /// 每次绘制前都会调用，该方法会先深度优先遍历整个树，更新所有Group和Shape的变换并且把所有可见的Shape保存到数组中，
    /// 最后根据绘制的优先级（zlevel > z > 插入顺序）排序得到绘制队列
    pub fn updateDisplayList(&self, includeIgnore: bool) {
        // Taken out: an update can call something that asks for the list.
        let mut displayList = std::mem::take(&mut *self._displayList.borrow_mut());
        displayList.clear();
        for root in self.getRoots() {
            _updateAndAddDisplayable(&mut displayList, &root, &[], includeIgnore);
        }

        // PENDING: Indicatively, it may cost over 10~20ms when list length is over 1e5.
        // See PENDING_SEPARATE_DISPLAY_LIST
        displayList.sort_by(shapeCompareFunc);
        *self._displayList.borrow_mut() = displayList;
    }

    /// 添加图形(Displayable)或者组(Group)到根节点
    pub fn addRoot(&self, el: &El) {
        if el.zr().is_some_and(|zr| std::ptr::eq(&zr.storage, self)) {
            return;
        }

        self._roots.borrow_mut().push(el.clone());
    }

    /// 删除指定的图形(Displayable)或者组(Group)
    pub fn delRoot(&self, el: &El) {
        self._roots.borrow_mut().retain(|root| !Rc::ptr_eq(root, el));
    }

    pub fn delAllRoots(&self) {
        self._roots.borrow_mut().clear();
        self._displayList.borrow_mut().clear();
    }

    pub fn getRoots(&self) -> Vec<El> {
        self._roots.borrow().clone()
    }
}

fn _updateAndAddDisplayable(displayList: &mut Vec<El>, el: &El, parentClipPaths: &[El], includeIgnore: bool) {
    if el.ignore.get() && !includeIgnore {
        return;
    }

    let hooks = el.hooks();
    if let Some(hooks) = &hooks {
        hooks.beforeUpdate(el);
    }
    el.update();
    if let Some(hooks) = &hooks {
        hooks.afterUpdate(el);
    }

    let mut thisClipPaths = std::mem::take(&mut *el.__clipPaths.borrow_mut());
    thisClipPaths.clear();

    if !el.ignoreClip.get() {
        // PENDING: performance?
        thisClipPaths.extend_from_slice(parentClipPaths);

        let mut parentClipPath = el.clone();
        // Recursively add clip path
        while let Some(currentClipPath) = parentClipPath.getClipPath() {
            // clipPath 的变换是基于使用这个 clipPath 的元素
            // TODO: parent should be group type.
            *currentClipPath.parent.borrow_mut() = Rc::downgrade(&parentClipPath);
            currentClipPath.updateTransform();

            thisClipPaths.push(currentClipPath.clone());

            parentClipPath = currentClipPath;
        }
    }

    // ZRText and Group and combining morphing Path may use children
    if matches!(el.kind, Kind::Group(_) | Kind::Text(_)) || isCombineMorphing(el) {
        let mut i = 0;
        while let Some(child) = el.childRefAt(i) {
            // Force to mark as dirty if group is dirty
            if el.__dirty.get() != 0 {
                child.addDirty(REDRAW_BIT);
            }

            _updateAndAddDisplayable(displayList, &child, &thisClipPaths, includeIgnore);
            i += 1;
        }

        // Mark group clean here
        el.__dirty.set(0);
    } else {
        // Avoid invalid z, z2, zlevel cause sorting error.
        let valid = |z: &Cell<f64>| {
            if z.get().is_nan() {
                z.set(0.0);
            }
        };
        valid(&el.z);
        valid(&el.z2);
        valid(&el.zlevel);

        displayList.push(el.clone());
    }

    // Add decal
    if let Some(decalEl) = el.getDecalElement() {
        _updateAndAddDisplayable(displayList, &decalEl, &thisClipPaths, includeIgnore);
    }

    // Add attached text element and guide line.
    if let Some(textGuide) = el.getTextGuideLine() {
        _updateAndAddDisplayable(displayList, &textGuide, &thisClipPaths, includeIgnore);
    }

    if let Some(textEl) = el.getTextContent() {
        _updateAndAddDisplayable(displayList, &textEl, &thisClipPaths, includeIgnore);
    }

    *el.__clipPaths.borrow_mut() = thisClipPaths;
}
