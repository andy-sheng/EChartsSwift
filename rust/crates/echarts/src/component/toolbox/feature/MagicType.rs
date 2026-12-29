// Ported from echarts/src/component/toolbox/feature/MagicType.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};

use crate::component::toolbox::featureManager::{ToolboxFeature, ToolboxFeatureHooks, ToolboxFeatureModel};
use crate::core::{registerAction, ActionInfo, Api};
use crate::model::{ComponentQuery, GlobalModel, SeriesModel};
use crate::util::model::SINGLE_REFERRING;

const INNER_STACK_KEYWORD: &str = "__ec_magicType_stack__";

const radioTypes: [&[&str]; 2] = [&["line", "bar"], &["stack"]];

pub struct MagicType;

impl ToolboxFeatureHooks for MagicType {
    fn getIcons(&self, model: &ToolboxFeatureModel) -> Option<Object> {
        let availableIcons = model.get("icon");
        let mut icons = Object::new();
        for type_ in model.get("type").as_array().unwrap_or(&[]) {
            let Value::Str(type_) = type_ else { continue };
            if availableIcons.get(type_).truthy() {
                icons.set(type_.clone(), availableIcons.get(type_).clone());
            }
        }
        Some(icons)
    }

    fn onclick(&self, this: &Rc<ToolboxFeature>, ecModel: &Rc<GlobalModel>, api: &Api, type_: &Str) {
        let Some(model) = this.model() else { return };
        let seriesIndex = model.get(["seriesIndex", &**type_]);
        // Not supported magicType
        if !["line", "bar", "stack"].contains(&&**type_) {
            return;
        }
        let mut newSeries: Vec<Value> = Vec::new();
        // `xAxis` or `yAxis`, and the options of the axes with this type
        let mut newAxes: Vec<(String, Vec<Value>)> = Vec::new();
        let mut generateNewSeriesTypes = |seriesModel: &Rc<SeriesModel>| {
            if let Some(mut newSeriesOpt) = seriesOptGenreator(type_, seriesModel, &model) {
                // PENDING If merge original option?
                if let Some(option) = seriesModel.option().as_object() {
                    newSeriesOpt.defaults(option);
                }
                newSeries.push(newSeriesOpt.into());
            }
            // Modify boundaryGap
            let coordSys = seriesModel.coordinateSystem().filter(|coordSys| coordSys.type_() == "cartesian2d");
            let Some(coordSys) = coordSys.filter(|_| *type_ == "line" || *type_ == "bar") else { return };
            let Some(categoryAxis) = coordSys.getAxesByScale("ordinal").into_iter().next() else { return };
            let axisType = format!("{}Axis", categoryAxis.dim);
            let axisModel = seriesModel.getReferringComponents(&axisType, SINGLE_REFERRING).models.into_iter().next();
            let Some(axisIndex) = axisModel.map(|axisModel| axisModel.componentIndex) else { return };

            let at = newAxes.iter().position(|(known, _)| *known == axisType).unwrap_or_else(|| {
                newAxes.push((axisType, Vec::new()));
                newAxes.len() - 1
            });
            let axes = &mut newAxes[at].1;
            if axes.len() <= axisIndex {
                axes.resize(axisIndex + 1, Value::Undefined);
            }
            axes[axisIndex] = obj! { boundaryGap: *type_ == "bar" }.into();
        };

        for radio in radioTypes {
            if radio.contains(&&**type_) {
                for item in radio {
                    model.setIconStatus(item, "normal");
                }
            }
        }

        model.setIconStatus(type_, "emphasis");

        let query = ComponentQuery { mainType: "series".into(), index: seriesIndex, ..ComponentQuery::default() };
        for seriesModel in ecModel.queryComponents(&query) {
            generateNewSeriesTypes(&seriesModel);
        }

        let mut newTitle = Value::Undefined;
        let mut currentType = type_.clone();
        // Change title of stack
        if *type_ == "stack" {
            // use titles in model instead of ecModel
            // as stack and tiled appears in pair, just flip them
            // no need of checking stack state
            let title = model.option().get("title").clone();
            let flipped = obj! { stack: title.get("tiled").clone(), tiled: title.get("stack").clone() };
            newTitle = Value::from(flipped).merge(&title, false);

            if !model.get(["iconStatus", &**type_]).is("emphasis") {
                currentType = "tiled".into();
            }
        }

        let mut newOption = obj! { series: newSeries };
        for (axisType, axes) in newAxes {
            newOption.set(axisType, axes);
        }

        api.dispatchAction(
            obj! {
                type: "changeMagicType",
                currentType: currentType,
                newOption: newOption,
                newTitle: newTitle,
                featureName: "magicType"
            }
            .into(),
        );
    }
}

impl MagicType {
    pub fn getDefaultOption(ecModel: &GlobalModel) -> Object {
        obj! {
            show: true,
            type: Vec::<Value>::new(),
            // Icon group
            icon: obj! {
                line: "M4.1,28.9h7.1l9.3-22l7.4,38l9.7-19.7l3,12.8h14.9M4.1,58h51.4",
                bar: "M6.7,22.9h10V48h-10V22.9zM24.9,13h10v35h-10V13zM43.2,2h10v46h-10V2zM3.1,58h53.7",
                stack: "M8.2,38.4l-8.4,4.1l30.6,15.3L60,42.5l-8.1-4.1l-21.5,11L8.2,38.4z M51.9,30l-8.1,4.2l-13.4,6.9l-13.9-6.9L8.2,30l-8.4,4.2l8.4,4.2l22.2,11l21.5-11l8.1-4.2L51.9,30z M51.9,21.7l-8.1,4.2L35.7,30l-5.3,2.8L24.9,30l-8.4-4.1l-8.3-4.2l-8.4,4.2L8.2,30l8.3,4.2l13.9,6.9l13.4-6.9l8.1-4.2l8.1-4.1L51.9,21.7zM30.4,2.2L-0.2,17.5l8.4,4.1l8.3,4.2l8.4,4.2l5.5,2.7l5.3-2.7l8.1-4.2l8.1-4.2l8.1-4.1L30.4,2.2z"
            },
            // `line`, `bar`, `stack`, `tiled`
            title: ecModel.getLocaleModel().get(["toolbox", "magicType", "title"]),
            option: Object::new(),
            seriesIndex: Object::new()
        }
    }
}

/// upstream: a function for each type
fn seriesOptGenreator(type_: &str, seriesModel: &SeriesModel, model: &ToolboxFeatureModel) -> Option<Object> {
    let seriesType = &*seriesModel.subType;
    // (What a series does not have is looked up in the option of the chart, which has the lists of the components.)
    let markerOption = |mainType: &str| {
        let ofChart = || seriesModel.ecModel().getComponentOptions(mainType);
        Some(seriesModel.get(mainType)).filter(|option| !option.is_nullish()).unwrap_or_else(ofChart)
    };
    let mut newSeriesOpt = match type_ {
        "line" | "bar" => {
            if seriesType != (if type_ == "line" { "bar" } else { "line" }) {
                return None;
            }
            obj! {
                id: seriesModel.id.clone(),
                type: Str::new(type_),
                // Preserve data related option
                data: seriesModel.get("data"),
                stack: seriesModel.get("stack"),
                markPoint: markerOption("markPoint"),
                markLine: markerOption("markLine")
            }
        }
        _ => {
            let isStack = seriesModel.get("stack").is(INNER_STACK_KEYWORD);
            if seriesType != "line" && seriesType != "bar" {
                return None;
            }
            model.setIconStatus("stack", if isStack { "normal" } else { "emphasis" });
            obj! {
                id: seriesModel.id.clone(),
                stack: if isStack { "" } else { INNER_STACK_KEYWORD }
            }
        }
    };
    if let Some(option) = model.get(["option", type_]).as_object() {
        newSeriesOpt.merge(option, true);
    }
    Some(newSeriesOpt)
}

// TODO: SELF REGISTERED.
pub fn installMagicType() {
    let action = ActionInfo::new("changeMagicType", |payload, ecModel, _api| {
        ecModel.mergeOption(payload.get("newOption").clone());
        None
    });
    registerAction(action.event("magicTypeChanged").update("prepareAndUpdate"));
}
