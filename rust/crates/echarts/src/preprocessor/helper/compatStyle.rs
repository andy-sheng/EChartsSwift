// Ported from echarts/src/preprocessor/helper/compatStyle.ts — keep in sync with upstream
//!
//! An option shares its parts with what the user holds, and a part is copied when it is changed. So everything here
//! looks first whether there is something to change: most options, and above all the data, are not in an old style.

use jsvalue::{Object, Value};

use crate::util::model::TEXT_STYLE_OPTIONS;

const POSSIBLE_STYLES: [&str; 7] =
    ["areaStyle", "lineStyle", "nodeStyle", "linkStyle", "chordStyle", "label", "labelLine"];

const EC3_STATUS_STYLES: [&str; 7] = [
    "itemStyle", "lineStyle", "areaStyle", "label", "labelLine", // treemap
    "upperLabel", // graph
    "edgeLabel",
];

/// Changes a member if it is there.
pub fn edit(opt: &mut Value, key: &str, change: impl FnOnce(&mut Value)) {
    if opt.get(key).truthy() {
        if let Some(member) = opt.object_mut().and_then(|opt| opt.get_mut(key)) {
            change(member);
        }
    }
}

/// `each(toArr(opt), …)`
pub fn eachItem(opt: &mut Value, mut change: impl FnMut(&mut Value)) {
    if opt.is_array() {
        opt.array_mut().into_iter().flatten().for_each(change);
    } else if opt.truthy() {
        change(opt);
    }
}

fn compatEC2ItemStyle(opt: &mut Value) {
    for styleName in POSSIBLE_STYLES {
        for state in ["normal", "emphasis"] {
            let stateItemStyleOpt = opt.get("itemStyle").get(state).get(styleName).clone();
            if !stateItemStyleOpt.truthy() {
                continue;
            }
            let Some(own) = opt.object_mut() else { return };
            let mut styleOpt = own.at(styleName).clone().or_falsy(Object::new());
            if let Some(styleOpt) = styleOpt.object_mut() {
                let merged = styleOpt.at(state).clone();
                styleOpt.set(state, if merged.truthy() { merged.merge(&stateItemStyleOpt, false) } else { stateItemStyleOpt });
            }
            own.set(styleName, styleOpt);
            edit(opt, "itemStyle", |itemStyle| {
                edit(itemStyle, state, |stateItemStyle| {
                    if let Some(stateItemStyle) = stateItemStyle.object_mut() {
                        stateItemStyle.set(styleName, Value::Null);
                    }
                });
            });
        }
    }
}

pub fn convertNormalEmphasis(opt: &mut Value, optType: &'static str, useExtend: bool) {
    let normalOpt = opt.get(optType).get("normal").clone();
    let emphasisOpt = opt.get(optType).get("emphasis").clone();
    if !normalOpt.truthy() && !emphasisOpt.truthy() {
        return;
    }
    let Some(opt) = opt.object_mut() else { return };

    if normalOpt.truthy() {
        // Timeline controlStyle has other properties besides normal and emphasis
        if useExtend {
            if let (Some(own), Some(normalOpt)) = (opt.get_mut(optType).and_then(Value::object_mut), normalOpt.as_object()) {
                own.set("normal", Value::Null);
                own.set("emphasis", Value::Null);
                own.defaults(normalOpt);
            }
        } else {
            opt.set(optType, normalOpt);
        }
    }
    if emphasisOpt.truthy() {
        let mut emphasis = opt.at("emphasis").clone().or_falsy(Object::new());
        if let Some(emphasis) = emphasis.object_mut() {
            // Also compat the case user mix the style and focus together in ec3 style
            // for example: { itemStyle: { normal: {}, emphasis: {focus, shadowBlur} } }
            for key in ["focus", "blurScope"] {
                if emphasisOpt.get(key).truthy() {
                    emphasis.set(key, emphasisOpt.get(key).clone());
                }
            }
            emphasis.set(optType, emphasisOpt);
        }
        opt.set("emphasis", emphasis);
    }
}

fn removeEC3NormalStatus(opt: &mut Value) {
    for optType in EC3_STATUS_STYLES {
        convertNormalEmphasis(opt, optType, false);
    }
}

fn compatTextStyle(opt: &mut Value, propName: &str) {
    // Check whether is not object (string\null\undefined ...)
    let Some(textStyle) = opt.get(propName).get("textStyle").as_object().cloned() else { return };
    edit(opt, propName, |labelOptSingle| {
        let Some(labelOptSingle) = labelOptSingle.object_mut() else { return };
        for textPropName in TEXT_STYLE_OPTIONS {
            if let Some(value) = textStyle.get(textPropName) {
                labelOptSingle.set(textPropName, value.clone());
            }
        }
    });
}

fn compatEC3CommonStyles(opt: &mut Value) {
    removeEC3NormalStatus(opt);
    compatTextStyle(opt, "label");
    edit(opt, "emphasis", |emphasis| compatTextStyle(emphasis, "label"));
}

/// Whether `compatEC3CommonStyles` or `also` would change it
fn needsEC3CommonStyles(opt: &Value) -> bool {
    opt.is_object()
        && (EC3_STATUS_STYLES.iter().any(|optType| {
            let style = opt.get(optType);
            style.get("normal").truthy() || style.get("emphasis").truthy() || style.get("textStyle").truthy()
        }) || opt.get("emphasis").get("label").get("textStyle").truthy())
}

/// `compatEC3CommonStyles` for each item of a list. A typed array has nothing to change.
fn compatDataList(data: &mut Value) {
    let needs = |item: &Value| {
        // (An item of a mark line can be a pair.)
        needsEC3CommonStyles(item) || item.as_array().is_some_and(|pair| pair.iter().take(2).any(needsEC3CommonStyles))
    };
    if !data.as_array().is_some_and(|items| items.iter().any(needs)) {
        return;
    }
    for item in data.array_mut().into_iter().flatten() {
        if needsEC3CommonStyles(item) {
            compatEC3CommonStyles(item);
        }
    }
}

fn processSeries(seriesOpt: &mut Value) {
    if !seriesOpt.is_object() {
        return;
    }

    compatEC2ItemStyle(seriesOpt);
    removeEC3NormalStatus(seriesOpt);

    // treemap: upperLabel, graph: edgeLabel
    let labels = ["label", "upperLabel", "edgeLabel"];
    labels.iter().for_each(|label| compatTextStyle(seriesOpt, label));
    if labels.iter().any(|label| seriesOpt.get("emphasis").get(label).get("textStyle").truthy()) {
        edit(seriesOpt, "emphasis", |emphasis| labels.iter().for_each(|label| compatTextStyle(emphasis, label)));
    }

    for marker in ["markPoint", "markLine"] {
        edit(seriesOpt, marker, |marker| {
            compatEC2ItemStyle(marker);
            compatEC3CommonStyles(marker);
        });
    }
    edit(seriesOpt, "markArea", compatEC3CommonStyles);

    // Break with ec3: if `setOption` again, there may be no `type` in option,
    // then the backward compat based on option type will not be performed.

    if seriesOpt.get("type").is("graph") {
        if !seriesOpt.get("data").truthy() {
            edit(seriesOpt, "nodes", compatDataList);
        }
        edit(seriesOpt, if seriesOpt.get("links").truthy() { "links" } else { "edges" }, compatDataList);
        edit(seriesOpt, "categories", |categories| eachItem(categories, removeEC3NormalStatus));
    }

    edit(seriesOpt, "data", compatDataList);

    // mark point data
    edit(seriesOpt, "markPoint", |markPoint| edit(markPoint, "data", compatDataList));
    // mark line data
    edit(seriesOpt, "markLine", |markLine| {
        edit(markLine, "data", |data| {
            compatDataList(data);
            eachItem(data, |item| {
                if item.is_array() {
                    item.array_mut().into_iter().flatten().take(2).for_each(compatEC3CommonStyles);
                }
            });
        });
    });

    // Series
    match seriesOpt.get("type").as_str() {
        Some("gauge") => ["axisLabel", "title", "detail"].iter().for_each(|label| compatTextStyle(seriesOpt, label)),
        Some("treemap") => {
            edit(seriesOpt, "breadcrumb", |breadcrumb| convertNormalEmphasis(breadcrumb, "itemStyle", false));
            edit(seriesOpt, "levels", |levels| eachItem(levels, removeEC3NormalStatus));
        }
        Some("tree") => edit(seriesOpt, "leaves", removeEC3NormalStatus),
        _ => {}
    }
    // sunburst starts from ec4, so it does not need to compat levels.
}

/// `each(toArr(option[key]), …)`
fn eachOf(option: &mut Object, key: &str, change: impl FnMut(&mut Value)) {
    if option.at(key).truthy() {
        if let Some(components) = option.get_mut(key) {
            eachItem(components, change);
        }
    }
}

pub fn globalCompatStyle(option: &mut Object, isTheme: bool) {
    eachOf(option, "series", processSeries);

    let axes = ["xAxis", "yAxis", "radiusAxis", "angleAxis", "singleAxis", "parallelAxis", "radar"];
    let themeAxes = ["valueAxis", "categoryAxis", "logAxis", "timeAxis"];
    for axisName in axes.iter().chain(themeAxes.iter().filter(|_| isTheme)) {
        eachOf(option, axisName, |axisOpt| {
            compatTextStyle(axisOpt, "axisLabel");
            edit(axisOpt, "axisPointer", |axisPointer| compatTextStyle(axisPointer, "label"));
        });
    }

    eachOf(option, "parallel", |parallelOpt| {
        edit(parallelOpt, "parallelAxisDefault", |parallelAxisDefault| {
            compatTextStyle(parallelAxisDefault, "axisLabel");
            edit(parallelAxisDefault, "axisPointer", |axisPointer| compatTextStyle(axisPointer, "label"));
        });
    });

    eachOf(option, "calendar", |calendarOpt| {
        convertNormalEmphasis(calendarOpt, "itemStyle", false);
        compatTextStyle(calendarOpt, "dayLabel");
        compatTextStyle(calendarOpt, "monthLabel");
        compatTextStyle(calendarOpt, "yearLabel");
    });

    // radar.name.textStyle
    eachOf(option, "radar", |radarOpt| {
        compatTextStyle(radarOpt, "name");
        let Some(radarOpt) = radarOpt.object_mut() else { return };
        // Use axisName instead of name because component has name property
        if radarOpt.at("name").truthy() && radarOpt.at("axisName").is_nullish() {
            let name = radarOpt.remove("name").unwrap_or_default();
            radarOpt.set("axisName", name);
        }
        if !radarOpt.at("nameGap").is_nullish() && radarOpt.at("axisNameGap").is_nullish() {
            let nameGap = radarOpt.remove("nameGap").unwrap_or_default();
            radarOpt.set("axisNameGap", nameGap);
        }
    });

    eachOf(option, "geo", |geoOpt| {
        if geoOpt.is_object() {
            compatEC3CommonStyles(geoOpt);
            edit(geoOpt, "regions", |regions| eachItem(regions, compatEC3CommonStyles));
        }
    });

    eachOf(option, "timeline", |timelineOpt| {
        compatEC3CommonStyles(timelineOpt);
        convertNormalEmphasis(timelineOpt, "label", false);
        convertNormalEmphasis(timelineOpt, "itemStyle", false);
        convertNormalEmphasis(timelineOpt, "controlStyle", true);

        edit(timelineOpt, "data", |data| {
            for item in data.array_mut().into_iter().flatten() {
                convertNormalEmphasis(item, "label", false);
                convertNormalEmphasis(item, "itemStyle", false);
            }
        });
    });

    eachOf(option, "toolbox", |toolboxOpt| {
        convertNormalEmphasis(toolboxOpt, "iconStyle", false);
        edit(toolboxOpt, "feature", |features| {
            for featureOpt in features.object_mut().into_iter().flat_map(Object::values_mut) {
                convertNormalEmphasis(featureOpt, "iconStyle", false);
            }
        });
    });

    // (upstream looks at the first one of a list.)
    let toObj = |option: &mut Object, key: &str, change: &mut dyn FnMut(&mut Value)| {
        if option.at(key).truthy() {
            match option.get_mut(key) {
                Some(list) if list.is_array() => list.array_mut().into_iter().flatten().take(1).for_each(change),
                Some(single) => change(single),
                None => {}
            }
        }
    };
    toObj(option, "axisPointer", &mut |axisPointer| compatTextStyle(axisPointer, "label"));
    toObj(option, "tooltip", &mut |tooltip| {
        edit(tooltip, "axisPointer", |axisPointer| compatTextStyle(axisPointer, "label"));
    });
}
