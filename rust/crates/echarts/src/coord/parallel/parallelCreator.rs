// Ported from echarts/src/coord/parallel/parallelCreator.ts — keep in sync with upstream
//! Parallel coordinate system creator.

use std::rc::Rc;

use crate::coord::axisStatistics::associateSeriesWithAxis;
use crate::coord::{CoordinateSystem, CoordinateSystemMaster};
use crate::core::Api;
use crate::model::GlobalModel;
use crate::util::model::SINGLE_REFERRING;

use super::{parallelOf, Parallel, COMPONENT_TYPE_PARALLEL, COORD_SYS_TYPE_PARALLEL};

pub fn createParallelCoordSys(ecModel: &Rc<GlobalModel>, api: &Api) -> Vec<Rc<dyn CoordinateSystemMaster>> {
    let mut coordSysList: Vec<Rc<dyn CoordinateSystemMaster>> = Vec::new();

    ecModel.eachComponent(COMPONENT_TYPE_PARALLEL, |parallelModel, _| {
        // (upstream: the name `'parallel_' + idx`, which nothing reads)
        let coordSys = Parallel::new(parallelModel, ecModel);

        coordSys.resize(parallelModel, api);

        parallelModel.series.coordinateSystem.replace(Some(coordSys.clone()));

        coordSysList.push(coordSys);
    });

    // Inject the coordinateSystems into seriesModel
    ecModel.eachSeries(|seriesModel, _| {
        if seriesModel.get("coordinateSystem").is(COORD_SYS_TYPE_PARALLEL) {
            let parallelModels = seriesModel.getReferringComponents(COMPONENT_TYPE_PARALLEL, SINGLE_REFERRING).models;
            let parallel = parallelModels.first().and_then(|parallelModel| parallelOf(parallelModel));
            let coordSys = parallel.clone().map(|parallel| parallel as Rc<dyn CoordinateSystem>);
            seriesModel.series.coordinateSystem.replace(coordSys);
            if let Some(parallel) = parallel {
                for axis in parallel.dimensions.iter().filter_map(|dim| parallel.axis(dim)) {
                    associateSeriesWithAxis(&axis, seriesModel, COORD_SYS_TYPE_PARALLEL);
                }
            }
        }
    });

    coordSysList
}
