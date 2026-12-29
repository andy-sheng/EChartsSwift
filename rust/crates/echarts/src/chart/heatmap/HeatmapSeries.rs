// Ported from echarts/src/chart/heatmap/HeatmapSeries.ts — keep in sync with upstream

use std::rc::Rc;

use crate::chart::helper::createSeriesData::{createSeriesData, CreateSeriesDataOpt};
use crate::core::coordinateSystem::CoordinateSystemManager;
use crate::data::SeriesData;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel};

struct HeatmapSeriesModel;

impl ComponentHooks for HeatmapSeriesModel {
    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        let opt = CreateSeriesDataOpt { generateCoord: Some("value".into()), ..Default::default() };
        Some(createSeriesData(None, this, opt))
    }

    fn preventIncremental(&self, this: &ComponentModel) -> bool {
        let coordSysCreator = this.get("coordinateSystem").as_str().and_then(CoordinateSystemManager::get);
        coordSysCreator.is_some_and(|creator| creator.dimensions.starts_with(&["lng", "lat"]))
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
