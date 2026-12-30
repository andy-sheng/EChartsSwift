// Ported from echarts/src/component/timeline/preprocessor.ts — keep in sync with upstream

use jsvalue::{Object, Value};

pub(super) fn timelinePreprocessor(option: &mut Object) {
    match option.get_mut("timeline") {
        Some(Value::Array(timelineOpt)) => {
            std::rc::Rc::make_mut(timelineOpt).iter_mut().filter_map(Value::object_mut).for_each(compatibleEC2);
        }
        Some(timelineOpt) => {
            if let Some(opt) = timelineOpt.object_mut() {
                compatibleEC2(opt);
            }
        }
        None => {}
    }
}

/// The member as an object, which is created if there is none
fn child<'a>(opt: &'a mut Object, key: &'static str) -> Option<&'a mut Object> {
    if !opt.at(key).truthy() {
        opt.set(key, Object::new());
    }
    opt.get_mut(key)?.object_mut()
}

fn compatibleEC2(opt: &mut Object) {
    let ec2Type = match opt.at("type").as_str() {
        Some("number") => Some("value"),
        Some("time") => Some("time"),
        _ => None,
    };

    // Compatible with ec2
    if let Some(ec2Type) = ec2Type {
        opt.set("axisType", ec2Type);
        opt.remove("type");
    }

    transferItem(opt);

    if opt.contains_key("controlPosition") {
        let controlPosition = opt.at("controlPosition").clone();
        if let Some(controlStyle) = child(opt, "controlStyle") {
            if !controlStyle.contains_key("position") {
                controlStyle.set("position", controlPosition);
            }
            if controlStyle.at("position").is("none") && !controlStyle.contains_key("show") {
                controlStyle.set("show", false);
                controlStyle.remove("position");
            }
        }
        opt.remove("controlPosition");
    }

    for dataItem in opt.get_mut("data").and_then(Value::array_mut).into_iter().flatten() {
        if let Some(dataItem) = dataItem.object_mut() {
            if !dataItem.contains_key("value") && dataItem.contains_key("name") {
                // In ec2, using name as value.
                dataItem.set("value", dataItem.at("name").clone());
            }
            transferItem(dataItem);
        }
    }
}

fn transferItem(opt: &mut Object) {
    let itemStyleEmphasis = child(opt, "itemStyle").and_then(|itemStyle| child(itemStyle, "emphasis"));
    let emphasisLabel = itemStyleEmphasis.map(|emphasis| emphasis.at("label").clone()).unwrap_or_default();
    let mut hasEmphasis = false;

    // Transfer label out
    // (As in upstream, the label is only used if there was one.)
    if let Some(label) = opt.get_mut("label").and_then(Value::object_mut) {
        hasEmphasis = label.contains_key("emphasis");

        let others = label.iter().filter(|(name, _)| !matches!(&***name, "normal" | "emphasis"));
        let others: Object = others.map(|(name, value)| (name.clone(), value.clone())).collect();
        if let Some(labelNormal) = child(label, "normal") {
            for (name, value) in others.iter() {
                if !labelNormal.contains_key(name) {
                    labelNormal.set(name.clone(), value.clone());
                }
            }
        }

        if emphasisLabel.truthy() && !hasEmphasis {
            label.set("emphasis", emphasisLabel.clone());
        }
    }

    if emphasisLabel.truthy() && !hasEmphasis {
        if let Some(emphasis) = child(opt, "itemStyle").and_then(|itemStyle| child(itemStyle, "emphasis")) {
            emphasis.remove("label");
        }
    }
}
