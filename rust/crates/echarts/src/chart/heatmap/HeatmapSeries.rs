// Ported from echarts/src/chart/heatmap/HeatmapSeries.ts — keep in sync with upstream
//!
//! TODO: `preventIncremental` (progressive rendering)

use std::rc::Rc;

use crate::chart::helper::createSeriesData::{createSeriesData, CreateSeriesDataOpt};
use crate::data::SeriesData;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel};

struct HeatmapSeriesModel;

impl ComponentHooks for HeatmapSeriesModel {
    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        let opt = CreateSeriesDataOpt { generateCoord: Some("value".into()), ..Default::default() };
        Some(createSeriesData(None, this, opt))
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.heatmap".into(),
        dependencies: &["grid", "geo", "calendar", "matrix"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.heatmap.json"),
        hooks: || Box::new(HeatmapSeriesModel),
    });
}
