// Ported from echarts/src/component/legend/LegendModel.ts — keep in sync with upstream
//! The model is a `ComponentModel` like every other. The methods of `LegendModel` are functions that get it.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};

use crate::model::{ComponentHooks, ComponentModel, GlobalModel, Model};
use crate::util::layout::LayoutOrient;
use crate::util::model::isNameSpecified;

#[derive(Default)]
struct LegendState {
    _data: RefCell<Rc<Vec<Model>>>,
    _availableNames: RefCell<Vec<Str>>,
}

pub struct LegendModelHooks;

fn getDefaultSelectorOptions(ecModel: &GlobalModel, type_: &str) -> Object {
    match type_ {
        "all" => obj! { type: "all", title: ecModel.getLocaleModel().get(["legend", "selector", "all"]) },
        "inverse" => {
            obj! { type: "inverse", title: ecModel.getLocaleModel().get(["legend", "selector", "inverse"]) }
        }
        _ => Object::new(),
    }
}

impl ComponentHooks for LegendModelHooks {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.hooks.mergeDefaultAndTheme(this, ecModel);

        this.updateOption(|option| {
            if !option.at("selected").truthy() {
                option.set("selected", Object::new());
            }
            _updateSelector(option, ecModel);
        });
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, option: &Value, ecModel: &Rc<GlobalModel>) {
        this.superMergeOption(option, ecModel);
        // upstream calls `_updateSelector` with the new option here. That does not change the option of the model,
        // which has been merged already.
    }

    fn optionUpdated(&self, this: &Rc<ComponentModel>, _newCptOption: Option<&Value>, _isInit: bool) {
        _updateData(this, &this.ecModel());

        let legendData = getData(this);

        // If selectedMode is single, try to select one
        if !legendData.is_empty() && this.get("selectedMode").is("single") {
            // If has any selected in option.selected
            let selected = legendData.iter().map(|item| item.get("name")).find(|name| isSelected(this, name));
            // Force to unselect others
            // Try select the first if selectedMode is single
            select(this, &selected.unwrap_or_else(|| legendData[0].get("name")));
        }
    }
}

fn _updateSelector(option: &mut Object, ecModel: &GlobalModel) {
    if option.at("selector") == &Value::Bool(true) {
        option.set("selector", vec![Value::from("all"), Value::from("inverse")]);
    }
    if let Some(selector) = option.get_mut("selector").and_then(Value::array_mut) {
        for item in selector {
            let mut newItem = match item {
                Value::Object(item) => (**item).clone(),
                _ => obj! { type: item.clone() },
            };
            let type_ = newItem.at("type").to_js_string();
            newItem.merge(&getDefaultSelectorOptions(ecModel, &type_), false);
            *item = newItem.into();
        }
    }
}

fn _updateData(this: &Rc<ComponentModel>, ecModel: &GlobalModel) {
    let mut potentialData: Vec<Str> = Vec::new();
    let mut availableNames: Vec<Str> = Vec::new();

    ecModel.eachRawSeries(|seriesModel, _| {
        availableNames.push(seriesModel.name());
        let mut isPotential = false;

        let provider = seriesModel.series.legendVisualProvider.borrow().clone();
        if let Some(provider) = provider {
            let names = provider.getAllNames();

            if !ecModel.isSeriesFiltered(seriesModel) {
                availableNames.extend(names.iter().cloned());
            }

            if !names.is_empty() {
                potentialData.extend(names);
            } else {
                isPotential = true;
            }
        } else {
            isPotential = true;
        }

        if isPotential && isNameSpecified(&seriesModel.name()) {
            potentialData.push(seriesModel.name());
        }
    });

    let state = this.inner::<LegendState>();
    *state._availableNames.borrow_mut() = availableNames;

    // If legend.data is not specified in option, use availableNames as data,
    // which is convenient for user preparing option.
    let rawData = this.get("data");
    let rawData = match rawData.as_array() {
        Some(rawData) => rawData.to_vec(),
        None => potentialData.into_iter().map(Value::from).collect(),
    };

    let mut legendNameMap = HashSet::new();
    let legendData = rawData.into_iter().filter_map(|dataItem| {
        // Can be string or number
        let dataItem = match dataItem {
            Value::Str(_) | Value::Num(_) => obj! { name: dataItem }.into(),
            _ => dataItem,
        };
        // remove legend name duplicate
        legendNameMap.insert(dataItem.get("name").to_js_string()).then(|| Model::child(dataItem, this))
    });
    *state._data.borrow_mut() = Rc::new(legendData.collect());
}

pub fn getData(this: &ComponentModel) -> Rc<Vec<Model>> {
    this.inner::<LegendState>()._data.borrow().clone()
}

fn updateSelected<R>(this: &ComponentModel, change: impl FnOnce(&mut Object) -> R) -> R {
    this.updateOption(|option| {
        if option.at("selected").as_object().is_none() {
            option.set("selected", Object::new());
        }
        change(option.get_mut("selected").and_then(Value::object_mut).expect("it is an object"))
    })
}

pub fn select(this: &ComponentModel, name: &Value) {
    let isSingle = this.get("selectedMode").is("single");
    let data = getData(this);
    updateSelected(this, |selected| {
        if isSingle {
            for dataItem in data.iter() {
                selected.set(dataItem.get("name").to_js_string(), false);
            }
        }
        selected.set(name.to_js_string(), true);
    });
}

pub fn unSelect(this: &ComponentModel, name: &Value) {
    if !this.get("selectedMode").is("single") {
        updateSelected(this, |selected| selected.set(name.to_js_string(), false));
    }
}

pub fn toggleSelected(this: &ComponentModel, name: &Value) {
    // Default is true
    let isSelected = updateSelected(this, |selected| selected.get(&name.to_js_string()).is_none_or(Value::truthy));
    if isSelected {
        unSelect(this, name);
    } else {
        select(this, name);
    }
}

pub fn allSelect(this: &ComponentModel) {
    let data = getData(this);
    updateSelected(this, |selected| {
        for dataItem in data.iter() {
            selected.set(dataItem.getIgnoreParent("name").to_js_string(), true);
        }
    });
}

pub fn inverseSelect(this: &ComponentModel) {
    let data = getData(this);
    updateSelected(this, |selected| {
        for dataItem in data.iter() {
            let name = dataItem.getIgnoreParent("name").to_js_string();
            // Initially, default value is true
            let isSelected = selected.get(&name).is_none_or(Value::truthy);
            selected.set(name, !isSelected);
        }
    });
}

pub fn isSelected(this: &ComponentModel, name: &Value) -> bool {
    let isUnselected =
        this.option().get("selected").as_object().and_then(|s| Some(!s.get(&name.to_js_string())?.truthy()));
    !isUnselected.unwrap_or(false)
        && this.inner::<LegendState>()._availableNames.borrow().iter().any(|available| name.is(available))
}

pub fn getOrient(this: &ComponentModel) -> LayoutOrient {
    LayoutOrient::parse(&this.get("orient"))
}
