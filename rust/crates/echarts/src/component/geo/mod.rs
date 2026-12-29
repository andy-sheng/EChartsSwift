// Ported from echarts/src/component/geo/install.ts — keep in sync with upstream

#[path = "GeoView.rs"]
mod geo_view;

use std::rc::Rc;

use jsvalue::{obj, Object, Value};

use crate::chart::map::{mapSeriesNeedsDrawMap, mapSeriesState};
use crate::coord::geo::{geo2DDimensions, geoCreator, geoOf, geo_model, GeoModelHooks};
use crate::coord::view::{ownRoamModelCoordSysUpdateInAction, ownRoamViewUpdateDirectlyInAction};
use crate::core::coordinateSystem::{CoordinateSystemCreator, CoordinateSystemManager};
use crate::core::{registerAction, ActionInfo};
use crate::model::{registerClass, ComponentClass, ComponentModel, LayoutMode};
use crate::util::model::makeQueryConditionKindA;
use crate::util::types::COMPONENT_MAIN_TYPE_SERIES;
use crate::view::registerComponentView;

// (The functions that upstream registers with `registerImpl` are in `geoSourceManager`.)

fn makeAction(type_: &'static str, method: fn(&ComponentModel, &str), event: &'static str) {
    let action = ActionInfo::new(type_, move |payload, ecModel, _| {
        let mut selected = Object::new();
        let mut allSelected: Vec<Value> = Vec::new();

        for geoModel in ecModel.queryComponents(&makeQueryConditionKindA(payload, "geo", "")) {
            method(&geoModel, &payload.get("name").to_js_string());
            for region in geoOf(&geoModel).iter().flat_map(|geo| &*geo.regions) {
                selected.set(region.name.clone(), geo_model::isSelected(&geoModel, &region.name));
            }

            // Notice: there might be duplicated name in different regions.
            let names = selected.iter().filter(|(_, selected)| selected.truthy()).map(|(name, _)| name.clone().into());
            let names: Vec<Value> = names.collect();
            allSelected.push(
                obj! {
                    geoIndex: geoModel.componentIndex,
                    // Use singular, the same naming convention as the event `selectchanged`.
                    name: names,
                }
                .into(),
            );
        }

        Some(obj! {
            selected: selected,
            allSelected: allSelected,
            name: payload.get("name").clone(),
        })
    });
    registerAction(action.event(event).update("geo:updateSelectStatus"));
}

pub fn install() {
    CoordinateSystemManager::register(
        "geo",
        CoordinateSystemCreator { create: geoCreator::create, dimensions: &geo2DDimensions, dimensionTypes: &[] },
    );

    registerClass(ComponentClass {
        type_: "geo".into(),
        dependencies: &[],
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/geo.json"),
        hooks: || Box::new(GeoModelHooks),
    });
    registerComponentView("geo", || Box::<geo_view::GeoView>::default());

    makeAction("geoToggleSelect", geo_model::toggleSelected, "geoselectchanged");
    makeAction("geoSelect", geo_model::select, "geoselected");
    makeAction("geoUnSelect", geo_model::unSelect, "geounselected");

    // @payload
    // @property {string} [componentType=series]
    // @property {number} [dx]
    // @property {number} [dy]
    // @property {number} [zoom]
    // @property {number} [originX]
    // @property {number} [originY]
    let geoRoam = ActionInfo::new("geoRoam", |payload, ecModel, api| {
        // `payload.componentType` is supported only for backward compatibility.
        let isGiven = ["geoId", "geoName", "geoIndex"].iter().any(|key| !payload.get(key).is_nullish());
        let mainType =
            payload.get("componentType").clone().or_falsy(if isGiven { "geo" } else { COMPONENT_MAIN_TYPE_SERIES });
        let isSeries = mainType.is(COMPONENT_MAIN_TYPE_SERIES);
        if !mainType.is("geo") && !isSeries {
            return None;
        }
        let subType = if isSeries { "map" } else { "" };

        let condition = makeQueryConditionKindA(payload, &mainType.to_js_string(), subType);
        for componentOrSeries in ecModel.queryComponents(&condition) {
            // Only when `needsDrawMap: true`, the `MapSeries` host geo coord sys and call `MapDraw`.
            if isSeries && !mapSeriesNeedsDrawMap(&componentOrSeries) {
                continue;
            }
            // Since 'updateTransform' is used, geo model and view update firstly here, and then series
            // and components laid out on this VIEW_COORD_SYS update in `View['updateTransform']`.
            let others: Vec<Rc<ComponentModel>> =
                if isSeries { mapSeriesState(&componentOrSeries).group().unwrap_or_default().r } else { Vec::new() };
            ownRoamModelCoordSysUpdateInAction(payload, &componentOrSeries, &others);
            ownRoamViewUpdateDirectlyInAction(payload, &componentOrSeries, ecModel, api);
        }
        None
    });
    registerAction(geoRoam.event("geoRoam").update("updateTransform"));
}

