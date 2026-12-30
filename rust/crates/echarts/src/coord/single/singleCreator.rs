// Ported from echarts/src/coord/single/singleCreator.ts — keep in sync with upstream
//! Single coordinate system creator.

use std::rc::Rc;

use super::{
    singleOf, Single, COMPONENT_TYPE_SINGLE_AXIS, COORD_SYS_TYPE_SINGLE, COORD_SYS_TYPE_SINGLE_AXIS_COMPATIBLE,
};
use crate::coord::axisStatistics::associateSeriesWithAxis;
use crate::coord::{CoordinateSystem, CoordinateSystemMaster};
use crate::core::Api;
use crate::model::GlobalModel;
use crate::util::model::SINGLE_REFERRING;

/// Create single coordinate system and inject it into seriesModel.
pub fn createSingle(ecModel: &Rc<GlobalModel>, api: &Api) -> Vec<Rc<dyn CoordinateSystemMaster>> {
    let mut singles: Vec<Rc<dyn CoordinateSystemMaster>> = Vec::new();

    ecModel.eachComponent(COMPONENT_TYPE_SINGLE_AXIS, |axisModel, idx| {
        let single = Rc::new(Single::new(format!("single_{idx}").into(), axisModel));
        single.resize(axisModel, api);
        axisModel.series.coordinateSystem.replace(Some(single.clone()));
        singles.push(single);
    });

    ecModel.eachSeries(|seriesModel, _| {
        if seriesModel.get("coordinateSystem").is(COORD_SYS_TYPE_SINGLE_AXIS_COMPATIBLE) {
            let singleAxisModels =
                seriesModel.getReferringComponents(COMPONENT_TYPE_SINGLE_AXIS, SINGLE_REFERRING).models;
            let single = singleAxisModels.first().and_then(|singleAxisModel| singleOf(singleAxisModel));
            let coordSys = single.clone().map(|single| single as Rc<dyn CoordinateSystem>);
            seriesModel.series.coordinateSystem.replace(coordSys);
            if let Some(single) = single {
                associateSeriesWithAxis(single.getAxis(), seriesModel, COORD_SYS_TYPE_SINGLE);
            }
        }
    });

    singles
}
