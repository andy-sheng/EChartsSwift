// Ported from echarts/src/chart/map/install.ts — keep in sync with upstream

mod mapDataStatistic;
mod mapSymbolLayout;

#[path = "MapSeries.rs"]
mod map_series;
#[path = "MapView.rs"]
mod map_view;

use crate::core::{registerLayout, registerProcessor, PRIORITY_PROCESSOR_STATISTICS, PRIORITY_VISUAL_LAYOUT};
use crate::legacy::dataSelectAction::createLegacyDataSelectAction;
use crate::view::registerChartView;

pub use map_series::{
    buildAllMapSeriesGroups, getHostGeoModel, getMainMapSeries, getMapType, getRegionModel, mapSeriesGroupHasOwnGeo,
    mapSeriesNeedsDrawMap, mapSeriesState, MapSeriesGroup, MapSeriesState, SERIES_TYPE_MAP,
};

pub fn install() {
    crate::extension::install(&[crate::component::geo::install]);

    registerChartView(SERIES_TYPE_MAP, || Box::<map_view::MapView>::default());
    map_series::register();

    registerLayout(PRIORITY_VISUAL_LAYOUT, mapSymbolLayout::mapSymbolLayoutStageHandler());
    registerProcessor(PRIORITY_PROCESSOR_STATISTICS, mapDataStatistic::mapDataStatisticStageHandler());

    createLegacyDataSelectAction(SERIES_TYPE_MAP);
}
