// Ported from echarts/src/chart/custom/CustomSeries.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Object, Value};
use zrender::El;

use crate::chart::helper::createSeriesData::{createSeriesData, CreateSeriesDataOpt};
use crate::data::SeriesData;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel};

// Also compat with ec4, where
// `visual('color') visual('borderColor')` is supported.
pub const STYLE_VISUAL_TYPE: [(&str, &str); 2] = [("color", "fill"), ("borderColor", "stroke")];

pub const NON_STYLE_VISUAL_PROPS: [&str; 7] =
    ["symbol", "symbolSize", "symbolKeepAspect", "legendIcon", "visualMeta", "liftZ", "decal"];

#[derive(Default)]
pub struct CustomInnerStore {
    pub info: RefCell<Value>,
    pub customPathData: RefCell<Value>,
    pub customGraphicType: RefCell<Value>,
    pub customImagePath: RefCell<Value>,
}

pub fn customInnerStore(el: &El) -> Rc<CustomInnerStore> {
    el.inner()
}

struct CustomSeriesModel;

impl ComponentHooks for CustomSeriesModel {
    // preventAutoZ = true;

    // (Upstream stores `currentZLevel` and `currentZ` in `optionUpdated`. Here the view reads them.)

    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        Some(createSeriesData(None, this, CreateSeriesDataOpt::default()))
    }

    fn addDataParamsOfElement(&self, params: &mut Object, el: &El) {
        params.set("info", customInnerStore(el).info.borrow().clone());
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.custom".into(),
        dependencies: &["grid", "polar", "geo", "singleAxis", "calendar", "matrix"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.custom.json"),
        hooks: || Box::new(CustomSeriesModel),
    });
}
