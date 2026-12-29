// Ported from echarts/src/component/radar/install.ts — keep in sync with upstream

#[path = "RadarView.rs"]
mod radar_view;

use crate::coord::radar::{Radar, RadarModelHooks, COMPONENT_TYPE_RADAR, COORD_SYS_TYPE_RADAR};
use crate::core::coordinateSystem::{CoordinateSystemCreator, CoordinateSystemManager};
use crate::core::{registerVisual, StageHandler, PRIORITY_VISUAL_CHART};
use crate::model::{registerClass, ComponentClass};
use crate::view::registerComponentView;

pub fn install() {
    CoordinateSystemManager::register(
        COORD_SYS_TYPE_RADAR,
        // Radar dimensions is based on the data
        CoordinateSystemCreator { create: Radar::create, dimensions: &[], dimensionTypes: &[] },
    );
    registerClass(ComponentClass {
        type_: COMPONENT_TYPE_RADAR.into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/radar.json"),
        hooks: || Box::new(RadarModelHooks),
    });
    registerComponentView(COMPONENT_TYPE_RADAR, || Box::new(radar_view::RadarView));

    registerVisual(
        PRIORITY_VISUAL_CHART,
        StageHandler::series(Some("radar"), |seriesModel, _, _, _| {
            let data = seriesModel.getData();
            // itemVisual symbol is for selected data
            for idx in 0..data.count() {
                data.setItemVisual(idx, "legendIcon", "roundRect");
            }
            // visual is for unselected data
            data.setVisual("legendIcon", "roundRect");
        }),
    );
}
