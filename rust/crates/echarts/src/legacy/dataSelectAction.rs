// Ported from echarts/src/legacy/dataSelectAction.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};

use crate::core::{registerAction, ActionInfo, ECharts};
use crate::model::{GlobalModel, SeriesModel};
use crate::util::model::{makeQueryConditionKindA, queryDataIndex};

// Legacy data selection action.
// Includes: pieSelect, pieUnSelect, pieToggleSelect, mapSelect, mapUnSelect, mapToggleSelect
pub fn createLegacyDataSelectAction(seriesType: &'static str) {
    let getSeriesIndices = move |ecModel: &Rc<GlobalModel>, payload: &Value| -> Vec<Value> {
        let seriesModels = ecModel.queryComponents(&makeQueryConditionKindA(payload, "series", seriesType));
        seriesModels.iter().map(|seriesModel| seriesModel.seriesIndex().into()).collect()
    };

    for (suffix, newType) in [("ToggleSelect", "toggleSelect"), ("Select", "select"), ("UnSelect", "unselect")] {
        registerAction(ActionInfo::new(format!("{seriesType}{suffix}"), move |payload, ecModel, api| {
            let mut newPayload = payload.as_object().cloned().unwrap_or_default();
            newPayload.set("type", newType);
            newPayload.set("seriesIndex", getSeriesIndices(ecModel, payload));
            api.dispatchAction(newPayload.into());
            None
        }));
    }
}

fn handleSeriesLegacySelectEvents(
    type_: &str,
    eventPostfix: &str,
    ecIns: &ECharts,
    ecModel: &GlobalModel,
    payload: &Value,
) {
    let legacyEventName = Str::from(format!("{type_}{eventPostfix}"));
    if ecIns.isSilent(&legacyEventName) {
        return;
    }
    let mut seriesModels: Vec<Rc<SeriesModel>> = Vec::new();
    ecModel.eachComponent("series", |seriesModel, _| {
        // (`pie` for both, like in upstream)
        if seriesModel.subType == "pie" {
            seriesModels.push(seriesModel.clone());
        }
    });
    for seriesModel in seriesModels {
        let selectedMap = seriesModel.option().get("selectedMap").clone();
        for selected in payload.get("selected").as_array().unwrap_or(&[]) {
            if selected.get("seriesIndex").to_number() == seriesModel.seriesIndex() as f64 {
                let data = seriesModel.getData();
                let dataIndex = queryDataIndex(&data, payload.get("fromActionPayload")).first().copied().flatten();
                ecIns.trigger(
                    &legacyEventName,
                    obj! {
                        type: legacyEventName.clone(),
                        seriesId: seriesModel.id.clone(),
                        name: dataIndex.map(|dataIndex| data.getName(dataIndex)),
                        selected: if selectedMap.is_nullish() { Object::new().into() } else { selectedMap.clone() },
                    }
                    .into(),
                );
            }
        }
    }
}

/// The handler of `selectchanged`
pub fn handleLegacySelectEvents(ecIns: &ECharts, ecModel: &GlobalModel, params: &Value) {
    let eventPostfix = if params.get("isFromClick").truthy() {
        "selectchanged"
    } else if params.get("fromAction").is("select") {
        "selected"
    } else if params.get("fromAction").is("unselect") {
        "unselected"
    } else {
        return;
    };
    handleSeriesLegacySelectEvents("map", eventPostfix, ecIns, ecModel, params);
    handleSeriesLegacySelectEvents("pie", eventPostfix, ecIns, ecModel, params);
}
