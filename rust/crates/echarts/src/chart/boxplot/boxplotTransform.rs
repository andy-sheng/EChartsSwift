// Ported from echarts/src/chart/boxplot/boxplotTransform.ts — keep in sync with upstream

use jsvalue::{obj, Value};

use super::prepareBoxplotData::{prepareBoxplotData, PrepareBoxplotDataOpt};

// TODO: the external data transform registry (`data/helper/transform`) is not ported.
// `registers.registerTransform(boxplotTransform)` of `install.ts` waits for it in `mod.rs`.
// When it lands, register this under the type `echarts:boxplot`, pass `params.upstream.getRawData()`
// and `params.config` here, and throw when `upstream.sourceFormat` is not `SOURCE_FORMAT_ARRAY_ROWS`
// ("source data is not applicable for this boxplot transform. Expect number[][].").
pub const BOXPLOT_TRANSFORM_TYPE: &str = "echarts:boxplot";

/// The `transform` of the `echarts:boxplot` external data transform:
/// the raw `number[][]` rows in, the two results out.
pub fn boxplotTransform(upstreamRawData: &Value, config: &PrepareBoxplotDataOpt) -> Value {
    let result = prepareBoxplotData(upstreamRawData, config);

    Value::from(vec![
        Value::from(obj! {
            dimensions: Value::from(vec![
                Value::from("ItemName"), Value::from("Low"), Value::from("Q1"),
                Value::from("Q2"), Value::from("Q3"), Value::from("High")
            ]),
            data: result.at("boxData").clone()
        }),
        Value::from(obj! { data: result.at("outliers").clone() }),
    ])
}
