// Ported from echarts/src/component/toolbox/feature/SaveAsImage.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::platform;

use crate::component::toolbox::featureManager::{ToolboxFeature, ToolboxFeatureHooks};
use crate::core::{Api, DataURLOpts};
use crate::model::GlobalModel;
use crate::util::model::normalizeToArray;
use crate::visual::tokens;

pub struct SaveAsImage;

impl ToolboxFeatureHooks for SaveAsImage {
    fn onclick(&self, this: &Rc<ToolboxFeature>, ecModel: &Rc<GlobalModel>, api: &Api, _type: &Str) {
        let Some(model) = this.model() else { return };
        let titleText = ecModel.getComponent("title", Some(0)).map(|title| title.option().get("text").clone());
        let title = model.get("name").or_falsy(titleText).or_falsy("echarts");
        // (There is no SVG painter.)
        let type_ = model.getIgnoreParent("type").or_falsy("png").to_js_string();

        let name = format!("{}.{type_}", title.to_js_string());
        let excludeComponents = normalizeToArray(&model.get("excludeComponents"));
        let opts = DataURLOpts {
            type_: type_.into(),
            backgroundColor: model
                .getIgnoreParent("backgroundColor")
                .or_falsy(ecModel.get("backgroundColor"))
                .or_falsy(tokens::color::neutral00),
            connectedBackgroundColor: model.get("connectedBackgroundColor"),
            excludeComponents: excludeComponents.iter().map(|type_| type_.to_js_string().into()).collect(),
            pixelRatio: model.get("pixelRatio").as_f64().unwrap_or(0.0),
        };
        // upstream: a link with the attribute `download` opens the data URL
        api.getConnectedDataURL(&opts, &|image| platform::saveAsImage(&name, image));
    }
}

impl SaveAsImage {
    pub fn getDefaultOption(ecModel: &GlobalModel) -> Object {
        obj! {
            show: true,
            icon: "M4.7,22.9L29.3,45.5L54.7,23.4M4.6,43.6L4.6,58L53.8,58L53.8,43.6M29.2,45.1L29.2,0",
            title: ecModel.getLocaleModel().get(["toolbox", "saveAsImage", "title"]),
            type: "png",
            // Default use option.backgroundColor
            // backgroundColor: '#fff',
            connectedBackgroundColor: tokens::color::neutral00,
            name: "",
            excludeComponents: vec![Value::from("toolbox")],
            // use current pixel ratio of device by default
            // pixelRatio: 1,
            lang: ecModel.getLocaleModel().get(["toolbox", "saveAsImage", "lang"])
        }
    }
}
