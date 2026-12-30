// Ported from echarts/src/component/dataZoom/DataZoomView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::Value;

use crate::core::{Api, ExtensionAPI};
use crate::model::{ComponentModel, GlobalModel};

/// The base of the dataZoom views: the members that `render` stores. The concrete views embed it
/// (Rust has no view inheritance).
#[derive(Default)]
pub struct DataZoomView {
    pub dataZoomModel: RefCell<Option<Rc<ComponentModel>>>,
    pub ecModel: RefCell<Option<Rc<GlobalModel>>>,
    pub api: RefCell<Option<Weak<dyn ExtensionAPI>>>,
}

impl DataZoomView {
    pub fn render(&self, dataZoomModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, _payload: &Value) {
        self.dataZoomModel.replace(Some(dataZoomModel.clone()));
        self.ecModel.replace(Some(ecModel.clone()));
        self.api.replace(Some(Rc::downgrade(api)));
    }
}
