// Ported from echarts/src/chart/boxplot/boxplotTransform.ts — keep in sync with upstream

use jsvalue::{obj, Value};

use super::prepareBoxplotData::prepareBoxplotData;
use crate::data::helper::transform::ExternalDataTransformParam;
use crate::util::types::SourceFormat;

pub(super) fn boxplotTransform(params: &ExternalDataTransformParam) -> Result<Value, String> {
    let upstream = params.upstream();

    if upstream.sourceFormat() != SourceFormat::ArrayRows {
        return Err("source data is not applicable for this boxplot transform. Expect number[][].".into());
    }

    let result = prepareBoxplotData(&upstream.getRawData()?, &params.config);

    let boxData = obj! {
        dimensions: ["ItemName", "Low", "Q1", "Q2", "Q3", "High"].map(Value::from).to_vec(),
        data: result.at("boxData").clone()
    };
    let outliers = obj! { data: result.at("outliers").clone() };
    Ok(vec![Value::from(boxData), outliers.into()].into())
}
