// Ported from echarts/src/chart/parallel/ParallelSeries.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Object;

use crate::chart::helper::createSeriesData::{createSeriesData, CreateSeriesDataOpt, UseEncodeDefaulter};
use crate::coord::parallel::{getDimensions, parallelOf, ParallelActiveState, COMPONENT_TYPE_PARALLEL};
use crate::data::SeriesData;
use crate::model::{
    registerClass, ComponentClass, ComponentHooks, ComponentModel, DrawType, GlobalModel, SeriesModel, SeriesProps,
};

pub const SERIES_TYPE_PARALLEL: &str = "parallel";

struct ParallelSeriesModel;

impl ComponentHooks for ParallelSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps { visualStyleAccessPath: "lineStyle", visualDrawType: DrawType::Stroke, ..SeriesProps::default() }
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        Some(createSeriesData(
            None,
            this,
            CreateSeriesDataOpt {
                useEncodeDefaulter: UseEncodeDefaulter::Func(&|_, _| makeDefaultEncode(this)),
                ..Default::default()
            },
        ))
    }
}

/// User can get data raw indices on 'axisAreaSelected' event received.
///
/// @return Raw indices
pub fn getRawIndicesByActiveState(seriesModel: &SeriesModel, activeState: ParallelActiveState) -> Vec<usize> {
    let data = seriesModel.getData();
    let mut indices = Vec::new();

    if let Some(coordSys) = parallelOf(seriesModel) {
        let collect = |theActiveState, dataIndex| {
            if activeState == theActiveState {
                indices.push(data.getRawIndex(dataIndex));
            }
        };
        coordSys.eachActiveState(&data, collect, None, None);
    }

    indices
}

fn makeDefaultEncode(seriesModel: &SeriesModel) -> Object {
    // The mapping of parallelAxis dimension to data dimension can
    // be specified in parallelAxis.option.dim. For example, if
    // parallelAxis.option.dim is 'dim3', it mapping to the third
    // dimension of data. But `data.encode` has higher priority.
    // Moreover, parallelModel.dimension should not be regarded as data
    // dimensions. Consider dimensions = ['dim4', 'dim2', 'dim6'];

    let mut encodeDefine = Object::new();
    let parallelIndex = seriesModel.get("parallelIndex").as_f64().map(|index| index as usize);
    let Some(parallelModel) = seriesModel.ecModel().getComponent(COMPONENT_TYPE_PARALLEL, parallelIndex) else {
        return encodeDefine;
    };

    for axisDim in getDimensions(&parallelModel) {
        let dataDimIndex = convertDimNameToNumber(&axisDim);
        encodeDefine.set(axisDim, dataDimIndex);
    }

    encodeDefine
}

fn convertDimNameToNumber(dimName: &str) -> f64 {
    jsvalue::str_to_number(&dimName.replacen("dim", "", 1))
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.parallel".into(),
        dependencies: &["parallel"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.parallel.json"),
        hooks: || Box::new(ParallelSeriesModel),
    });
}
