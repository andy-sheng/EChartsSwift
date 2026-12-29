// Ported from echarts/src/chart/gauge/GaugeSeries.ts — keep in sync with upstream

use std::rc::Rc;

use crate::chart::helper::createSeriesDataSimply::createSeriesDataSimply;
use crate::data::helper::createDimensions::PrepareSeriesDataSchemaParams;
use crate::data::SeriesData;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel};

pub const SERIES_TYPE_GAUGE: &str = "gauge";

struct GaugeSeriesModel;

// `visualStyleAccessPath = 'itemStyle'` of upstream is the default of every series.
impl ComponentHooks for GaugeSeriesModel {
    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        Some(createSeriesDataSimply(
            this,
            PrepareSeriesDataSchemaParams { coordDimensions: vec!["value".into()], ..Default::default() },
        ))
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.gauge".into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.gauge.json"),
        hooks: || Box::new(GaugeSeriesModel),
    });
}
