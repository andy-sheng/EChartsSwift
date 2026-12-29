// Ported from echarts/src/component/axisPointer/AxisPointer.ts — keep in sync with upstream

use std::rc::Rc;

use crate::core::Api;
use crate::model::{ComponentModel, Model};

pub trait AxisPointer {
    /// If `show` called, axisPointer must be displayed or remain its original status.
    fn render(&self, axisModel: &Rc<ComponentModel>, axisPointerModel: &Model, api: &Api, forceRender: bool);

    /// If `hide` called, axisPointer must be hidden.
    fn remove(&self, api: &Api);

    fn dispose(&self, api: &Api);
}
