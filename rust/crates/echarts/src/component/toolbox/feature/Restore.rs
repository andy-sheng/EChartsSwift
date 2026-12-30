// Ported from echarts/src/component/toolbox/feature/Restore.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Str};

use crate::component::dataZoom::history;
use crate::component::toolbox::featureManager::{ToolboxFeature, ToolboxFeatureHooks};
use crate::core::{registerAction, ActionInfo, Api};
use crate::model::{GlobalModel, ResetOptionType};

pub struct RestoreOption;

impl ToolboxFeatureHooks for RestoreOption {
    fn onclick(&self, this: &Rc<ToolboxFeature>, ecModel: &Rc<GlobalModel>, api: &Api, _type: &Str) {
        history::clear(ecModel);

        api.dispatchAction(obj! { type: "restore", from: this.uid.clone() }.into());
    }
}

impl RestoreOption {
    pub fn getDefaultOption(ecModel: &GlobalModel) -> Object {
        obj! {
            show: true,
            icon: "M3.8,33.4 M47,18.9h9.8V8.7 M56.3,20.1 C52.1,9,40.5,0.6,26.8,2.1C12.6,3.7,1.6,16.2,2.1,30.6 M13,41.1H3.1v10.2 M3.7,39.9c4.2,11.1,15.8,19.5,29.5,18 c14.2-1.6,25.2-14.1,24.7-28.5",
            title: ecModel.getLocaleModel().get(["toolbox", "restore", "title"])
        }
    }
}

// TODO: SELF REGISTERED.
pub fn installRestore() {
    let action = ActionInfo::new("restore", |_payload, ecModel, _api| {
        ecModel.resetOption(ResetOptionType::Recreate, &[]);
        None
    });
    registerAction(action.event("restore").update("prepareAndUpdate"));
}
