// Ported from echarts/src/chart/helper/labelHelper.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::data::helper::dataProvider::retrieveRawValue;
use crate::data::SeriesData;

/// `values.join(' ')`
fn join(values: &[Value]) -> Value {
    let text = |value: &Value| if value.is_nullish() { String::new() } else { value.to_js_string() };
    values.iter().map(text).collect::<Vec<_>>().join(" ").into()
}

/// @return label string. Null if there is none.
pub fn getDefaultLabel(data: &SeriesData, dataIndex: usize) -> Value {
    let labelDims = data.mapDimensionsAll("defaultedLabel");

    match &labelDims[..] {
        [] => Value::Undefined,
        // Simple optimization (in lots of cases, label dims length is 1)
        [labelDim] => match retrieveRawValue(data, dataIndex, labelDim) {
            rawVal if rawVal.is_nullish() => Value::Null,
            rawVal => rawVal.to_js_string().into(),
        },
        _ => join(&labelDims.iter().map(|labelDim| retrieveRawValue(data, dataIndex, labelDim)).collect::<Vec<_>>()),
    }
}

/// upstream: `value => getDefaultInterpolatedLabel(data, value)`. It does not keep the data alive.
pub fn getDefaultInterpolatedLabel(data: &SeriesData) -> Rc<dyn Fn(&Value) -> Value> {
    let labelDims = data.mapDimensionsAll("defaultedLabel");
    let dimIndices: Vec<_> = labelDims.iter().filter_map(|labelDim| data.getDimensionIndex(labelDim)).collect();

    Rc::new(move |interpolatedValue| {
        if !interpolatedValue.is_array() {
            return interpolatedValue.to_js_string().into();
        }

        join(&dimIndices.iter().map(|dimIndex| interpolatedValue.at(*dimIndex).clone()).collect::<Vec<_>>())
    })
}
