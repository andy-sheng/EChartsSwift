// Ported from echarts/src/data/Source.ts — keep in sync with upstream

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Str, Value};

use super::helper::createDimNameMap;
use super::helper::sourceHelper::{guessOrdinal, BE_ORDINAL};
use crate::util::model::getDataItemValue;
use crate::util::types::{DimensionType, SeriesLayoutBy, SourceFormat};

/// upstream: `isTypedArray`. A typed array is a native `Vec<f64>`.
pub fn isTypedArray(value: &Value) -> bool {
    value.native::<Vec<f64>>().is_some()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DimensionDefinition {
    pub name: Option<Str>,
    pub displayName: Option<Str>,
    pub type_: Option<DimensionType>,
}

// [sourceFormat]
//
// + "original":
//   This format is only used in series.data, where
//   itemStyle can be specified in data item.
//
// + "arrayRows":
//   ```text
//   [
//       ['product', 'score', 'amount'],
//       ['Matcha Latte', 89.3, 95.8],
//       ['Milk Tea', 92.1, 89.4],
//       ['Cheese Cocoa', 94.4, 91.2],
//       ['Walnut Brownie', 85.4, 76.9]
//   ]
//   ```
//
// + "objectRows":
//   ```text
//   [
//       {product: 'Matcha Latte', score: 89.3, amount: 95.8},
//       {product: 'Milk Tea', score: 92.1, amount: 89.4},
//       {product: 'Cheese Cocoa', score: 94.4, amount: 91.2},
//       {product: 'Walnut Brownie', score: 85.4, amount: 76.9}
//   ]
//   ```
//
// + "keyedColumns":
//   ```text
//   {
//       'product': ['Matcha Latte', 'Milk Tea', 'Cheese Cocoa', 'Walnut Brownie'],
//       'count': [823, 235, 1042, 988],
//       'score': [95.8, 81.4, 91.2, 76.9]
//   }
//   ```
//
// + "typedArray"
//
// + "unknown"

/// Raw values of the option, of which each may be `Undefined`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourceMetaRawOption {
    pub seriesLayoutBy: Value,
    pub sourceHeader: Value,
    pub dimensions: Value,
}

/// NOTE: Created source is immutable. Don't change any properties in it.
/// (Except that `appendData` adds to `data`, as upstream does.)
#[derive(Debug, Default)]
pub struct Source {
    /// Not null/undefined.
    pub data: RefCell<Value>,

    /// See also "detectSourceFormat".
    pub sourceFormat: SourceFormat,

    /// 'row' or 'column'
    pub seriesLayoutBy: SeriesLayoutBy,

    /// dimensions definition from:
    /// (1) standalone defined in option prop `dimensions: [...]`
    /// (2) detected from option data. See `determineSourceDimensions`.
    ///     If can not be detected (e.g., there is only pure data `[[11, 33], ...]`
    ///     `dimensionsDefine` will be null/undefined.
    pub dimensionsDefine: Option<Vec<DimensionDefinition>>,

    /// Only make sense in `SOURCE_FORMAT_ARRAY_ROWS`.
    /// That is the same as `sourceHeader: number`,
    /// which means from which line the real data start.
    pub startIndex: usize,

    /// Dimension count detected from data. Only works when `dimensionDefine`
    /// does not exists.
    pub dimensionsDetectedCount: Option<usize>,

    /// Raw props from user option.
    pub metaRawOption: Option<SourceMetaRawOption>,

    /// upstream: `inner(source).dimNameMap` of `SeriesDataSchema.ts`
    dimNameMap: OnceCell<HashMap<Str, usize>>,
}

impl Source {
    fn guessDimensionTypes(mut self) -> Rc<Source> {
        let count = self.dimensionsDefine.as_ref().map_or(0, Vec::len);
        for i in 0..count {
            let guessed = |source: &Source| guessOrdinal(source, i) == BE_ORDINAL::Must;
            if self.dimensionsDefine.as_ref().is_some_and(|dims| dims[i].type_.is_none()) && guessed(&self) {
                if let Some(dims) = &mut self.dimensionsDefine {
                    dims[i].type_ = Some(DimensionType::Ordinal);
                }
            }
        }
        Rc::new(self)
    }

    /// upstream: `ensureSourceDimNameMap`
    pub fn dimNameMap(&self) -> &HashMap<Str, usize> {
        self.dimNameMap.get_or_init(|| createDimNameMap(self.dimensionsDefine.as_deref().unwrap_or(&[])))
    }
}

/// Create a source from option.
pub fn createSource(
    sourceData: &Value,
    thisMetaRawOption: SourceMetaRawOption,
    // can be null. If not provided, auto detect it from `sourceData`.
    sourceFormat: Option<SourceFormat>,
) -> Rc<Source> {
    let sourceFormat = sourceFormat.unwrap_or_else(|| detectSourceFormat(sourceData));
    let seriesLayoutBy = SeriesLayoutBy::parse(&thisMetaRawOption.seriesLayoutBy).unwrap_or_default();
    let determined = determineSourceDimensions(
        sourceData,
        sourceFormat,
        seriesLayoutBy,
        &thisMetaRawOption.sourceHeader,
        &thisMetaRawOption.dimensions,
    );
    Source {
        data: RefCell::new(dataOrEmpty(sourceData, sourceFormat)),
        sourceFormat,
        seriesLayoutBy,
        dimensionsDefine: determined.dimensionsDefine,
        startIndex: determined.startIndex.unwrap_or(0),
        dimensionsDetectedCount: determined.dimensionsDetectedCount,
        metaRawOption: Some(thisMetaRawOption),
        dimNameMap: OnceCell::new(),
    }
    .guessDimensionTypes()
}

fn dataOrEmpty(data: &Value, sourceFormat: SourceFormat) -> Value {
    if data.truthy() {
        data.clone()
    } else if sourceFormat == SourceFormat::KeyedColumns {
        jsvalue::Object::new().into()
    } else {
        Vec::<Value>::new().into()
    }
}

/// Wrap original series data for some compatibility cases.
pub fn createSourceFromSeriesDataOption(data: &Value) -> Rc<Source> {
    let sourceFormat = if isTypedArray(data) { SourceFormat::TypedArray } else { SourceFormat::Original };
    Rc::new(Source { data: RefCell::new(dataOrEmpty(data, sourceFormat)), sourceFormat, ..Source::default() })
}

/// Clone source but excludes source data.
pub fn cloneSourceShallow(source: &Source) -> Rc<Source> {
    Source {
        data: source.data.clone(),
        sourceFormat: source.sourceFormat,
        seriesLayoutBy: source.seriesLayoutBy,
        dimensionsDefine: source.dimensionsDefine.clone(),
        startIndex: source.startIndex,
        dimensionsDetectedCount: source.dimensionsDetectedCount,
        ..Source::default()
    }
    .guessDimensionTypes()
}

/// Note: An empty array will be detected as `SOURCE_FORMAT_ARRAY_ROWS`.
pub fn detectSourceFormat(data: &Value) -> SourceFormat {
    if isTypedArray(data) {
        return SourceFormat::TypedArray;
    }
    if let Some(data) = data.as_array() {
        // FIXME Whether tolerate null in top level array?
        if data.is_empty() {
            return SourceFormat::ArrayRows;
        }
        for item in data {
            if item.is_array() || isTypedArray(item) {
                return SourceFormat::ArrayRows;
            } else if item.is_object() {
                return SourceFormat::ObjectRows;
            }
        }
    } else if let Some(data) = data.as_object() {
        if data.iter().any(|(_, column)| column.is_array() || isTypedArray(column)) {
            return SourceFormat::KeyedColumns;
        }
    }
    SourceFormat::Unknown
}

#[derive(Default)]
struct Determined {
    // If the input `dimensionsDefine` is specified, return it.
    // Else determine dimensions from the input `data`.
    // If not determined, `dimensionsDefine` will be null/undefined.
    dimensionsDefine: Option<Vec<DimensionDefinition>>,
    startIndex: Option<usize>,
    dimensionsDetectedCount: Option<usize>,
}

/// Determine the source definitions from data standalone dimensions definitions
/// are not specified.
fn determineSourceDimensions(
    data: &Value,
    sourceFormat: SourceFormat,
    seriesLayoutBy: SeriesLayoutBy,
    sourceHeader: &Value,
    // standalone raw dimensions definition, like:
    // {
    //     dimensions: ['aa', 'bb', { name: 'cc', type: 'time' }]
    // }
    // in `dataset` or `series`
    dimensionsDefine: &Value,
) -> Determined {
    let mut dimensionsDefine = dimensionsDefine.as_array().map(<[Value]>::to_vec);
    let mut startIndex = None;
    let mut dimensionsDetectedCount = None;

    // PENDING: Could data be null/undefined here?
    // currently, if `dataset.source` not specified, error thrown.
    // if `series.data` not specified, nothing rendered without error thrown.
    // Should test these cases.
    if !data.truthy() {
        return Determined {
            dimensionsDefine: normalizeDimensionsOption(dimensionsDefine),
            startIndex,
            dimensionsDetectedCount,
        };
    }

    match sourceFormat {
        SourceFormat::ArrayRows => {
            let dataArrayRows = data.as_array().unwrap_or(&[]);
            // Rule: Most of the first line are string: it is header.
            // Caution: consider a line with 5 string and 1 number,
            // it still can not be sure it is a head, because the
            // 5 string may be 5 values of category columns.
            if sourceHeader.is("auto") || sourceHeader.is_nullish() {
                arrayRowsTravelFirst(
                    |val, _| {
                        // '-' is regarded as null/undefined.
                        if !val.is_nullish() && !val.is("-") {
                            if val.as_str().is_some() {
                                startIndex.get_or_insert(1);
                            } else {
                                startIndex = Some(0);
                            }
                        }
                    },
                    seriesLayoutBy,
                    dataArrayRows,
                    // 10 is an experience number, avoid long loop.
                    10,
                );
            } else {
                startIndex = Some(sourceHeader.as_f64().map_or(sourceHeader.truthy() as usize, |n| n as usize));
            }

            if dimensionsDefine.is_none() && startIndex == Some(1) {
                let mut names = Vec::new();
                arrayRowsTravelFirst(
                    |val, _| names.push(if val.is_nullish() { "".into() } else { val.to_js_string().into() }),
                    seriesLayoutBy,
                    dataArrayRows,
                    usize::MAX,
                );
                dimensionsDefine = Some(names);
            }

            dimensionsDetectedCount = match &dimensionsDefine {
                Some(dims) => Some(dims.len()),
                None if seriesLayoutBy == SeriesLayoutBy::Row => Some(dataArrayRows.len()),
                None => dataArrayRows.first().and_then(rowLength),
            };
        }
        SourceFormat::ObjectRows => {
            if dimensionsDefine.is_none() {
                dimensionsDefine = objectRowsCollectDimensions(data.as_array().unwrap_or(&[]));
            }
        }
        SourceFormat::KeyedColumns => {
            if dimensionsDefine.is_none() {
                dimensionsDefine =
                    data.as_object().map(|columns| columns.keys().map(|key| key.clone().into()).collect());
            }
        }
        SourceFormat::Original => {
            let value0 = getDataItemValue(data.at(0));
            dimensionsDetectedCount = Some(value0.as_array().map_or(1, |value0| value0.len().max(1)));
        }
        // dimensions must be given if data is TypedArray.
        SourceFormat::TypedArray | SourceFormat::Unknown => {}
    }

    Determined { startIndex, dimensionsDefine: normalizeDimensionsOption(dimensionsDefine), dimensionsDetectedCount }
}

fn rowLength(row: &Value) -> Option<usize> {
    row.as_array().map(<[Value]>::len).or_else(|| row.native::<Vec<f64>>().map(|row| row.len()))
}

fn objectRowsCollectDimensions(data: &[Value]) -> Option<Vec<Value>> {
    let obj = data.iter().find(|item| item.truthy())?;
    Some(obj.as_object().map(|obj| obj.keys().map(|key| key.clone().into()).collect()).unwrap_or_default())
}

// Consider dimensions defined like ['A', 'price', 'B', 'price', 'C', 'price'],
// which is reasonable. But dimension name is duplicated.
// Returns undefined or an array contains only object without null/undefined or string.
fn normalizeDimensionsOption(dimensionsDefine: Option<Vec<Value>>) -> Option<Vec<DimensionDefinition>> {
    // The meaning of null/undefined is different from empty array.
    let dimensionsDefine = dimensionsDefine?;
    let mut nameMap: HashMap<Str, usize> = HashMap::new();
    let text = |value: &Value| (!value.is_nullish()).then(|| Str::from(value.to_js_string()));
    let normalize = |rawItem: &Value| {
        let mut item = match rawItem.as_object() {
            // Other fields will be discarded.
            Some(raw) => DimensionDefinition {
                name: text(raw.at("name")),
                displayName: text(raw.at("displayName")),
                type_: DimensionType::parse(raw.at("type")),
            },
            None => DimensionDefinition { name: text(rawItem), ..DimensionDefinition::default() },
        };

        // User can set null in dimensions.
        // We don't auto specify name, otherwise a given name may
        // cause it to be referred unexpectedly.
        let Some(name) = item.name.clone() else {
            return item;
        };

        // User may also specify displayName.
        // displayName will always exists except user not
        // specified or dim name is not specified or detected.
        // (A auto generated dim name will not be used as
        // displayName).
        item.displayName.get_or_insert(name.clone());

        match nameMap.get_mut(&name) {
            None => {
                nameMap.insert(name, 1);
            }
            Some(count) => {
                item.name = Some(format!("{name}-{count}").into());
                *count += 1;
            }
        }
        item
    };
    Some(dimensionsDefine.iter().map(normalize).collect())
}

fn arrayRowsTravelFirst(
    mut cb: impl FnMut(&Value, usize),
    seriesLayoutBy: SeriesLayoutBy,
    data: &[Value],
    maxLoop: usize,
) {
    if seriesLayoutBy == SeriesLayoutBy::Row {
        data.iter().take(maxLoop).enumerate().for_each(|(i, row)| cb(row.at(0), i));
    } else if let Some(value0) = data.first().and_then(Value::as_array) {
        value0.iter().take(maxLoop).enumerate().for_each(|(i, value)| cb(value, i));
    }
}

pub fn shouldRetrieveDataByName(source: &Source) -> bool {
    matches!(source.sourceFormat, SourceFormat::ObjectRows | SourceFormat::KeyedColumns)
}
