// Ported from echarts/src/data/helper/SeriesDataSchema.ts — keep in sync with upstream

use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::Str;

use crate::data::{
    shouldRetrieveDataByName, DataStoreDimensionDefine, DimensionDefinition, SeriesDimensionDefine, Source,
};
use crate::util::types::{DimensionType, SeriesLayoutBy};

pub struct StoreSchema {
    pub dimensions: Vec<DataStoreDimensionDefine>,
    pub hash: String,
}

/// Represents the dimension requirement of a series.
///
/// NOTICE:
/// When there are too many dimensions in dataset and many series, only the used dimensions
/// (i.e., used by coord sys and declared in `series.encode`) are add to `dimensionDefineList`.
/// But users may query data by other unused dimension names.
/// In this case, users can only query data if and only if they have defined dimension names
/// via ec option, so we provide `getDimensionIndexFromSource`, which only query them from
/// `source` dimensions.
#[derive(Debug)]
pub struct SeriesDataSchema {
    /// When there are too many dimensions, `dimensionDefineList` might only contain
    /// used dimensions.
    ///
    /// CAUTION:
    /// Should have been sorted by `storeDimIndex` asc.
    ///
    /// PENDING:
    /// The item can still be modified outsite.
    /// But MUST NOT add/remove item of this array.
    pub dimensions: Vec<SeriesDimensionDefine>,

    pub source: Rc<Source>,

    _fullDimCount: usize,
    _dimOmitted: bool,
}

impl SeriesDataSchema {
    pub fn new(
        source: Rc<Source>,
        dimensions: Vec<SeriesDimensionDefine>,
        fullDimensionCount: usize,
        dimensionOmitted: bool,
    ) -> SeriesDataSchema {
        SeriesDataSchema { dimensions, source, _fullDimCount: fullDimensionCount, _dimOmitted: dimensionOmitted }
    }

    pub fn isDimensionOmitted(&self) -> bool {
        self._dimOmitted
    }

    /// @caution Can only be used when `dimensionOmitted: true`.
    ///
    /// Get index by user defined dimension name (i.e., not internal generate name).
    /// That is, get index from `dimensionsDefine`.
    /// If no `dimensionsDefine`, or no name get, return None.
    pub fn getSourceDimensionIndex(&self, dimName: &str) -> Option<usize> {
        self.source.dimNameMap().get(dimName).copied()
    }

    /// @caution Can only be used when `dimensionOmitted: true`.
    ///
    /// Notice: may return `null`/`undefined` if user not specify dimension names.
    pub fn getSourceDimension(&self, dimIndex: usize) -> Option<&DimensionDefinition> {
        self.source.dimensionsDefine.as_ref()?.get(dimIndex)
    }

    pub fn makeStoreSchema(&self) -> StoreSchema {
        let dimCount = self._fullDimCount;
        let willRetrieveDataByName = shouldRetrieveDataByName(&self.source);
        let makeHashStrict = !shouldOmitUnusedDimensions(dimCount);

        // If source don't have dimensions or series don't omit unsed dimensions.
        // Generate from seriesDimList directly
        let mut dimHash = String::new();
        let mut dims = Vec::with_capacity(dimCount);
        let mut seriesDimIdx = 0;

        for fullDimIdx in 0..dimCount {
            let mut dim = DataStoreDimensionDefine::default();

            let seriesDimDef = self.dimensions.get(seriesDimIdx);
            // The list has been sorted by `storeDimIndex` asc.
            if let Some(seriesDimDef) = seriesDimDef.filter(|dim| dim.storeDimIndex == fullDimIdx) {
                dim.property = seriesDimDef.name.clone().filter(|_| willRetrieveDataByName);
                dim.type_ = seriesDimDef.type_;
                dim.ordinalMeta = seriesDimDef.ordinalMeta.clone();

                seriesDimIdx += 1;
            } else if let Some(sourceDimDef) = self.getSourceDimension(fullDimIdx) {
                dim.property = sourceDimDef.name.clone().filter(|_| willRetrieveDataByName);
                dim.type_ = sourceDimDef.type_;
            }

            // If retrieving data by index,
            //   use <index, type, ordinalMeta> to determine whether data can be shared.
            //   (Because in this case there might be no dimension name defined in dataset, but indices always exists).
            //   (Indices are always 0, 1, 2, ..., so we can ignore them to shorten the hash).
            // Otherwise if retrieving data by property name (like `data: [{aa: 123, bb: 765}, ...]`),
            //   use <property, type, ordinalMeta> in hash.
            if let Some(property) = &dim.property {
                // For data stack, we have make sure each series has its own dim on this store.
                // So we do not add property to hash to make sure they can share this store.
                if !seriesDimDef.is_some_and(|dim| dim.isCalculationCoord) {
                    if makeHashStrict {
                        // Use escape character '`' in case that property name contains '$'.
                        dimHash += &property.replace('`', "`1").replace('$', "`2");
                    } else {
                        // For better performance, when there are large dimensions, tolerant this defects that hardly meet.
                        dimHash += property;
                    }
                }
            }
            dimHash.push('$');
            dimHash.push(match dim.type_ {
                None | Some(DimensionType::Float) => 'f',
                Some(DimensionType::Int) => 'i',
                Some(DimensionType::Ordinal) => 'o',
                Some(DimensionType::Number) => 'n',
                Some(DimensionType::Time) => 't',
            });

            if let Some(ordinalMeta) = &dim.ordinalMeta {
                dimHash += &ordinalMeta.uid.to_string();
            }

            dimHash.push('$');
            dims.push(dim);
        }

        // Source from endpoint(usually series) will be read differently
        // when seriesLayoutBy or startIndex(which is affected by sourceHeader) are different.
        // So we use this three props as key.
        let layout = if self.source.seriesLayoutBy == SeriesLayoutBy::Row { "row" } else { "column" };
        StoreSchema { dimensions: dims, hash: format!("{layout}$${}$${dimHash}", self.source.startIndex) }
    }

    pub fn makeOutputDimensionNames(&self) -> Vec<Option<Str>> {
        let mut seriesDimIdx = 0;
        let name = |fullDimIdx| {
            // The list has been sorted by `storeDimIndex` asc.
            match self.dimensions.get(seriesDimIdx).filter(|dim| dim.storeDimIndex == fullDimIdx) {
                Some(seriesDimDef) => {
                    seriesDimIdx += 1;
                    seriesDimDef.name.clone().filter(|_| !seriesDimDef.isCalculationCoord)
                }
                None => self.getSourceDimension(fullDimIdx)?.name.clone(),
            }
        };
        (0..self._fullDimCount).map(name).collect()
    }

    pub fn appendCalculationDimension(&mut self, mut dimDef: SeriesDimensionDefine) {
        dimDef.isCalculationCoord = true;
        self.dimensions.push(dimDef);
        self._fullDimCount += 1;
        // If append dimension on a data store, consider the store
        // might be shared by different series, series dimensions not
        // really map to store dimensions.
        self._dimOmitted = true;
    }
}

pub fn createDimNameMap(dimsDef: &[DimensionDefinition]) -> HashMap<Str, usize> {
    let mut dataDimNameMap = HashMap::new();
    for (i, dim) in dimsDef.iter().enumerate() {
        if let Some(userDimName) = &dim.name {
            dataDimNameMap.entry(userDimName.clone()).or_insert(i);
        }
    }
    dataDimNameMap
}

pub fn shouldOmitUnusedDimensions(dimCount: usize) -> bool {
    dimCount > 30
}
