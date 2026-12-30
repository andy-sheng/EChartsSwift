// Ported from echarts/src/coord/geo/GeoModel.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};

use super::geoCreator::getFilledRegions;
use super::{geoOf, geoSourceManager, GeoResourceType};
use crate::coord::View;
use crate::model::{ComponentHooks, ComponentModel, GlobalModel, Model};
use crate::util::model::defaultEmphasis;
use crate::visual::tokens;

/// The members that upstream has on the model instance.
#[derive(Default)]
struct GeoModelState {
    _optionModelMap: RefCell<HashMap<Str, Model>>,
}

pub struct GeoModelHooks;

impl ComponentHooks for GeoModelHooks {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.superInit(ecModel);

        let map = this.option().get("map").to_js_string();
        let source = geoSourceManager::getGeoResource(&map);
        this.updateOption(|option| {
            if source.is_some_and(|source| source.type_() == GeoResourceType::GeoJSON) {
                let color = option.at("defaultItemStyleColor").clone().or_falsy(tokens::color::backgroundTint);
                if !option.at("itemStyle").truthy() {
                    option.set("itemStyle", Object::new());
                }
                if let Some(itemStyle) = option.get_mut("itemStyle").and_then(Value::object_mut) {
                    if !itemStyle.contains_key("color") {
                        itemStyle.set("color", color);
                    }
                }
            }

            // Default label emphasis `show`
            defaultEmphasis(option, "label", &["show"]);
        });
    }

    fn optionUpdated(&self, this: &Rc<ComponentModel>, _newCptOption: Option<&Value>, _isInit: bool) {
        let regions = {
            let option = this.option();
            let map = option.get("map").to_js_string();
            getFilledRegions(option.get("regions"), &map, option.get("nameMap"), option.get("nameProperty"))
        };

        let mut selectedMap = Object::new();
        let mut optionModelMap = HashMap::new();
        for regionOpt in &regions {
            let regionName = regionOpt.get("name");
            if regionName.truthy() {
                let regionName = Str::new(&regionName.to_js_string());
                optionModelMap.insert(regionName.clone(), Model::child(regionOpt.clone(), this));
                if regionOpt.get("selected").truthy() {
                    selectedMap.set(regionName, true);
                }
            }
        }
        this.inner::<GeoModelState>()._optionModelMap.replace(optionModelMap);

        this.updateOption(|option| {
            option.set("regions", regions);
            if !option.at("selectedMap").truthy() {
                option.set("selectedMap", selectedMap);
            }
        });
    }

    fn __ownRoamView(&self, this: &Rc<ComponentModel>) -> Option<Rc<View>> {
        Some(geoOf(this)?.view.clone())
    }
}

/// Get model of region.
///
/// upstream: `GeoModel['getRegionModel']`
pub fn getRegionModel(this: &ComponentModel, name: &str) -> Model {
    let known = this.inner::<GeoModelState>()._optionModelMap.borrow().get(name).cloned();
    known.unwrap_or_else(|| Model::child(Value::Null, this))
}

/// Format label
///
/// upstream: `GeoModel['getFormattedLabel']`
///
/// @param name Region name
pub fn getFormattedLabel(this: &ComponentModel, name: &str, status: &str) -> Value {
    let regionModel = getRegionModel(this, name);
    let formatter = if status == "normal" {
        regionModel.get(["label", "formatter"])
    } else {
        regionModel.get(["emphasis", "label", "formatter"])
    };
    match &formatter {
        Value::Func(formatter) => (formatter.0)(&[obj! { name: Value::str(name), status: Value::str(status) }.into()]),
        Value::Str(formatter) => formatter.replacen("{a}", name, 1).into(),
        _ => Value::Undefined,
    }
}

// PENGING If selectedMode is null ?
/// upstream: `GeoModel['select']`
pub fn select(this: &ComponentModel, name: &str) {
    this.updateOption(|option| {
        let selectedMode = option.at("selectedMode");
        if !selectedMode.truthy() {
            return;
        }
        if !selectedMode.is("multiple") || !option.at("selectedMap").truthy() {
            option.set("selectedMap", Object::new());
        }

        if let Some(selectedMap) = option.get_mut("selectedMap").and_then(Value::object_mut) {
            selectedMap.set(Str::new(name), true);
        }
    });
}

/// upstream: `GeoModel['unSelect']`
pub fn unSelect(this: &ComponentModel, name: &str) {
    this.updateOption(|option| {
        if let Some(selectedMap) = option.get_mut("selectedMap").and_then(Value::object_mut) {
            selectedMap.set(Str::new(name), false);
        }
    });
}

/// upstream: `GeoModel['toggleSelected']`
pub fn toggleSelected(this: &ComponentModel, name: &str) {
    if isSelected(this, name) {
        unSelect(this, name);
    } else {
        select(this, name);
    }
}

/// upstream: `GeoModel['isSelected']`
pub fn isSelected(this: &ComponentModel, name: &str) -> bool {
    this.option().get("selectedMap").get(name).truthy()
}
