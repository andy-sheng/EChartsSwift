// Ported from echarts/src/layout/points.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Value};

use crate::core::StageHandler;
use crate::data::helper::dataStackHelper::isDimensionStacked;
use crate::util::vendor::float32;

/// `forceStoreInTypedArray`: the layout `points` of the data has all points, otherwise each item has its own.
pub fn pointsLayout(seriesType: &'static str, forceStoreInTypedArray: bool) -> StageHandler {
    StageHandler::series(Some(seriesType), move |seriesModel, _, _, _| {
        let data = seriesModel.getData();
        let Some(coordSys) = seriesModel.coordinateSystem() else { return };
        let useTypedArray = forceStoreInTypedArray || seriesModel.series.pipelineContext.get().large;

        let mut dims: Vec<_> = coordSys.dimensions().iter().map(|dim| data.mapDimension(dim)).take(2).collect();
        if dims.is_empty() {
            return;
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

        let count = store.count();
        let mut points = Vec::with_capacity(if useTypedArray { count * dims.len() } else { 0 });
        let mut tmpIn = vec![Value::Undefined; dims.len()];

        for i in 0..count {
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
            data.setLayout("points", Value::Native(Rc::new(points)));
            data.setLayout("pointsRange", obj! { start: 0.0, end: count as f64 });
        }
    })
}
