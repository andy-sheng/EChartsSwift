// Ported from echarts/src/component/dataZoom/SelectZoomModel.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::model::{ComponentHooks, ComponentModel, GlobalModel};

use super::dataZoomModel;

pub struct SelectDataZoomModel;

impl ComponentHooks for SelectDataZoomModel {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        dataZoomModel::init(this, ecModel);
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, option: &Value, _ecModel: &Rc<GlobalModel>) {
        dataZoomModel::mergeOption(this, option);
    }
}
