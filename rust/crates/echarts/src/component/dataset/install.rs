// Ported from echarts/src/component/dataset/install.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::data::helper::sourceManager::SourceManager;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel};

struct DatasetModel;

impl ComponentHooks for DatasetModel {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.superInit(ecModel);
        let _ = this.sourceManager.set(Rc::new(SourceManager::new(this)));
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, newOption: &Value, ecModel: &Rc<GlobalModel>) {
        this.superMergeOption(newOption, ecModel);
        // upstream: `disableTransformOptionMerge`. The transform is replaced and not merged.
        let transform = newOption.get("transform");
        if !transform.is_nullish() {
            this.updateOption(|option| option.set("transform", transform.clone()));
        }
    }

    fn optionUpdated(&self, this: &Rc<ComponentModel>, _newCptOption: Option<&Value>, _isInit: bool) {
        this.getSourceManager().dirty();
    }
}

pub fn install() {
    registerClass(ComponentClass {
        type_: "dataset".into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/dataset.json"),
        hooks: || Box::new(DatasetModel),
    });
}
