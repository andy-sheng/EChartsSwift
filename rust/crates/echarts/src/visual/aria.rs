// Ported from echarts/src/visual/aria.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath;

use crate::core::{Api, StageHandler};
use crate::model::mixin::{getDecalFromPalette, PaletteScope};
use crate::model::{GlobalModel, Model};

fn defaultOption(labelLocale: &Value) -> Object {
    let mut label = obj! { enabled: true };
    if let Some(labelLocale) = labelLocale.as_object() {
        label.merge(labelLocale, false);
    }
    obj! { label: label, decal: obj! { show: false } }
}

#[derive(Default)]
struct InnerSeries {
    scope: RefCell<Rc<PaletteScope>>,
}

#[derive(Default)]
struct InnerGlobal {
    scope: PaletteScope,
}

pub fn ariaVisualStageHandler() -> StageHandler {
    StageHandler::overall(ariaVisual)
}

fn ariaVisual(ecModel: &Rc<GlobalModel>, api: &Api, _: &Value) {
    // See "area enabled" detection code in `GlobalModel.ts`.
    if !ecModel.get(["aria", "enabled"]).truthy() {
        return;
    }

    let labelLocale = ecModel.getLocaleModel().get("aria");
    ecModel.updateOption(|option| {
        if let Some(aria) = option.get_mut("aria").and_then(Value::object_mut) {
            aria.merge(&defaultOption(&labelLocale), false);
            // upstream: at the beginning of `setLabel`
            if let (Some(label), Some(locale)) = (aria.get_mut("label").and_then(Value::object_mut), labelLocale.as_object()) {
                label.defaults(locale);
            }
        }
    });
    let ariaModel = ecModel.getModel("aria");

    setDecal(ecModel, &ariaModel);
    setLabel(ecModel, api, &ariaModel);
}

fn setDecal(ecModel: &Rc<GlobalModel>, ariaModel: &Model) {
    let decalPaletteScope = &ecModel.inner::<InnerGlobal>().scope;

    let useDecal = ariaModel.get(["decal", "show"]);
    if !useDecal.truthy() {
        return;
    }

    // Each type of series use one scope.
    // Pie and funnel are using different scopes.
    let mut paletteScopeGroupByType: HashMap<String, Rc<PaletteScope>> = HashMap::new();
    ecModel.eachSeries(|seriesModel, _| {
        if !seriesModel.isColorBySeries() {
            let scope = paletteScopeGroupByType.entry(seriesModel.type_().to_string()).or_default();
            seriesModel.inner::<InnerSeries>().scope.replace(scope.clone());
        }
    });

    ecModel.eachSeries(|seriesModel, _| {
        // Let series define how to use decal palette on data
        if seriesModel.hooks.enableAriaDecal(seriesModel) {
            return;
        }

        let data = seriesModel.getData();

        if !seriesModel.isColorBySeries() {
            let dataAll = seriesModel.getRawData();
            let decalScope = seriesModel.inner::<InnerSeries>().scope.borrow().clone();

            let idxMap: HashMap<usize, usize> = (0..data.count()).map(|idx| (data.getRawIndex(idx), idx)).collect();

            let dataCount = dataAll.count();
            for rawIdx in 0..dataCount {
                let name = dataAll.getName(rawIdx);
                let name = if name.is_empty() { rawIdx.to_string() } else { name.to_string() };
                let paletteDecal = getDecalFromPalette(ecModel, &name, &decalScope, Some(dataCount));
                // (The items that have been filtered only take their decals from the palette.)
                if let Some(idx) = idxMap.get(&rawIdx) {
                    let specifiedDecal = data.getItemVisual(*idx, "decal");
                    data.setItemVisual(*idx, "decal", mergeDecal(&specifiedDecal, paletteDecal));
                }
            }
        } else {
            let seriesCount = ecModel.getSeriesCount();
            let paletteDecal = getDecalFromPalette(ecModel, &seriesModel.name(), decalPaletteScope, Some(seriesCount));
            let specifiedDecal = data.getVisual("decal");
            data.setVisual("decal", mergeDecal(&specifiedDecal, paletteDecal));
        }
    });
}

fn mergeDecal(specifiedDecal: &Value, paletteDecal: Value) -> Value {
    // Merge decal from palette to decal from itemStyle.
    // User do not need to specify all of the decal props.
    match specifiedDecal.as_object() {
        Some(specifiedDecal) => {
            let mut resultDecal = paletteDecal.as_object().cloned().unwrap_or_default();
            resultDecal.extend(specifiedDecal);
            resultDecal.into()
        }
        None => paletteDecal,
    }
}

fn setLabel(ecModel: &Rc<GlobalModel>, api: &Api, ariaModel: &Model) {
    let zr = api.getZr();
    let setAttribute = |name: &'static str, value: Value| zr.attributes.borrow_mut().set(name, value);

    let labelModel = ariaModel.getModel("label");

    if !labelModel.get("enabled").truthy() {
        return;
    }

    setAttribute("role", "img".into());

    let description = labelModel.get("description");
    if description.truthy() {
        setAttribute("aria-label", description);
        return;
    }

    let seriesCnt = ecModel.getSeriesCount();
    let maxDataCnt = labelModel.get(["data", "maxCount"]).or_falsy(10).to_number();
    let maxSeriesCnt = labelModel.get(["series", "maxCount"]).or_falsy(10).to_number();
    let displaySeriesCnt = jsMath::min(seriesCnt as f64, maxSeriesCnt);

    if seriesCnt < 1 {
        // No series, no aria label
        return;
    }

    let title = getTitle(ecModel);
    let mut ariaLabel = if title.truthy() {
        let withTitle = labelModel.get(["general", "withTitle"]);
        replace(&withTitle, &[("title", title)])
    } else {
        labelModel.get(["general", "withoutTitle"]).to_js_string()
    };

    let count = if seriesCnt > 1 { "multiple" } else { "single" };
    let mut seriesLabels = Vec::new();
    let prefix = labelModel.get(["series", count, "prefix"]);
    ariaLabel += &replace(&prefix, &[("seriesCount", seriesCnt.into())]);

    ecModel.eachSeries(|seriesModel, idx| {
        if idx as f64 >= displaySeriesCnt {
            return;
        }
        let seriesName = seriesModel.get("name");
        let withName = if seriesName.truthy() { "withName" } else { "withoutName" };
        let mut seriesLabel = replace(
            &labelModel.get(["series", count, withName]),
            &[
                ("seriesId", seriesModel.seriesIndex().into()),
                ("seriesName", seriesName),
                ("seriesType", getSeriesTypeName(ecModel, &seriesModel.subType)),
            ],
        );

        let data = seriesModel.getData();
        if data.count() as f64 > maxDataCnt {
            // Show part of data
            let partialLabel = labelModel.get(["data", "partialData"]);
            seriesLabel += &replace(&partialLabel, &[("displayCnt", maxDataCnt.into())]);
        } else {
            seriesLabel += &labelModel.get(["data", "allData"]).to_js_string();
        }

        let middleSeparator = labelModel.get(["data", "separator", "middle"]);
        let endSeparator = labelModel.get(["data", "separator", "end"]);
        let excludeDimensionId = labelModel.get(["data", "excludeDimensionId"]);
        let isExcluded = |id: usize| {
            excludeDimensionId.as_array().is_some_and(|ids| ids.iter().any(|excluded| excluded.as_f64() == Some(id as f64)))
        };
        let mut dataLabels = Vec::new();
        for i in (0..data.count()).take_while(|i| (*i as f64) < maxDataCnt) {
            let name = data.getName(i);
            let values = data.getAllValues(i).into_iter().enumerate().filter(|(j, _)| !isExcluded(*j));
            let value = values.map(|(_, value)| if value.is_nullish() { String::new() } else { value.to_js_string() });
            let dataLabel = labelModel.get(["data", if name.is_empty() { "withoutName" } else { "withName" }]);
            let value = join(&value.collect::<Vec<_>>(), &middleSeparator);
            dataLabels.push(replace(&dataLabel, &[("name", name.into()), ("value", value.into())]));
        }
        seriesLabel += &join(&dataLabels, &middleSeparator);
        seriesLabel += &endSeparator.to_js_string();

        seriesLabels.push(seriesLabel);
    });

    let separatorModel = labelModel.getModel(["series", "multiple", "separator"]);
    let middleSeparator = separatorModel.get("middle");
    let endSeparator = separatorModel.get("end");
    ariaLabel += &join(&seriesLabels, &middleSeparator);
    ariaLabel += &endSeparator.to_js_string();

    setAttribute("aria-label", ariaLabel.into());
}

/// upstream: `Array.prototype.join`
fn join(items: &[String], separator: &Value) -> String {
    match separator {
        Value::Undefined => items.join(","),
        separator => items.join(&separator.to_js_string()),
    }
}

/// (The replacement patterns of `String.prototype.replace`, like `$&`, are not special in a value here.)
fn replace(str: &Value, keyValues: &[(&str, Value)]) -> String {
    let mut result = str.to_js_string();
    if str.as_str().is_none() {
        return result;
    }
    for (key, value) in keyValues {
        // `\{\s*key\s*\}`
        let mut replaced = String::with_capacity(result.len());
        let mut rest = &*result;
        while let Some(start) = rest.find('{') {
            let after = rest[start + 1..].trim_start();
            let end = after.strip_prefix(key).and_then(|after| after.trim_start().strip_prefix('}'));
            replaced.push_str(&rest[..start]);
            match end {
                Some(end) => {
                    replaced.push_str(&value.to_js_string());
                    rest = end;
                }
                None => {
                    replaced.push('{');
                    rest = &rest[start + 1..];
                }
            }
        }
        replaced.push_str(rest);
        result = replaced;
    }
    result
}

/// (upstream finds the options of the components in the global option, too.)
fn getTitle(ecModel: &GlobalModel) -> Value {
    ecModel.getComponent("title", Some(0)).map_or(Value::Undefined, |title| title.option().get("text").clone())
}

fn getSeriesTypeName(ecModel: &GlobalModel, type_: &str) -> Value {
    let typeNames = ecModel.getLocaleModel().get(["series", "typeNames"]);
    typeNames.get(type_).clone().or_falsy(typeNames.get("chart").clone())
}
