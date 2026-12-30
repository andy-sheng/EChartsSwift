// Ported from echarts/src/coord/radar/RadarModel.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Value};

use crate::model::{ComponentHooks, ComponentModel};

pub const COORD_SYS_TYPE_RADAR: &str = "radar";
pub const COMPONENT_TYPE_RADAR: &str = COORD_SYS_TYPE_RADAR;
pub const SERIES_TYPE_RADAR: &str = COORD_SYS_TYPE_RADAR;

pub const RADAR_DEFAULT_SPLIT_NUMBER: f64 = 5.0;

#[derive(Default)]
struct RadarModelProps {
    _indicatorModels: RefCell<Vec<Rc<ComponentModel>>>,
}

pub struct RadarModelHooks;

impl ComponentHooks for RadarModelHooks {
    fn optionUpdated(&self, this: &Rc<ComponentModel>, _newCptOption: Option<&Value>, _isInit: bool) {
        let boundaryGap = this.get("boundaryGap");
        let splitNumber = this.get("splitNumber");
        let clockwise = this.get("clockwise");
        let scale = this.get("scale");
        let axisLine = this.get("axisLine");
        let axisTick = this.get("axisTick");
        // let axisType = this.get('axisType');
        let axisLabel = this.get("axisLabel");
        let nameTextStyle = this.get("axisName");
        let showName = this.get(["axisName", "show"]);
        let nameFormatter = this.get(["axisName", "formatter"]);
        let nameGap = this.get("axisNameGap");
        let triggerEvent = this.get("triggerEvent");

        // It also changes the option, as upstream does.
        let mut indicatorOpts = this.get("indicator");
        for indicatorOpt in indicatorOpts.array_mut().into_iter().flatten().filter_map(Value::object_mut) {
            // PENDING
            let [min, max] = ["min", "max"].map(|key| indicatorOpt.at(key).clone());
            if !max.is_nullish() && max.to_number() > 0.0 && !min.truthy() {
                indicatorOpt.set("min", 0.0);
            } else if !min.is_nullish() && min.to_number() < 0.0 && !max.truthy() {
                indicatorOpt.set("max", 0.0);
            }
        }
        this.updateOption(|option| option.set("indicator", indicatorOpts.clone()));

        let toModel = |indicatorOpt: &Value| {
            let mut iNameTextStyle = nameTextStyle.clone();
            let color = indicatorOpt.get("color");
            if !color.is_nullish() {
                let mut own = obj! {
                    color: color.clone()
                };
                own.defaults(&nameTextStyle.as_object().cloned().unwrap_or_default());
                iNameTextStyle = own.into();
            }
            // Use same configuration
            let mut innerIndicatorOpt = indicatorOpt.as_object().cloned().unwrap_or_default();
            innerIndicatorOpt.merge(
                &obj! {
                    boundaryGap: boundaryGap.clone(),
                    splitNumber: splitNumber.clone(),
                    clockwise: clockwise.clone(),
                    scale: scale.clone(),
                    axisLine: axisLine.clone(),
                    axisTick: axisTick.clone(),
                    // axisType: axisType,
                    axisLabel: axisLabel.clone(),
                    // Compatible with 2 and use text
                    name: indicatorOpt.get("text").clone(),
                    showName: showName.clone(),
                    nameLocation: "end",
                    nameGap: nameGap.clone(),
                    // min: 0,
                    nameTextStyle: iNameTextStyle,
                    triggerEvent: triggerEvent.clone()
                },
                false,
            );
            if let Some(nameFormatter) = nameFormatter.as_str() {
                let indName = innerIndicatorOpt.at("name");
                let indName = if indName.is_nullish() { String::new() } else { indName.to_js_string() };
                innerIndicatorOpt.set("name", nameFormatter.replacen("{value}", &indName, 1));
            } else if let Some(nameFormatter) = nameFormatter.as_func() {
                let name = innerIndicatorOpt.at("name").clone();
                innerIndicatorOpt.set("name", (nameFormatter.0)(&[name, innerIndicatorOpt.clone().into()]));
            }

            // For triggerEvent.
            // FIXME: construct an AxisBaseModel directly, rather than mixin.
            ComponentModel::newWithoutClass("radar", "ec_radar", innerIndicatorOpt.into(), this)
        };
        let indicatorModels = indicatorOpts.as_array().unwrap_or(&[]).iter().map(toModel).collect();

        this.inner::<RadarModelProps>()._indicatorModels.replace(indicatorModels);
    }
}

pub fn getIndicatorModels(this: &ComponentModel) -> Vec<Rc<ComponentModel>> {
    this.inner::<RadarModelProps>()._indicatorModels.borrow().clone()
}
