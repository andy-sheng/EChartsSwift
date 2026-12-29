// Ported from echarts/src/chart/map/mapSymbolLayout.ts — keep in sync with upstream

use std::collections::HashMap;

use jsvalue::{obj, Object, Str};

use super::{buildAllMapSeriesGroups, getMainMapSeries, mapSeriesGroupHasOwnGeo, mapSeriesState, SERIES_TYPE_MAP};
use crate::coord::geo::geoOf;
use crate::core::StageHandler;
use crate::model::GlobalModel;
use crate::util::model::createSimpleOverallStageHandler;

pub fn mapSymbolLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_MAP, |ecModel, _, _| mapSymbolLayout(ecModel))
}

fn mapSymbolLayout(ecModel: &GlobalModel) {
    for (groupKey, mapSeriesGroup) in buildAllMapSeriesGroups(ecModel, false) {
        let Some(mainMapSeries) = getMainMapSeries(&mapSeriesGroup).filter(|_| mapSeriesGroupHasOwnGeo(&groupKey)) else {
            // map series on separate geo components only provide "choropleth map", but symbols are ignored.
            continue;
        };

        let mut mapSymbolOffsets: HashMap<Str, f64> = HashMap::new();

        for subMapSeries in &mapSeriesGroup.f {
            let (Some(geo), Some(data)) = (geoOf(subMapSeries), mapSeriesState(subMapSeries).originalData.borrow().clone())
            else {
                continue;
            };

            if subMapSeries.get("showLegendSymbol").truthy() && ecModel.getComponent("legend", None).is_some() {
                data.each(&[data.mapDimension("value").unwrap_or_default()], |value, idx| {
                    let name = data.getName(idx);
                    let region = geo.getRegion(&name);

                    // If input series.data is [11, 22, '-'/null/undefined, 44],
                    // it will be filled with NaN: [11, 22, NaN, 44] and NaN will
                    // not be drawn. So here must validate if value is NaN.
                    let Some(region) = region.filter(|_| !value[0].is_nan()) else { return };

                    let offset = mapSymbolOffsets.get(&name).copied().unwrap_or(0.0);

                    let point = geo.dataToPoint(region.getCenter(), false).map(|point| point.to_vec());

                    mapSymbolOffsets.insert(name, offset + 1.0);

                    data.setItemLayout(idx, obj! {
                        point: point,
                        offset: offset,
                    });
                });
            }
        }

        // Show label of those region not has legendIcon (which is offset 0)
        let data = mainMapSeries.getData();
        for idx in 0..data.count() {
            let name = data.getName(idx);
            let mut layout = data.getItemLayout(idx).as_object().cloned().unwrap_or_else(Object::new);
            layout.set("showLabel", !mapSymbolOffsets.contains_key(&name));
            data.setItemLayout(idx, layout);
        }
    }
}
