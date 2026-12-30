// Ported from echarts/src/component/dataZoom/SelectZoomView.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::view::{View, ViewHooks};

use super::DataZoomView;

#[derive(Default)]
pub struct SelectDataZoomView {
    base: DataZoomView,
}

impl ViewHooks for SelectDataZoomView {
    fn render(&self, _this: &Rc<View>, model: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
        self.base.render(model, ecModel, api, payload);
    }
}
