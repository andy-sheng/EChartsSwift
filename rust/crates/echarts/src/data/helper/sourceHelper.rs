// Ported from echarts/src/data/helper/sourceHelper.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Object, Value};

use super::createDimensions::CoordDimensionDefinition;
use crate::data::{isTypedArray, Source};
use crate::model::{ComponentModel, SeriesModel};
use crate::util::model::{getDataItemValue, queryReferringComponents, SINGLE_REFERRING};
use crate::util::types::{DimensionType, SeriesLayoutBy, SourceFormat};

/// The result of `guessOrdinal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BE_ORDINAL {
    Must,  // Encounter string but not '-' and not number-like.
    Might, // Encounter string but number-like.
    Not,   // Other cases
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DatasetRecord {
    categoryWayDim: usize,
    valueWayDim: usize,
}

/// [The strategy of the arrengment of data dimensions for dataset]:
/// "value way": all axes are non-category axes. So series one by one take
///     several (the number is coordSysDims.length) dimensions from dataset.
///     The result of data arrengment of data dimensions like:
///     | ser0_x | ser0_y | ser1_x | ser1_y | ser2_x | ser2_y |
/// "category way": at least one axis is category axis. So the the first data
///     dimension is always mapped to the first category axis and shared by
///     all of the series. The other data dimensions are taken by series like
///     "value way" does.
///     The result of data arrengment of data dimensions like:
///     | ser_shared_x | ser0_y | ser1_y | ser2_y |
pub fn makeSeriesEncodeForAxisCoordSys(
    coordDimensions: &[CoordDimensionDefinition],
    seriesModel: &SeriesModel,
    source: &Source,
) -> Object {
    let mut encode = Object::new();

    // Currently only make default when using dataset, util more reqirements occur.
    let Some(datasetModel) = querySeriesUpstreamDatasetModel(seriesModel) else {
        return encode;
    };

    let mut encodeItemName: Vec<Value> = Vec::new();
    let mut encodeSeriesName: Vec<Value> = Vec::new();

    let getDataDimCountOnCoordDim =
        |coordDimInfo: &CoordDimensionDefinition| coordDimInfo.dimsDef.as_ref().map_or(1, Vec::len);
    let range = |from: usize, count: usize| (from..from + count).map(|i| Value::from(i as f64));

    let baseCategoryDimIndex = coordDimensions.iter().position(|dim| dim.type_ == Some(DimensionType::Ordinal));

    let ecModel = seriesModel.ecModel();
    let mut datasetMap = ecModel.datasetMap.borrow_mut();
    let key = format!("{}_{:?}", datasetModel.uid, source.seriesLayoutBy);
    let datasetRecord = datasetMap.entry(key).or_insert_with(|| DatasetRecord {
        // (NaN in upstream if a series without a category axis was the first)
        categoryWayDim: baseCategoryDimIndex.map_or(0, |index| getDataDimCountOnCoordDim(&coordDimensions[index])),
        valueWayDim: 0,
    });

    // TODO
    // Auto detect first time axis and do arrangement.
    for (coordDimIdx, coordDimInfo) in coordDimensions.iter().enumerate() {
        let count = getDataDimCountOnCoordDim(coordDimInfo);

        // In category way, the first category axis.
        let start = if baseCategoryDimIndex == Some(coordDimIdx) {
            encodeItemName.extend(range(0, count));
            0
        } else {
            // In value way.
            // ??? TODO give a better default series name rule?
            // especially when encode x y specified.
            // consider: when multiple series share one dimension
            // category axis, series name should better use
            // the other dimension name. On the other hand, use
            // both dimensions name.
            //
            // Or in category way, the other axis.
            let next = match baseCategoryDimIndex {
                None => &mut datasetRecord.valueWayDim,
                Some(_) => &mut datasetRecord.categoryWayDim,
            };
            let start = *next;
            *next += count;
            encodeSeriesName.extend(range(start, count));
            start
        };
        encode.set(coordDimInfo.name.clone(), range(start, count).collect::<Vec<_>>());
    }

    if !encodeItemName.is_empty() {
        encode.set("itemName", encodeItemName);
    }
    if !encodeSeriesName.is_empty() {
        encode.set("seriesName", encodeSeriesName);
    }

    encode
}

/// Work for data like [{name: ..., value: ...}, ...].
pub fn makeSeriesEncodeForNameBased(seriesModel: &SeriesModel, source: &Source, dimCount: usize) -> Object {
    let mut encode = Object::new();

    // Currently only make default when using dataset, util more reqirements occur.
    if querySeriesUpstreamDatasetModel(seriesModel).is_none() {
        return encode;
    }

    let potentialNameDimIndex = match (source.sourceFormat, &source.dimensionsDefine) {
        (SourceFormat::ObjectRows | SourceFormat::KeyedColumns, Some(dimensionsDefine)) => {
            dimensionsDefine.iter().rposition(|dim| dim.name.as_ref().is_some_and(|name| *name == "name"))
        }
        _ => None,
    };

    #[derive(Default)]
    struct IdxResult {
        v: Option<usize>,
        n: Option<usize>,
    }

    let find = || {
        let mut idxRes0 = IdxResult::default();
        let mut idxRes1 = IdxResult::default();
        let mut guessRecords = Vec::new();

        // 5 is an experience value.
        for i in 0..dimCount.min(5) {
            let guessResult = guessOrdinal(source, i);
            guessRecords.push(guessResult);
            let isPureNumber = guessResult == BE_ORDINAL::Not;

            // [Strategy of idxRes0]: find the first BE_ORDINAL.Not as the value dim,
            // and then find a name dim with the priority:
            // "BE_ORDINAL.Might|BE_ORDINAL.Must" > "other dim" > "the value dim itself".
            if isPureNumber && idxRes0.v.is_none() && Some(i) != potentialNameDimIndex {
                idxRes0.v = Some(i);
            }
            if idxRes0.n.is_none_or(|n| {
                Some(n) == idxRes0.v || (!isPureNumber && guessRecords[n] == BE_ORDINAL::Not)
            }) {
                idxRes0.n = Some(i);
            }
            if let IdxResult { v: Some(v), n: Some(n) } = idxRes0 {
                if guessRecords[n] != BE_ORDINAL::Not {
                    return Some((v, n));
                }
            }

            // [Strategy of idxRes1]: if idxRes0 not satisfied (that is, no BE_ORDINAL.Not),
            // find the first BE_ORDINAL.Might as the value dim,
            // and then find a name dim with the priority:
            // "other dim" > "the value dim itself".
            // That is for backward compat: number-like (e.g., `'3'`, `'55'`) can be
            // treated as number.
            if !isPureNumber {
                if guessResult == BE_ORDINAL::Might && idxRes1.v.is_none() && Some(i) != potentialNameDimIndex {
                    idxRes1.v = Some(i);
                }
                if idxRes1.n.is_none() || idxRes1.n == idxRes1.v {
                    idxRes1.n = Some(i);
                }
            }
        }

        let fulfilled = |result: IdxResult| Some((result.v?, result.n?));
        fulfilled(idxRes0).or(fulfilled(idxRes1))
    };

    if let Some((v, n)) = find() {
        let list = |index: usize| vec![Value::from(index as f64)];
        encode.set("value", list(v));
        // `potentialNameDimIndex` has highest priority.
        let nameDimIndex = potentialNameDimIndex.unwrap_or(n);
        // By default, label uses itemName in charts.
        // So we don't set encodeLabel here.
        encode.set("itemName", list(nameDimIndex));
        encode.set("seriesName", list(nameDimIndex));
    }

    encode
}

/// @return If return null/undefined, indicate that should not use datasetModel.
pub fn querySeriesUpstreamDatasetModel(seriesModel: &SeriesModel) -> Option<Rc<ComponentModel>> {
    // Caution: consider the scenario:
    // A dataset is declared and a series is not expected to use the dataset,
    // and at the beginning `setOption({series: { noData })` (just prepare other
    // option but no data), then `setOption({series: {data: [...]}); In this case,
    // the user should set an empty array to avoid that dataset is used by default.
    if seriesModel.option().get("data").truthy() {
        return None;
    }
    let index = seriesModel.getIgnoreParent("datasetIndex");
    let id = seriesModel.getIgnoreParent("datasetId");
    let ecModel = seriesModel.ecModel();
    let models = queryReferringComponents(&ecModel, "dataset", index, id, Value::Undefined, SINGLE_REFERRING).models;
    models.into_iter().next()
}

/// @return Always return an array event empty.
pub fn queryDatasetUpstreamDatasetModels(datasetModel: &ComponentModel) -> Vec<Rc<ComponentModel>> {
    // Only these attributes declared, we by default reference to `datasetIndex: 0`.
    // Otherwise, no reference.
    if !datasetModel.getIgnoreParent("transform").truthy()
        && !datasetModel.getIgnoreParent("fromTransformResult").truthy()
    {
        return Vec::new();
    }

    let index = datasetModel.getIgnoreParent("fromDatasetIndex");
    let id = datasetModel.getIgnoreParent("fromDatasetId");
    queryReferringComponents(&datasetModel.ecModel(), "dataset", index, id, Value::Undefined, SINGLE_REFERRING).models
}

/// The rule should not be complex, otherwise user might not
/// be able to known where the data is wrong.
/// The code is ugly, but how to make it neat?
///
/// dimIndex may be overflow source data.
pub fn guessOrdinal(source: &Source, dimIndex: usize) -> BE_ORDINAL {
    // Experience value.
    let maxLoop = 5;
    let data = &*source.data.borrow();

    if isTypedArray(data) {
        return BE_ORDINAL::Not;
    }

    // When sourceType is 'objectRows' or 'keyedColumns', dimensionsDefine
    // always exists in source.
    let dimDefItem = source.dimensionsDefine.as_ref().and_then(|dimensionsDefine| dimensionsDefine.get(dimIndex));
    if let Some(dimType) = dimDefItem.and_then(|item| item.type_) {
        return if dimType == DimensionType::Ordinal { BE_ORDINAL::Must } else { BE_ORDINAL::Not };
    }
    let dimName = dimDefItem.and_then(|item| item.name.as_ref()).filter(|name| !name.is_empty());

    let rows = data.as_array().unwrap_or(&[]);
    let result = match source.sourceFormat {
        SourceFormat::ArrayRows if source.seriesLayoutBy == SeriesLayoutBy::Row => {
            let sample = rows.get(dimIndex).and_then(Value::as_array).unwrap_or(&[]);
            let count = sample.len().min(maxLoop);
            sample.iter().skip(source.startIndex).take(count).find_map(detectValue)
        }
        SourceFormat::ArrayRows => {
            let count = rows.len().min(maxLoop);
            rows.iter().skip(source.startIndex).take(count).find_map(|row| detectValue(row.at(dimIndex)))
        }
        SourceFormat::ObjectRows => {
            let detect = |dimName| rows.iter().take(maxLoop).find_map(|item| detectValue(item.get(dimName)));
            dimName.and_then(|dimName| detect(dimName))
        }
        SourceFormat::KeyedColumns => dimName
            .and_then(|dimName| data.get(dimName).as_array())
            .and_then(|sample| sample.iter().take(maxLoop).find_map(detectValue)),
        SourceFormat::Original => rows.iter().take(maxLoop).find_map(|item| {
            let val = getDataItemValue(item);
            if val.is_array() { detectValue(val.at(dimIndex)) } else { Some(BE_ORDINAL::Not) }
        }),
        _ => None,
    };
    result.unwrap_or(BE_ORDINAL::Not)
}

fn detectValue(val: &Value) -> Option<BE_ORDINAL> {
    let beStr = val.as_str().is_some();
    // Consider usage convenience, '1', '2' will be treated as "number".
    // `Number('')` (or any whitespace) is `0`.
    if !val.is_nullish() && val.to_number().is_finite() && !val.is("") {
        Some(if beStr { BE_ORDINAL::Might } else { BE_ORDINAL::Not })
    } else if beStr && !val.is("-") {
        Some(BE_ORDINAL::Must)
    } else {
        None
    }
}
