// Ported from echarts/src/coord/parallel/parallelPreprocessor.ts — keep in sync with upstream

use jsvalue::{Object, Value};

use crate::util::model::normalizeToArray;

pub fn parallelPreprocessor(option: &mut Object) {
    createParallelIfNeeded(option);
    mergeAxisOptionFromParallel(option);
}

/// Create a parallel coordinate if not exists.
/// @inner
fn createParallelIfNeeded(option: &mut Object) {
    if option.at("parallel").truthy() {
        return;
    }

    let series = option.at("series").as_array().unwrap_or(&[]);
    let hasParallelSeries = series.iter().any(|seriesOpt| seriesOpt.get("type").is("parallel"));

    if hasParallelSeries {
        option.set("parallel", vec![Value::from(Object::new())]);
    }
}

/// Merge aixs definition from parallel option (if exists) to axis option.
/// @inner
fn mergeAxisOptionFromParallel(option: &mut Object) {
    let parallel = normalizeToArray(option.at("parallel"));

    let mergeAxisOption = |axisOption: &mut Value| {
        let Some(axisOption) = axisOption.object_mut() else { return };

        let parallelIndex = axisOption.at("parallelIndex").clone().or_falsy(0.0);
        let parallelOption = parallelIndex.as_f64().and_then(|index| parallel.get(index as usize));

        if let Some(Value::Object(parallelAxisDefault)) = parallelOption.map(|option| option.get("parallelAxisDefault")) {
            axisOption.merge(parallelAxisDefault, false);
        }
    };

    match option.get_mut("parallelAxis") {
        Some(axes) if axes.as_array().is_some() => axes.array_mut().into_iter().flatten().for_each(mergeAxisOption),
        Some(axis) => mergeAxisOption(axis),
        None => {}
    }
}
