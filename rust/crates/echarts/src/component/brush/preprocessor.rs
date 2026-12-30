// Ported from echarts/src/component/brush/preprocessor.ts — keep in sync with upstream

use jsvalue::{obj, Object, Value};

use crate::util::model::normalizeToArray;

const DEFAULT_TOOLBOX_BTNS: [&str; 4] = ["rect", "polygon", "keep", "clear"];

pub fn brushPreprocessor(option: &mut Object, isNew: bool) {
    let brushComponents = normalizeToArray(option.at("brush"));

    if brushComponents.is_empty() {
        return;
    }

    let mut brushComponentSpecifiedBtns: Vec<Value> = Vec::new();

    for brushOpt in &brushComponents {
        brushComponentSpecifiedBtns.extend_from_slice(brushOpt.get("toolbox").as_array().unwrap_or(&[]));
    }

    let toolbox = option.at("toolbox");
    if !(if toolbox.is_array() { toolbox.at(0) } else { toolbox }).truthy() {
        option.set("toolbox", vec![Value::from(obj! { feature: Object::new() })]);
    }
    let toolbox = option.get_mut("toolbox").and_then(|toolbox| match toolbox {
        Value::Array(_) => toolbox.array_mut()?.first_mut(),
        toolbox => Some(toolbox),
    });
    let member = |object: &mut Object, key: &'static str, default: Value| {
        if !object.at(key).truthy() {
            object.set(key, default);
        }
    };
    let Some(toolbox) = toolbox.and_then(Value::object_mut) else { return };
    member(toolbox, "feature", Object::new().into());
    let Some(toolboxFeature) = toolbox.get_mut("feature").and_then(Value::object_mut) else { return };
    member(toolboxFeature, "brush", Object::new().into());
    let Some(toolboxBrush) = toolboxFeature.get_mut("brush").and_then(Value::object_mut) else { return };
    member(toolboxBrush, "type", Vec::<Value>::new().into());
    let Some(brushTypes) = toolboxBrush.get_mut("type").and_then(Value::array_mut) else { return };

    brushTypes.extend(brushComponentSpecifiedBtns);

    // upstream: `removeDuplicates`
    let mut known: Vec<String> = Vec::new();
    brushTypes.retain(|item| {
        let key = item.to_js_string();
        let isNew = !known.contains(&key);
        if isNew {
            known.push(key);
        }
        isNew
    });

    if isNew && brushTypes.is_empty() {
        brushTypes.extend(DEFAULT_TOOLBOX_BTNS.map(Value::from));
    }
}
