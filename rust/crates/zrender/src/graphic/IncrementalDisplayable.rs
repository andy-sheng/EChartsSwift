// Ported from zrender/src/graphic/IncrementalDisplayable.ts — keep in sync with upstream

/**
 * Displayable for incremental rendering. It will be rendered in a separate layer
 * IncrementalDisplay have two main methods. `clearDisplayables` and `addDisplayables`
 * addDisplayables will render the added displayables incremetally.
 *
 * It use a notClear flag to tell the painter don't clear the layer if it's the first element.
 *
 * It's not available for SVG rendering.
 */
use super::constants::REDRAW_BIT;
use crate::core::BoundingRect;
use crate::element::{El, Element, Kind};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// upstream: `INCREMENTAL_ID_TRUE_COMPAT` of core/types.ts
pub const INCREMENTAL_ID_TRUE_COMPAT: u32 = 1;

// TODO Style override ?

/// The members of an incremental displayable that other elements do not have.
pub struct IncrementalData {
    pub notClear: Cell<bool>,
    _displayables: RefCell<Vec<El>>,
    _temporaryDisplayables: RefCell<Vec<El>>,
    _cursor: Cell<usize>,
}

impl Default for IncrementalData {
    fn default() -> IncrementalData {
        IncrementalData {
            notClear: Cell::new(true),
            _displayables: RefCell::default(),
            _temporaryDisplayables: RefCell::default(),
            _cursor: Cell::new(0),
        }
    }
}

pub struct IncrementalDisplayable;

impl IncrementalDisplayable {
    pub fn new() -> El {
        let el = Element::create("incremental", Kind::Incremental(IncrementalData::default()), REDRAW_BIT);
        el.incremental.set(INCREMENTAL_ID_TRUE_COMPAT);
        el
    }
}

impl Element {
    pub fn asIncremental(&self) -> Option<&IncrementalData> {
        if let Kind::Incremental(data) = &self.kind { Some(data) } else { None }
    }

    // getCurrentCursor / updateCursorAfterBrush
    // is used in graphic.ts. It's not provided for developers
    pub fn getCursor(&self) -> usize {
        self.asIncremental().map_or(0, |data| data._cursor.get())
    }

    /// Update cursor after brush.
    ///
    /// upstream: `innerAfterBrush`, which the painter calls on every displayable
    pub fn innerAfterBrush(&self) {
        if let Some(data) = self.asIncremental() {
            data._cursor.set(data._displayables.borrow().len());
        }
    }

    /// upstream keeps the misspelling `clearDisplaybles`
    pub fn clearDisplayables(&self) {
        let Some(data) = self.asIncremental() else { return };
        data._displayables.borrow_mut().clear();
        data._temporaryDisplayables.borrow_mut().clear();
        data._cursor.set(0);
        self.markRedraw();

        data.notClear.set(false);
    }

    pub fn clearTemporalDisplayables(&self) {
        let Some(data) = self.asIncremental() else { return };
        data._temporaryDisplayables.borrow_mut().clear();
    }

    pub fn addDisplayable(&self, displayable: &El, notPersistent: bool) {
        let Some(data) = self.asIncremental() else { return };
        if notPersistent {
            data._temporaryDisplayables.borrow_mut().push(displayable.clone());
        } else {
            data._displayables.borrow_mut().push(displayable.clone());
        }
        self.markRedraw();
    }

    pub fn addDisplayables(&self, displayables: &[El], notPersistent: bool) {
        for displayable in displayables {
            self.addDisplayable(displayable, notPersistent);
        }
    }

    pub fn getDisplayables(&self) -> Vec<El> {
        self.asIncremental().map_or_else(Vec::new, |data| data._displayables.borrow().clone())
    }

    pub fn getTemporalDisplayables(&self) -> Vec<El> {
        self.asIncremental().map_or_else(Vec::new, |data| data._temporaryDisplayables.borrow().clone())
    }

    pub fn eachPendingDisplayable(&self, mut cb: impl FnMut(&El)) {
        let Some(data) = self.asIncremental() else { return };
        for displayable in data._displayables.borrow().iter().skip(data._cursor.get()) {
            cb(displayable);
        }
        for displayable in data._temporaryDisplayables.borrow().iter() {
            cb(displayable);
        }
    }

    /// The displayables from `from` on, and the temporary ones: what a painter whose layer keeps its
    /// pixels still has to draw.
    pub fn pendingDisplayables(&self, from: usize) -> Vec<El> {
        let Some(data) = self.asIncremental() else { return Vec::new() };
        let mut pending: Vec<El> = data._displayables.borrow().iter().skip(from).cloned().collect();
        pending.extend(data._temporaryDisplayables.borrow().iter().cloned());
        pending
    }

    /// upstream: the `update` override
    pub(crate) fn _incrementalUpdate(&self, data: &IncrementalData) {
        self.updateTransform();
        let update = |displayable: &El| {
            // PENDING
            *displayable.parent.borrow_mut() = Rc::downgrade(&self.el());
            displayable.update();
            *displayable.parent.borrow_mut() = std::rc::Weak::new();
        };
        for displayable in data._displayables.borrow().iter().skip(data._cursor.get()) {
            update(displayable);
        }
        for displayable in data._temporaryDisplayables.borrow().iter() {
            update(displayable);
        }
    }

    /// upstream: the `getBoundingRect` override
    pub(crate) fn _incrementalBoundingRect(&self, data: &IncrementalData) -> BoundingRect {
        self._rect.get().unwrap_or_else(|| {
            let mut rect = BoundingRect::new(f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
            for displayable in data._displayables.borrow().iter() {
                let mut childRect = displayable.getBoundingRect();
                if displayable.tf().needLocalTransform() {
                    childRect.applyTransform(Some(&displayable.getLocalTransform()));
                }
                rect.union(&childRect);
            }
            self._rect.set(Some(rect));
            rect
        })
    }

    /// upstream: the `contain` override
    pub(crate) fn _incrementalContain(&self, data: &IncrementalData, x: f64, y: f64) -> bool {
        let localPos = self.tf().transformCoordToLocal(x, y);
        let rect = self.getBoundingRect();

        if rect.contain(localPos[0], localPos[1]) {
            for displayable in data._displayables.borrow().iter() {
                if displayable.contain(x, y) {
                    return true;
                }
            }
        }
        false
    }
}
