// Ported from echarts/src/component/axis/AxisView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::component::axisPointer::modelHelper as axisPointerModelHelper;
use crate::component::axisPointer::{AxisPointer as _, BaseAxisPointer};
use crate::core::Api;
use crate::model::ComponentModel;

type AxisPointerConstructor = fn() -> Rc<BaseAxisPointer>;

thread_local! {
    static axisPointerClazz: RefCell<HashMap<&'static str, AxisPointerConstructor>> = RefCell::default();
}

/// Base class of AxisView. The axis views that have an axis pointer embed it and call its methods,
/// where upstream inherits.
pub struct AxisView {
    /// @private
    _axisPointer: RefCell<Option<Rc<BaseAxisPointer>>>,

    /// @protected
    axisPointerClass: &'static str,
}

impl AxisView {
    pub fn new(axisPointerClass: &'static str) -> AxisView {
        AxisView { _axisPointer: RefCell::default(), axisPointerClass }
    }

    /// upstream: `render`, which the sub-class calls at the end of its own `render`
    pub fn render(&self, axisModel: &Rc<ComponentModel>, api: &Api) {
        // FIXME
        // This process should proformed after coordinate systems updated
        // (axis scale updated), and should be performed each time update.
        // So put it here temporarily, although it is not appropriate to
        // put a model-writing procedure in `view`.
        if !self.axisPointerClass.is_empty() {
            axisPointerModelHelper::fixValue(axisModel);
        }

        self._doUpdateAxisPointerClass(axisModel, api, true);
    }

    /// Action handler: the method that the `updateAxisPointer` action calls on every view.
    pub fn updateAxisPointer(&self, axisModel: &Rc<ComponentModel>, api: &Api) {
        self._doUpdateAxisPointerClass(axisModel, api, false);
    }

    /// upstream: `remove` (note that `CartesianAxisView` overrides it without calling it)
    pub fn remove(&self, api: &Api) {
        if let Some(axisPointer) = &*self._axisPointer.borrow() {
            axisPointer.remove(api);
        }
    }

    /// upstream: `dispose`
    pub fn dispose(&self, api: &Api) {
        self._disposeAxisPointer(api);
    }

    fn _doUpdateAxisPointerClass(&self, axisModel: &Rc<ComponentModel>, api: &Api, forceRender: bool) {
        let Some(clazz) = AxisView::getAxisPointerClass(self.axisPointerClass) else {
            return;
        };
        let axisPointerModel = axisPointerModelHelper::getAxisPointerModel(axisModel);
        match axisPointerModel {
            Some(axisPointerModel) => {
                let axisPointer = self._axisPointer.borrow().clone();
                let axisPointer = axisPointer.unwrap_or_else(|| {
                    let created = clazz();
                    self._axisPointer.replace(Some(created.clone()));
                    created
                });
                axisPointer.render(axisModel, &axisPointerModel, api, forceRender);
            }
            None => self._disposeAxisPointer(api),
        }
    }

    fn _disposeAxisPointer(&self, api: &Api) {
        if let Some(axisPointer) = self._axisPointer.take() {
            axisPointer.dispose(api);
        }
    }

    pub fn registerAxisPointerClass(type_: &'static str, clazz: AxisPointerConstructor) {
        axisPointerClazz.with_borrow_mut(|all| {
            debug_assert!(!all.contains_key(type_), "axisPointer {type_} exists");
            all.insert(type_, clazz);
        });
    }

    pub fn getAxisPointerClass(type_: &str) -> Option<AxisPointerConstructor> {
        if type_.is_empty() {
            return None;
        }
        axisPointerClazz.with_borrow(|all| all.get(type_).copied())
    }
}
