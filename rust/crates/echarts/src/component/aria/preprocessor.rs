// Ported from echarts/src/component/aria/preprocessor.ts — keep in sync with upstream

use jsvalue::{Object, Value};

pub(super) fn ariaPreprocessor(option: &mut Object) {
    let Some(aria) = option.get_mut("aria").and_then(Value::object_mut) else { return };
    // aria.show is deprecated and should use aria.enabled instead
    if !aria.at("show").is_nullish() {
        let show = aria.at("show").clone();
        aria.set("enabled", show);
    }

    if !aria.at("label").truthy() {
        aria.set("label", Object::new());
    }
    // move description, general, series, data to be under aria.label
    for name in ["description", "general", "series", "data"] {
        let moved = aria.at(name).clone();
        if !moved.is_nullish() {
            if let Some(label) = aria.get_mut("label").and_then(Value::object_mut) {
                label.set(name, moved);
            }
        }
    }
}
