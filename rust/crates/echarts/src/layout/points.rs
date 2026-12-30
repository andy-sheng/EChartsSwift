// Ported from echarts/src/layout/points.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Value};

use crate::chart::helper::createRenderPlanner::createRenderPlanner;
use crate::core::{StageHandler, StageHandlerProgressExecutor};
use crate::data::helper::dataStackHelper::isDimensionStacked;
use crate::util::vendor::float32;

/// `forceStoreInTypedArray`: the layout `points` of the data has the points of the step, otherwise each item has its own.
pub fn pointsLayout(seriesType: &'static str, forceStoreInTypedArray: bool) -> StageHandler {
    StageHandler::series(Some(seriesType), move |seriesModel, _, _, _| {
        let data = seriesModel.getData();
        let coordSys = seriesModel.coordinateSystem()?;
        let useTypedArray = forceStoreInTypedArray || seriesModel.series.pipelineContext.get().large;

        let mut dims: Vec<_> = coordSys.dimensions().iter().map(|dim| data.mapDimension(dim)).take(2).collect();
        if dims.is_empty() {
            return None;
        }

        let stackResultDim = data.getCalculationInfo().stackResultDimension.clone();
        for dim in &mut dims {
            if dim.as_ref().is_some_and(|dim| isDimensionStacked(&data, dim)) {
                *dim = stackResultDim.clone();
            }
        }

        let store = data.getStore();
        let dimIndices: Vec<_> =
            dims.iter().map(|dim| dim.as_ref().and_then(|dim| data.getDimensionIndex(dim))).collect();

        Some(StageHandlerProgressExecutor::progress(move |params, data| {
            let segCount = params.end - params.start;
            let mut points = Vec::with_capacity(if useTypedArray { segCount * dimIndices.len() } else { 0 });
            let mut tmpIn = vec![Value::Undefined; dimIndices.len()];

            for i in params.start..params.end {
                for (value, dimIdx) in tmpIn.iter_mut().zip(&dimIndices) {
                    *value = dimIdx.map_or(f64::NAN, |dimIdx| store.get(dimIdx, i)).into();
                }
                // Let coordinate system to handle the NaN data.
                let point = coordSys.dataToPoint(&tmpIn, false);

                if useTypedArray {
                    points.extend(point.map(float32));
                } else {
                    data.setItemLayout(i, vec![Value::Num(point[0]), Value::Num(point[1])]);
                }
            }

            if useTypedArray {
                // (What is beyond the end of a typed array is lost: a point has two numbers with a single dimension, too.)
                points.truncate(segCount * dimIndices.len());
                data.setLayout("points", Value::Native(Rc::new(points)));
                data.setLayout("pointsRange", obj! { start: params.start as f64, end: params.end as f64 });
            }
        }))
    })
    .plan(createRenderPlanner())
}
