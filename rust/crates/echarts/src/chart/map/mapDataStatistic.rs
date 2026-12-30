// Ported from echarts/src/chart/map/mapDataStatistic.ts — keep in sync with upstream

use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Str, Value};

use super::{buildAllMapSeriesGroups, getMainMapSeries, mapSeriesState, SERIES_TYPE_MAP};
use crate::core::StageHandler;
use crate::data::SeriesData;
use crate::model::GlobalModel;
use crate::util::model::createSimpleOverallStageHandler;

// FIXME 公用？
fn dataStatistics(datas: &[Rc<SeriesData>], statisticType: &Value) -> Rc<SeriesData> {
    let mut dataNameMap: HashMap<Str, Vec<f64>> = HashMap::new();
    let valueDim = |data: &SeriesData| data.mapDimension("value").unwrap_or_default();

    for data in datas {
        data.each(&[valueDim(data)], |value, idx| {
            let values = dataNameMap.entry(data.getName(idx)).or_default();
            if !value[0].is_nan() {
                values.push(value[0]);
            }
        });
    }

    datas[0].map(&[valueDim(&datas[0])], |_, idx, result| {
        let mut sum = 0.0;
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let name = datas[0].getName(idx);
        let values = dataNameMap.get(&name).map_or(&[][..], Vec::as_slice);
        for value in values {
            min = min.min(*value);
            max = max.max(*value);
            sum += *value;
        }
        result.push(match statisticType.as_str() {
            _ if values.is_empty() => f64::NAN,
            Some("min") => min,
            Some("max") => max,
            Some("average") => sum / values.len() as f64,
            _ => sum,
        });
    })
}

pub fn mapDataStatisticStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_MAP, |ecModel, _, _| mapDataStatistic(ecModel))
}

fn mapDataStatistic(ecModel: &GlobalModel) {
    for (_, seriesGroup) in buildAllMapSeriesGroups(ecModel, false) {
        let Some(mainSeries) = getMainMapSeries(&seriesGroup) else { continue };
        let datas: Vec<_> = seriesGroup.f.iter().map(|seriesModel| seriesModel.getData()).collect();
        // PENDING: It has long been using `seriesGroup[0]` here, but if the first map series
        // is filtered out by legend, `seriesGroup[0]` is the second series in ec option, therefore,
        // this definition is not reasonable enough for users.
        let data = dataStatistics(&datas, &mainSeries.get("mapValueCalculation"));

        for series in &seriesGroup.f {
            let state = mapSeriesState(series);
            state.seriesGroup.replace(Some(seriesGroup.downgrade()));
            state.originalData.replace(Some(series.getData()));
            series.setData(data.cloneShallow());
        }
    }
}
