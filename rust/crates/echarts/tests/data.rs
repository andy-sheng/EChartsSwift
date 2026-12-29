//! Sources, dimensions and the data of a series, compared with what the real ECharts does (`Oracle/dump-echarts.js`).

mod common;

use std::rc::{Rc, Weak};

use common::{fixture, same};
use echarts::data::helper::createDimensions::{
    prepareSeriesDataSchema, CoordDimensionDefinition, DimsDefItem, PrepareSeriesDataSchemaParams,
};
use echarts::data::{createSource, SeriesData, SourceMetaRawOption};
use echarts::util::types::{DimensionType, SeriesLayoutBy, SourceFormat};
use jsvalue::{obj, Object, Str, Value};

/// JSON has no NaN.
fn withNaN(value: &Value) -> Value {
    match value {
        Value::Str(s) if *s == "NaN" => f64::NAN.into(),
        Value::Array(list) => list.iter().map(withNaN).collect::<Vec<_>>().into(),
        Value::Object(object) => object.iter().map(|(k, v)| (k.clone(), withNaN(v))).collect::<Object>().into(),
        _ => value.clone(),
    }
}

fn list<T: Into<Value>>(items: impl IntoIterator<Item = T>) -> Value {
    items.into_iter().map(Into::into).collect::<Vec<Value>>().into()
}

fn str(value: &Value) -> Option<Str> {
    if let Value::Str(s) = value { Some(s.clone()) } else { None }
}

fn coordDimension(value: &Value) -> CoordDimensionDefinition {
    if let Some(name) = str(value) {
        return CoordDimensionDefinition { name, ..CoordDimensionDefinition::default() };
    }
    let dimsDef = |dims: &[Value]| {
        let item = |dim: &Value| DimsDefItem {
            name: str(dim.get("name")).unwrap(),
            defaultTooltip: dim.get("defaultTooltip").truthy(),
        };
        dims.iter().map(item).collect()
    };
    CoordDimensionDefinition {
        name: str(value.get("name")).unwrap(),
        type_: DimensionType::parse(value.get("type")),
        dimsDef: value.get("dimsDef").as_array().map(dimsDef),
        otherDims: value.get("otherDims").as_object().cloned(),
        ordinalMeta: None,
    }
}

fn describe(data: &SeriesData) -> Value {
    let dims = data.dimensions.clone();
    let isOrdinal = |dim: &Str| data.getDimensionInfo(dim).unwrap().type_ == Some(DimensionType::Ordinal);
    let numeric: Vec<&Str> = dims.iter().filter(|dim| !isOrdinal(dim)).collect();
    let count = data.count();
    let all = || 0..count;
    let values = |dim: &Str| {
        let index = data.getDimensionIndex(dim).unwrap();
        list(all().map(|i| data.getStore().getValue(index, i)))
    };
    obj! {
        count: count,
        values: list(dims.iter().map(values)),
        names: list(all().map(|i| data.getName(i))),
        ids: list(all().map(|i| data.getId(i))),
        extents: list(numeric.iter().map(|dim| list(data.getDataExtent(*dim)))),
        medians: list(numeric.iter().map(|dim| data.getMedian(*dim))),
        sums: list(numeric.iter().map(|dim| data.getSum(*dim))),
        hasValue: list(all().map(|i| data.hasValue(i))),
        indices: list(data.getIndices().iter().copied())
    }
    .into()
}

fn run(recorded: &Value) -> Value {
    let input = recorded.get("input");
    let option = recorded.get("option");
    let meta = SourceMetaRawOption {
        seriesLayoutBy: input.get("meta").get("seriesLayoutBy").clone(),
        sourceHeader: input.get("meta").get("sourceHeader").clone(),
        dimensions: input.get("meta").get("dimensions").clone(),
    };
    let format = input.get("format").is("original").then_some(SourceFormat::Original);
    let source = createSource(&withNaN(input.get("data")), meta, format);

    let integer = |key: &str| option.get(key).as_f64().map(|n| n as usize);
    let schema = prepareSeriesDataSchema(
        &source,
        PrepareSeriesDataSchemaParams {
            coordDimensions: option.get("coordDimensions").as_array().unwrap().iter().map(coordDimension).collect(),
            encodeDefine: option.get("encodeDefine").as_object().cloned(),
            dimensionsCount: integer("dimensionsCount"),
            generateCoord: str(option.get("generateCoord")),
            generateCoordCount: integer("generateCoordCount"),
            ..PrepareSeriesDataSchemaParams::default()
        },
    );
    let dimension = |dim: &echarts::data::SeriesDimensionDefine| {
        Value::from(obj! {
            name: dim.name.clone(),
            type: dim.type_.unwrap_or(DimensionType::Float).as_str(),
            coordDim: dim.coordDim.clone(),
            coordDimIndex: dim.coordDimIndex,
            storeDimIndex: dim.storeDimIndex,
            otherDims: dim.otherDims.clone(),
            isExtraCoord: dim.isExtraCoord,
            displayName: dim.displayName.clone(),
            defaultTooltip: dim.defaultTooltip
        })
    };
    let schemaValue = list(schema.dimensions.iter().map(dimension));
    let data = SeriesData::new(schema, Weak::new());
    data.initData(source.clone(), Vec::new(), None);
    let data = Rc::new(data);

    let formatName = match source.sourceFormat {
        SourceFormat::Original => "original",
        SourceFormat::ArrayRows => "arrayRows",
        SourceFormat::ObjectRows => "objectRows",
        SourceFormat::KeyedColumns => "keyedColumns",
        SourceFormat::TypedArray => "typedArray",
        SourceFormat::Unknown => "unknown",
    };
    let sourceDimension = |dim: &echarts::data::DimensionDefinition| {
        obj! {
            name: dim.name.clone(),
            displayName: dim.displayName.clone(),
            type: dim.type_.map(DimensionType::as_str)
        }
    };
    let mapped = ["x", "y", "value", "itemName", "tooltip", "label", "defaultedLabel", "defaultedTooltip", "extra"]
        .map(|dim| (dim, list(data.mapDimensionsAll(dim))));
    let mut result = obj! {
        source: obj! {
            format: formatName,
            seriesLayoutBy: if source.seriesLayoutBy == SeriesLayoutBy::Row { "row" } else { "column" },
            startIndex: source.startIndex,
            dimensions: source.dimensionsDefine.as_ref().map(|dims| list(dims.iter().map(sourceDimension))),
            count: source.dimensionsDetectedCount
        },
        schema: schemaValue,
        raw: describe(&data),
        mapped: Object::from_iter(mapped),
        coordDims: list(data.getDimensionsOnCoord()),
        items: list((0..data.count()).map(|i| data.getRawDataItem(i)))
    };
    let clone = data.cloneShallow();
    clone.filterSelf(&[data.dimensions.last().unwrap()], |values, _| values[0] > -10.0);
    result.set("filtered", describe(&clone));
    clone.selectRange(&[(data.dimensions[0].clone(), [-3.0, 20.0])]);
    result.set("selected", describe(&clone));
    result.into()
}

/// The first differences, with their paths. A member that is undefined is as good as none.
fn differences(path: &str, actual: &Value, expected: &Value, out: &mut Vec<String>) {
    match (actual, expected) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|key| !a.contains_key(key))) {
                differences(&format!("{path}.{key}"), a.at(key), b.at(key), out);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(&**b).enumerate() {
                differences(&format!("{path}[{i}]"), a, b, out);
            }
        }
        _ if same(actual, expected, 1e-13) => {}
        _ => out.push(format!("{path}: {actual:?} instead of {expected:?}")),
    }
}

#[test]
fn sources() {
    let only: Option<usize> = std::env::var("ONLY").ok().and_then(|n| n.parse().ok());
    let mut errors = Vec::new();
    let cases = fixture("data");
    for (i, case) in cases.as_array().unwrap().iter().enumerate().filter(|(i, _)| only.is_none_or(|only| only == *i)) {
        let mut found = Vec::new();
        differences("", &run(case.at(0)), case.at(1), &mut found);
        if !found.is_empty() {
            found.truncate(if only.is_some() { 50 } else { 2 });
            errors.push(format!("{i} {}\n    {}", case.at(0).to_json(), found.join("\n    ")));
        }
    }
    assert!(errors.is_empty(), "{} differ\n{}", errors.len(), errors[..errors.len().min(8)].join("\n"));
}
