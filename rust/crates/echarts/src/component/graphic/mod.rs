// Ported from echarts/src/component/graphic/install.ts — keep in sync with upstream

#[path = "GraphicModel.rs"]
mod graphicModel;
#[path = "GraphicView.rs"]
mod graphicView;

pub use graphicView::eventOfHandler;

use jsvalue::{obj, Object, Value};

use crate::extension::registerPreprocessor;
use crate::model::{registerClass, ComponentClass};
use crate::view::registerComponentView;

pub fn install() {
    registerClass(ComponentClass {
        type_: "graphic".into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/graphic.json"),
        hooks: || Box::new(graphicModel::GraphicComponentModel),
    });
    registerComponentView("graphic", || Box::<graphicView::GraphicComponentView>::default());

    registerPreprocessor(preprocessor);
}

fn preprocessor(option: &mut Object) {
    let graphicOption = option.at("graphic");

    // Convert
    // {graphic: [{left: 10, type: 'circle'}, ...]}
    // or
    // {graphic: {left: 10, type: 'circle'}}
    // to
    // {graphic: [{elements: [{left: 10, type: 'circle'}, ...]}]}
    let elements = |elements: Value| Value::from(vec![Value::from(obj! { elements: elements })]);
    let converted = match graphicOption {
        Value::Array(list) => {
            let first = list.first().cloned().unwrap_or_default();
            if !first.get("elements").truthy() {
                elements(graphicOption.clone())
            } else {
                // Only one graphic instance can be instantiated. (We don't
                // want that too many views are created in echarts._viewMap.)
                vec![first].into()
            }
        }
        graphicOption if graphicOption.truthy() && !graphicOption.get("elements").truthy() => {
            elements(vec![graphicOption.clone()].into())
        }
        _ => return,
    };
    option.set("graphic", converted);
}
