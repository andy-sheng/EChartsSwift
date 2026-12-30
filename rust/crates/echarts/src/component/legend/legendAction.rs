// Ported from echarts/src/component/legend/legendAction.ts — keep in sync with upstream

use jsvalue::{obj, Object, Value};

use super::{allSelect, getData, inverseSelect, isSelected, select, toggleSelected, unSelect};
use crate::core::{registerAction, ActionInfo};
use crate::model::{ComponentModel, GlobalModel};
use crate::util::model::makeQueryConditionKindA;

#[derive(Clone, Copy, PartialEq)]
enum LegendSelectMethodNames {
    Select,
    UnSelect,
    ToggleSelected,
    AllSelect,
    InverseSelect,
}
use LegendSelectMethodNames::*;

fn legendSelectActionHandler(methodName: LegendSelectMethodNames, payload: &Value, ecModel: &GlobalModel) -> Object {
    let isAllSelect = methodName == AllSelect || methodName == InverseSelect;
    let mut selectedMap = Object::new();
    let name = payload.get("name");

    let mut actionLegendIndices: Vec<Value> = Vec::new();
    for legendModel in ecModel.queryComponents(&makeQueryConditionKindA(payload, "legend", "")) {
        match methodName {
            Select => select(&legendModel, name),
            UnSelect => unSelect(&legendModel, name),
            ToggleSelected => toggleSelected(&legendModel, name),
            AllSelect => allSelect(&legendModel),
            InverseSelect => inverseSelect(&legendModel),
        }

        makeSelectedMap(&legendModel, &mut selectedMap);

        actionLegendIndices.push(legendModel.componentIndex.into());
    }

    let mut allSelectedMap = Object::new();

    // make selectedMap from all legend components
    ecModel.eachComponent("legend", |legendModel, _| {
        for (name, isSelected) in selectedMap.iter() {
            // Force other legend has same selected status
            // Or the first is toggled to true and other are toggled to false
            // In the case one legend has some item unSelected in option. And if other legend
            // doesn't has the item, they will assume it is selected.
            let name = name.clone().into();
            if isSelected.truthy() {
                select(legendModel, &name);
            } else {
                unSelect(legendModel, &name);
            }
        }

        makeSelectedMap(legendModel, &mut allSelectedMap);
    });

    // Return the event explicitly
    if isAllSelect {
        // return legendIndex array to tell the developers which legends are allSelect / inverseSelect
        obj! { selected: allSelectedMap, legendIndex: actionLegendIndices }
    } else {
        obj! { name: name.clone(), selected: allSelectedMap }
    }
}

fn makeSelectedMap(legendModel: &ComponentModel, selectedMap: &mut Object) {
    for model in getData(legendModel).iter() {
        let name = model.get("name");
        // Wrap element
        if name.is("\n") || name.is("") {
            continue;
        }
        let isItemSelected = isSelected(legendModel, &name);
        let key = name.to_js_string();
        // Unselected if any legend is unselected
        let wasSelected = selectedMap.get(&key).is_none_or(Value::truthy);
        selectedMap.set(key, wasSelected && isItemSelected);
    }
}

pub fn installLegendAction() {
    let register = |type_: &'static str, event: &'static str, methodName: LegendSelectMethodNames| {
        let action = ActionInfo::new(type_, move |payload, ecModel, _| {
            Some(legendSelectActionHandler(methodName, payload, ecModel))
        });
        registerAction(action.event(event));
    };
    // name: Series name or data item name
    register("legendToggleSelect", "legendselectchanged", ToggleSelected);

    register("legendAllSelect", "legendselectall", AllSelect);

    register("legendInverseSelect", "legendinverseselect", InverseSelect);

    register("legendSelect", "legendselected", Select);

    register("legendUnSelect", "legendunselected", UnSelect);
}
