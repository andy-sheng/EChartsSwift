// Ported from echarts/src/chart/helper/createSeriesDataSimply.ts — keep in sync with upstream

use std::rc::Rc;

use crate::data::helper::createDimensions::{prepareSeriesDataSchema, PrepareSeriesDataSchemaParams};
use crate::data::SeriesData;
use crate::model::SeriesModel;

pub fn createSeriesDataSimply(seriesModel: &Rc<SeriesModel>, mut opt: PrepareSeriesDataSchemaParams) -> Rc<SeriesData> {
    if opt.encodeDefine.is_none() {
        opt.encodeDefine = seriesModel.getEncode();
    }

    let source = seriesModel.getSource();

    let schema = prepareSeriesDataSchema(&source, opt);

    // (Without the schema, a callback gets no `dimensionNames`.)
    let list = SeriesData::fromDimensions(schema.dimensions, Rc::downgrade(seriesModel));
    list.initData(source, Vec::new(), None);

    Rc::new(list)
}
