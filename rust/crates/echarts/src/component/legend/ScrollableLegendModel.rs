// Ported from echarts/src/component/legend/ScrollableLegendModel.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Object, Value};

use super::LegendModelHooks;
use crate::model::{ComponentHooks, ComponentModel, GlobalModel, LayoutMode};
use crate::util::layout::{getLayoutParams, mergeLayoutParam};

pub struct ScrollableLegendModelHooks;

pub fn setScrollDataIndex(this: &ComponentModel, scrollDataIndex: &Value) {
    this.updateOption(|option| option.set("scrollDataIndex", scrollDataIndex.clone()));
}

impl ComponentHooks for ScrollableLegendModelHooks {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        let inputPositionParams = getLayoutParams(&this.option());

        LegendModelHooks.init(this, ecModel);

        mergeAndNormalizeLayoutParams(this, &inputPositionParams);
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, option: &Value, ecModel: &Rc<GlobalModel>) {
        LegendModelHooks.mergeOption(this, option, ecModel);

        mergeAndNormalizeLayoutParams(this, option.as_object().unwrap_or(&Object::new()));
    }

    fn optionUpdated(&self, this: &Rc<ComponentModel>, newCptOption: Option<&Value>, isInit: bool) {
        LegendModelHooks.optionUpdated(this, newCptOption, isInit);
    }
}

// Do not `ignoreSize` to enable setting {left: 10, right: 10}.
fn mergeAndNormalizeLayoutParams(legendModel: &ComponentModel, raw: &Object) {
    // upstream writes `ignoreSize: !!ignoreSize` of an array, which is always true.
    legendModel.updateOption(|target| mergeLayoutParam(target, raw, LayoutMode { ignoreSize: [true, true] }));
}
