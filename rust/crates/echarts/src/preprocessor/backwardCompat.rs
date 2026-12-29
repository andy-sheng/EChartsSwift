// Ported from echarts/src/preprocessor/backwardCompat.ts — keep in sync with upstream
//! Compatitable with 2.0

use jsvalue::{Object, Value};

use super::helper::compatStyle::{edit, eachItem, globalCompatStyle};
use crate::util::model::normalizeToArray;

const LAYOUT_PROPERTIES: [[&str; 2]; 4] = [["x", "left"], ["y", "top"], ["x2", "right"], ["y2", "bottom"]];

const COMPATITABLE_COMPONENTS: [&str; 9] =
    ["grid", "geo", "parallel", "legend", "toolbox", "title", "visualMap", "dataZoom", "timeline"];

const BAR_ITEM_STYLE_MAP: [[&str; 2]; 3] = [
    ["borderRadius", "barBorderRadius"],
    ["borderColor", "barBorderColor"],
    ["borderWidth", "barBorderWidth"],
];

fn compatLayoutProperties(option: &mut Value) {
    let needs = |option: &Object| {
        LAYOUT_PROPERTIES.iter().any(|[old, new]| option.contains_key(old) && !option.contains_key(new))
    };
    if !option.as_object().is_some_and(needs) {
        return;
    }
    let Some(option) = option.object_mut() else { return };
    for [old, new] in LAYOUT_PROPERTIES {
        if !option.contains_key(new) {
            if let Some(value) = option.get(old).cloned() {
                option.set(new, value);
            }
        }
    }
}

fn hasBarItemStyle(option: &Value) -> bool {
    let itemStyle = option.get("itemStyle");
    BAR_ITEM_STYLE_MAP.iter().any(|[_, oldName]| !itemStyle.get(oldName).is_nullish())
}

fn compatBarItemStyle(option: &mut Value) {
    if !hasBarItemStyle(option) {
        return;
    }
    edit(option, "itemStyle", |itemStyle| {
        let Some(itemStyle) = itemStyle.object_mut() else { return };
        for [newName, oldName] in BAR_ITEM_STYLE_MAP {
            if !itemStyle.at(oldName).is_nullish() {
                itemStyle.set(newName, itemStyle.at(oldName).clone());
            }
        }
    });
}

fn needsPieLabel(option: &Value) -> bool {
    option.get("alignTo").is("edge") && !option.get("margin").is_nullish() && option.get("edgeDistance").is_nullish()
}

fn compatPieLabel(option: &mut Value) {
    if needsPieLabel(option) {
        if let Some(option) = option.object_mut() {
            option.set("edgeDistance", option.at("margin").clone());
        }
    }
}

fn compatSunburstState(option: &mut Value) {
    if option.get("downplay").truthy() && !option.get("blur").truthy() {
        if let Some(option) = option.object_mut() {
            option.set("blur", option.at("downplay").clone());
        }
    }
}

/// `seriesOpt.emphasis = seriesOpt.emphasis || {}`, and a member of it if it is missing
fn emphasisDefault(option: &mut Value, key: &'static str, value: Value) {
    let Some(option) = option.object_mut() else { return };
    let mut emphasis = option.at("emphasis").clone().or_falsy(Object::new());
    if let Some(emphasis) = emphasis.object_mut() {
        if emphasis.at(key).is_nullish() {
            emphasis.set(key, value);
        }
    }
    option.set("emphasis", emphasis);
}

fn compatGraphFocus(option: &mut Value) {
    if !option.get("focusNodeAdjacency").is_nullish() {
        emphasisDefault(option, "focus", "adjacency".into());
    }
}

fn traverseTree(data: &mut Value, cb: fn(&mut Value)) {
    for item in data.array_mut().into_iter().flatten() {
        cb(item);
        edit(item, "children", |children| traverseTree(children, cb));
    }
}

/// The items of the data, if one of them needs the change
fn eachDataItem(seriesOpt: &mut Value, needs: impl Fn(&Value) -> bool, change: impl FnMut(&mut Value)) {
    if seriesOpt.get("data").as_array().is_some_and(|data| data.iter().any(needs)) {
        edit(seriesOpt, "data", |data| data.array_mut().into_iter().flatten().for_each(change));
    }
}

fn compatSeries(seriesOpt: &mut Value) {
    if !seriesOpt.is_object() {
        return;
    }
    let copy = |seriesOpt: &mut Value, from: &str, to: &'static str| {
        let value = seriesOpt.get(from).clone();
        if let (false, Some(seriesOpt)) = (value.is_nullish(), seriesOpt.object_mut()) {
            seriesOpt.set(to, value);
        }
    };

    let seriesType = seriesOpt.get("type").as_str().unwrap_or("").to_owned();
    match &*seriesType {
        "line" => copy(seriesOpt, "clipOverflow", "clip"),
        "pie" | "gauge" => {
            copy(seriesOpt, "clockWise", "clockwise");
            edit(seriesOpt, "label", compatPieLabel);
            eachDataItem(seriesOpt, needsPieLabel, compatPieLabel);

            // (upstream has an assignment for a comparison here: `emphasis.scaleSize = null`.)
            if !seriesOpt.get("hoverOffset").is_nullish() {
                emphasisDefault(seriesOpt, "scaleSize", Value::Null);
                edit(seriesOpt, "emphasis", |emphasis| {
                    if let Some(emphasis) = emphasis.object_mut() {
                        emphasis.set("scaleSize", Value::Null);
                    }
                });
            }
        }
        "bar" => {
            compatBarItemStyle(seriesOpt);
            edit(seriesOpt, "backgroundStyle", compatBarItemStyle);
            edit(seriesOpt, "emphasis", compatBarItemStyle);
            eachDataItem(
                seriesOpt,
                |item| hasBarItemStyle(item) || hasBarItemStyle(item.get("emphasis")),
                |item| {
                    compatBarItemStyle(item);
                    edit(item, "emphasis", compatBarItemStyle);
                },
            );
        }
        "sunburst" => {
            let highlightPolicy = seriesOpt.get("highlightPolicy").clone();
            if highlightPolicy.truthy() && !seriesOpt.get("emphasis").get("focus").truthy() {
                emphasisDefault(seriesOpt, "focus", highlightPolicy);
            }

            compatSunburstState(seriesOpt);

            edit(seriesOpt, "data", |data| traverseTree(data, compatSunburstState));
        }
        "graph" | "sankey" => {
            compatGraphFocus(seriesOpt);
            // TODO nodes, edges?
        }
        "map" => {
            if !seriesOpt.get("map").truthy() {
                copy(seriesOpt, "mapType", "map");
            }
            let mapLocation = seriesOpt.get("mapLocation").clone();
            if let (Some(seriesOpt), Some(mapLocation)) = (seriesOpt.object_mut(), mapLocation.as_object()) {
                seriesOpt.defaults(mapLocation);
            }
        }
        _ => {}
    }

    let hoverAnimation = seriesOpt.get("hoverAnimation").clone();
    if !hoverAnimation.is_nullish() {
        emphasisDefault(seriesOpt, "scale", hoverAnimation);
    }

    compatLayoutProperties(seriesOpt);
}

pub fn globalBackwardCompat(option: &mut Object, isTheme: bool) {
    globalCompatStyle(option, isTheme);

    // Make sure series array for model initialization.
    let mut series = normalizeToArray(option.at("series"));
    series.iter_mut().for_each(compatSeries);
    option.set("series", series);

    // dataRange has changed to visualMap
    if option.at("dataRange").truthy() {
        option.set("visualMap", option.at("dataRange").clone());
    }

    for componentName in COMPATITABLE_COMPONENTS {
        if option.at(componentName).truthy() {
            if let Some(options) = option.get_mut(componentName) {
                eachItem(options, compatLayoutProperties);
            }
        }
    }
}
