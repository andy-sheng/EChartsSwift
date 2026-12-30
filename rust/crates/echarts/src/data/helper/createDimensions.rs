// Ported from echarts/src/data/helper/createDimensions.ts — keep in sync with upstream

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use super::sourceHelper::{guessOrdinal, BE_ORDINAL};
use super::{createDimNameMap, shouldOmitUnusedDimensions, SeriesDataSchema};
use crate::data::{DimensionDefinition, OrdinalMeta, SeriesDimensionDefine, Source};
use crate::util::model::normalizeToArray;
use crate::util::types::{DimensionType, VISUAL_DIMENSIONS};

#[derive(Debug, Clone, Default)]
pub struct DimsDefItem {
    pub name: Str,
    pub defaultTooltip: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CoordDimensionDefinition {
    pub name: Str,
    pub type_: Option<DimensionType>,
    pub dimsDef: Option<Vec<DimsDefItem>>,
    pub otherDims: Option<Object>,
    pub ordinalMeta: Option<Rc<OrdinalMeta>>,
}

impl From<&'static str> for CoordDimensionDefinition {
    fn from(name: &'static str) -> Self {
        CoordDimensionDefinition { name: name.into(), ..CoordDimensionDefinition::default() }
    }
}

type EncodeDefaulter<'a> = &'a dyn Fn(&Source, usize) -> Object;

#[derive(Default)]
pub struct PrepareSeriesDataSchemaParams<'a> {
    pub coordDimensions: Vec<CoordDimensionDefinition>,
    /// Will use `source.dimensionsDefine` if not given.
    pub dimensionsDefine: Option<Vec<DimensionDefinition>>,
    /// `encode` of the series
    pub encodeDefine: Option<Object>,
    pub dimensionsCount: Option<usize>,
    /// Make default encode if user not specified.
    pub encodeDefaulter: Option<EncodeDefaulter<'a>>,
    pub generateCoord: Option<Str>,
    pub generateCoordCount: Option<usize>,

    /// If be able to omit unused dimension
    /// Used to improve the performance on high dimension data.
    pub canOmitUnusedDimensions: bool,
}

struct Creator<'a> {
    dimsDef: Cow<'a, [DimensionDefinition]>,
    dataDimNameMap: Cow<'a, HashMap<Str, usize>>,
    coordDimNameMap: HashSet<Str>,
    resultList: Vec<SeriesDimensionDefine>,
    indicesMap: Vec<Option<usize>>,
}

impl Creator<'_> {
    fn getResultItem(&mut self, dimIdx: usize) -> &mut SeriesDimensionDefine {
        let idx = *self.indicesMap[dimIdx].get_or_insert_with(|| {
            let mut resultItem = SeriesDimensionDefine { storeDimIndex: dimIdx, ..SeriesDimensionDefine::default() };
            if let Some(dimDefItem) = self.dimsDef.get(dimIdx) {
                if let Some(userDimName) = &dimDefItem.name {
                    if self.dataDimNameMap.contains_key(userDimName) {
                        // Only if `series.dimensions` is defined in option
                        // displayName, will be set, and dimension will be displayed vertically in
                        // tooltip by default.
                        resultItem.name = Some(userDimName.clone());
                        resultItem.displayName = Some(userDimName.clone());
                    }
                }
                resultItem.type_ = dimDefItem.type_;
                if let Some(displayName) = &dimDefItem.displayName {
                    resultItem.displayName = Some(displayName.clone());
                }
            }
            self.resultList.push(resultItem);
            self.resultList.len() - 1
        });
        &mut self.resultList[idx]
    }

    fn applyDim(&mut self, dimIdx: usize, coordDim: &Str, coordDimIndex: usize) {
        let resultItem = self.getResultItem(dimIdx);
        if VISUAL_DIMENSIONS.contains(&&**coordDim) {
            resultItem.otherDims.set(coordDim.clone(), coordDimIndex);
        } else {
            resultItem.coordDim = Some(coordDim.clone());
            resultItem.coordDimIndex = coordDimIndex;
            self.coordDimNameMap.insert(coordDim.clone());
        }
    }
}

/// This method builds the relationship between:
/// + "what the coord sys or series requires (see `coordDimensions`)",
/// + "what the user defines (in `encode` and `dimensions`, see `opt.dimensionsDefine` and `opt.encodeDefine`)"
/// + "what the data source provids (see `source`)".
///
/// Some guess strategy will be adapted if user does not define something.
/// If no 'value' dimension specified, the first no-named dimension will be
/// named as 'value'.
///
/// @return The results are always sorted by `storeDimIndex` asc.
pub fn prepareSeriesDataSchema(source: &Rc<Source>, opt: PrepareSeriesDataSchemaParams) -> SeriesDataSchema {
    let sysDims = &opt.coordDimensions;
    // Coordinate system has a higher priority on dim type than source.
    let isUsingSourceDimensionsDef = opt.dimensionsDefine.is_none() && source.dimensionsDefine.is_some();
    let dimsDef: Cow<[DimensionDefinition]> = match (opt.dimensionsDefine, &source.dimensionsDefine) {
        (Some(dims), _) => Cow::Owned(dims),
        (None, Some(dims)) => Cow::Borrowed(dims),
        (None, None) => Cow::Owned(Vec::new()),
    };
    let dimCount = getDimCount(source, sysDims, &dimsDef, opt.dimensionsCount);

    // Try to ignore unused dimensions if sharing a high dimension datastore
    // 30 is an experience value.
    let omitUnusedDimensions = opt.canOmitUnusedDimensions && shouldOmitUnusedDimensions(dimCount);

    let dataDimNameMap =
        if isUsingSourceDimensionsDef { Cow::Borrowed(source.dimNameMap()) } else { Cow::Owned(createDimNameMap(&dimsDef)) };

    let encodeDef = match (opt.encodeDefine, opt.encodeDefaulter) {
        (Some(encodeDef), _) => encodeDef,
        (None, Some(encodeDefaulter)) => encodeDefaulter(source, dimCount),
        (None, None) => Object::new(),
    };
    // `None` is `false` in upstream.
    let mut encodeDefMap: HashMap<Str, Option<Vec<Option<usize>>>> = HashMap::new();

    let mut creator = Creator {
        dimsDef,
        dataDimNameMap,
        coordDimNameMap: HashSet::new(),
        resultList: Vec::new(),
        indicesMap: vec![None; dimCount],
    };

    if !omitUnusedDimensions {
        for i in 0..dimCount {
            creator.getResultItem(i);
        }
    }

    // Set `coordDim` and `coordDimIndex` by `encodeDefMap` and normalize `encodeDefMap`.
    for (coordDim, dataDimsRaw) in encodeDef.iter() {
        let dataDims = normalizeToArray(dataDimsRaw);

        // Note: It is allowed that `dataDims.length` is `0`, e.g., options is
        // `{encode: {x: -1, y: 1}}`. Should not filter anything in
        // this case.
        if dataDims.len() == 1 && dataDims[0].as_str().is_none() && dataDims[0].to_number() < 0.0 {
            encodeDefMap.insert(coordDim.clone(), None);
            continue;
        }

        let mut validDataDims = Vec::new();
        for (idx, resultDimIdxOrName) in dataDims.iter().enumerate() {
            // The input resultDimIdx can be dim name or index.
            let resultDimIdx = match resultDimIdxOrName {
                Value::Str(name) => creator.dataDimNameMap.get(name).copied(),
                Value::Num(index) if *index >= 0.0 => Some(*index as usize),
                _ => None,
            };
            if let Some(resultDimIdx) = resultDimIdx.filter(|index| *index < dimCount) {
                validDataDims.resize(idx + 1, None);
                validDataDims[idx] = Some(resultDimIdx);
                creator.applyDim(resultDimIdx, coordDim, idx);
            }
        }
        encodeDefMap.insert(coordDim.clone(), Some(validDataDims));
    }

    // Apply templates and default order from `sysDims`.
    let mut availDimIdx = 0;
    for sysDimItem in sysDims {
        let coordDim = &sysDimItem.name;
        let mut dataDims = match encodeDefMap.get(coordDim) {
            // negative resultDimIdx means no need to mapping.
            Some(None) => continue,
            Some(Some(dataDims)) => dataDims.clone(),
            None => Vec::new(),
        };

        // dimensions provides default dim sequences.
        if dataDims.is_empty() {
            for _ in 0..sysDimItem.dimsDef.as_ref().map_or(0, Vec::len).max(1) {
                while availDimIdx < dimCount && creator.getResultItem(availDimIdx).coordDim.is_some() {
                    availDimIdx += 1;
                }
                if availDimIdx < dimCount {
                    dataDims.push(Some(availDimIdx));
                    availDimIdx += 1;
                }
            }
        }

        // Apply templates.
        for (coordDimIndex, resultDimIdx) in dataDims.into_iter().enumerate() {
            let Some(resultDimIdx) = resultDimIdx else {
                continue;
            };
            let resultItem = creator.getResultItem(resultDimIdx);
            // Coordinate system has a higher priority on dim type than source.
            if isUsingSourceDimensionsDef && sysDimItem.type_.is_some() {
                resultItem.type_ = sysDimItem.type_;
            }
            resultItem.type_ = resultItem.type_.or(sysDimItem.type_);
            if resultItem.ordinalMeta.is_none() {
                resultItem.ordinalMeta = sysDimItem.ordinalMeta.clone();
            }
            creator.applyDim(resultDimIdx, coordDim, coordDimIndex);
            let resultItem = creator.getResultItem(resultDimIdx);
            if resultItem.name.is_none() {
                if let Some(dimsDef) = sysDimItem.dimsDef.as_ref().and_then(|dims| dims.get(coordDimIndex)) {
                    resultItem.name = Some(dimsDef.name.clone());
                    resultItem.displayName = Some(dimsDef.name.clone());
                    resultItem.defaultTooltip = dimsDef.defaultTooltip;
                }
            }
            // FIXME refactor, currently only used in case: {otherDims: {tooltip: false}}
            if let Some(otherDims) = &sysDimItem.otherDims {
                for (key, value) in otherDims.iter() {
                    if resultItem.otherDims.at(key).is_nullish() {
                        resultItem.otherDims.set(key.clone(), value.clone());
                    }
                }
            }
        }
    }

    // Make sure the first extra dim is 'value'.
    let fromZero = opt.generateCoordCount.is_some();
    let mut generateCoordCount =
        if opt.generateCoord.is_some() { opt.generateCoordCount.unwrap_or(0).max(1) as isize } else { 0 };
    let hasGenerateCoord = opt.generateCoord.is_some();
    let extra = opt.generateCoord.unwrap_or("value".into());

    // Set dim `name` and other `coordDim` and other props.
    if !omitUnusedDimensions {
        for resultDimIdx in 0..dimCount {
            let mut coordDimNameMap = std::mem::take(&mut creator.coordDimNameMap);
            let resultItem = creator.getResultItem(resultDimIdx);

            if resultItem.coordDim.is_none() {
                // TODO no need to generate coordDim for isExtraCoord?
                resultItem.coordDim = Some(genCoordDimName(&extra, &mut coordDimNameMap, fromZero));

                resultItem.coordDimIndex = 0;
                // Series specified generateCoord is using out.
                if !hasGenerateCoord || generateCoordCount <= 0 {
                    resultItem.isExtraCoord = true;
                }
                generateCoordCount -= 1;
            }

            ifNoNameFillWithCoordName(resultItem);

            if resultItem.type_.is_none()
                && (guessOrdinal(source, resultDimIdx) == BE_ORDINAL::Must
                    // Consider the case:
                    // {
                    //    dataset: {source: [
                    //        ['2001', 123],
                    //        ['2002', 456],
                    //        ...
                    //        ['The others', 987],
                    //    ]},
                    //    series: {type: 'pie'}
                    // }
                    // The first column should better be treated as a "ordinal" although it
                    // might not be detected as an "ordinal" by `guessOrdinal`.
                    || (resultItem.isExtraCoord
                        && (!resultItem.otherDims.at("itemName").is_nullish()
                            || !resultItem.otherDims.at("seriesName").is_nullish())))
            {
                resultItem.type_ = Some(DimensionType::Ordinal);
            }
            creator.coordDimNameMap = coordDimNameMap;
        }
    } else {
        // PENDING: guessOrdinal or let user specify type: 'ordinal' manually?
        creator.resultList.iter_mut().for_each(ifNoNameFillWithCoordName);
        // Sort dimensions: there are some rule that use the last dim as label,
        // and for some latter travel process easier.
        creator.resultList.sort_by_key(|item| item.storeDimIndex);
    }

    // removeDuplicates
    let mut existing: HashMap<Str, usize> = HashMap::new();
    let mut resultList = creator.resultList;
    for item in &mut resultList {
        let name = item.name.clone().unwrap_or_default();
        let existingCount = existing.entry(name.clone()).or_insert(0);
        if *existingCount > 0 {
            // Starts from 0.
            item.name = Some(format!("{name}{}", *existingCount - 1).into());
        }
        *existingCount += 1;
    }

    SeriesDataSchema::new(source.clone(), resultList, dimCount, omitUnusedDimensions)
}

fn ifNoNameFillWithCoordName(resultItem: &mut SeriesDimensionDefine) {
    if resultItem.name.is_none() {
        // Duplication will be removed in the next step.
        resultItem.name = resultItem.coordDim.clone();
    }
}

// ??? TODO
// Originally detect dimCount by data[0]. Should we
// optimize it to only by sysDims and dimensions and encode.
// So only necessary dims will be initialized.
// But
// (1) custom series should be considered. where other dims
// may be visited.
// (2) sometimes user need to calculate bubble size or use visualMap
// on other dimensions besides coordSys needed.
// So, dims that is not used by system, should be shared in data store?
fn getDimCount(
    source: &Source,
    sysDims: &[CoordDimensionDefinition],
    dimsDef: &[DimensionDefinition],
    optDimCount: Option<usize>,
) -> usize {
    // Note that the result dimCount should not small than columns count
    // of data, otherwise `dataDimNameMap` checking will be incorrect.
    let dimCount = source
        .dimensionsDetectedCount
        .unwrap_or(1)
        .max(1)
        .max(sysDims.len())
        .max(dimsDef.len())
        .max(optDimCount.unwrap_or(0));
    sysDims.iter().filter_map(|item| item.dimsDef.as_ref()).fold(dimCount, |count, dims| count.max(dims.len()))
}

fn genCoordDimName(name: &Str, map: &mut HashSet<Str>, fromZero: bool) -> Str {
    let mut result = name.clone();
    if fromZero || map.contains(name) {
        let mut i = 0;
        loop {
            result = format!("{name}{i}").into();
            if !map.contains(&result) {
                break;
            }
            i += 1;
        }
    }
    map.insert(result.clone());
    result
}
