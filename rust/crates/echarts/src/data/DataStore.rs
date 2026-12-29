// Ported from echarts/src/data/DataStore.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use super::helper::dataProvider::DefaultDataProvider;
use super::helper::dataValueHelper::{parseDataValue, DataSanitizationFilter};
use super::{OrdinalMeta, Source};
use crate::util::model::initExtentForUnion;
use crate::util::number::asc;
use crate::util::types::{DimensionType, SourceFormat};

/// The raw index of an index that is out of range (-1 in upstream)
pub const INVALID_INDEX: usize = usize::MAX;

/// An index for a callback or an event, where `INVALID_INDEX` is -1
pub fn indexToValue(index: usize) -> Value {
    if index == INVALID_INDEX { Value::Num(-1.0) } else { index.into() }
}

/// Multi dimensional data store
#[derive(Clone)]
enum Chunk {
    Num(Vec<f64>),
    Int(Vec<i32>),
    /// Ordinal data type can be string or int
    Mixed(Vec<Value>),
}

impl Chunk {
    fn new(dimType: Option<DimensionType>, len: usize) -> Chunk {
        match dimType {
            Some(DimensionType::Ordinal) => Chunk::Mixed(vec![Value::Undefined; len]),
            Some(DimensionType::Int) => Chunk::Int(vec![0; len]),
            Some(DimensionType::Number) => Chunk::Num(vec![f64::NAN; len]),
            None | Some(DimensionType::Float | DimensionType::Time) => Chunk::Num(vec![0.0; len]),
        }
    }

    fn len(&self) -> usize {
        match self {
            Chunk::Num(list) => list.len(),
            Chunk::Int(list) => list.len(),
            Chunk::Mixed(list) => list.len(),
        }
    }

    fn resize(&mut self, len: usize) {
        match self {
            Chunk::Num(list) => list.resize(len, 0.0),
            Chunk::Int(list) => list.resize(len, 0),
            Chunk::Mixed(list) => list.resize(len, Value::Undefined),
        }
    }

    fn get(&self, idx: usize) -> f64 {
        match self {
            Chunk::Num(list) => list.get(idx).copied(),
            Chunk::Int(list) => list.get(idx).map(|n| *n as f64),
            Chunk::Mixed(list) => list.get(idx).map(Value::to_number),
        }
        .unwrap_or(f64::NAN)
    }

    fn getValue(&self, idx: usize) -> Value {
        match self {
            Chunk::Mixed(list) => list.get(idx).cloned().unwrap_or_default(),
            _ => self.get(idx).into(),
        }
    }

    fn set(&mut self, idx: usize, value: Value) {
        match self {
            Chunk::Num(list) => list[idx] = value.to_number(),
            Chunk::Int(list) => list[idx] = value.to_number() as i32,
            Chunk::Mixed(list) => list[idx] = value,
        }
    }
}

/// (dataItem, property, dataIndex, dimIndex)
/// `None` calls the default getter.
pub type DimValueGetter = Rc<dyn Fn(&Value, Option<&str>, usize, usize) -> Option<Value>>;

#[derive(Debug, Clone, Default)]
pub struct DataStoreDimensionDefine {
    /// Default to be float.
    pub type_: Option<DimensionType>,

    /// Only used in SOURCE_FORMAT_OBJECT_ROWS and SOURCE_FORMAT_KEYED_COLUMNS to retrieve value
    /// by "object property".
    /// For example, in `[{bb: 124, aa: 543}, ...]`, "aa" and "bb" is "object property".
    ///
    /// Deliberately name it as "property" rather than "name" to prevent it from been used in
    /// SOURCE_FORMAT_ARRAY_ROWS, because if it comes from series, it probably
    /// can not be shared by different series.
    pub property: Option<Str>,

    /// When using category axis.
    /// Category strings will be collected and stored in ordinalMeta.categories.
    /// And store will store the index of categories.
    pub ordinalMeta: Option<Rc<OrdinalMeta>>,

    /// Offset for ordinal parsing and collect
    pub ordinalOffset: usize,
}

type Extent = [f64; 2];
type SharedChunk = Rc<RefCell<Chunk>>;

/// Basically, DataStore API keep immutable.
pub struct DataStore {
    _chunks: RefCell<Vec<SharedChunk>>,

    _provider: Rc<DefaultDataProvider>,

    // It will not be calculated until needed.
    _rawExtent: RefCell<Vec<Extent>>,

    // structure:
    //  `const extentOnFilterOnDimension = this._extent[dim][extentFilterKey]`
    _extent: RefCell<HashMap<usize, Vec<(Option<DataSanitizationFilter>, Extent)>>>,

    // Indices stores the indices of data subset after filtered.
    // This data subset will be used in chart.
    _indices: RefCell<Option<Rc<Vec<u32>>>>,

    // Count after filtered.
    _count: Cell<usize>,
    _rawCount: Cell<usize>,

    _dimensions: Rc<RefCell<Vec<DataStoreDimensionDefine>>>,
    _dimValueGetter: Option<DimValueGetter>,

    _calcDimNameToIdx: RefCell<HashMap<Str, usize>>,
}

fn unionExtent(extent: &mut Extent, val: f64) {
    if val < extent[0] {
        extent[0] = val;
    }
    if val > extent[1] {
        extent[1] = val;
    }
}

impl DataStore {
    /// Initialize from data
    pub fn initData(
        provider: DefaultDataProvider,
        inputDimensions: Vec<DataStoreDimensionDefine>,
        dimValueGetter: Option<DimValueGetter>,
    ) -> DataStore {
        let end = provider.count();
        let store = DataStore {
            _chunks: RefCell::default(),
            _provider: Rc::new(provider),
            _rawExtent: RefCell::default(),
            _extent: RefCell::default(),
            _indices: RefCell::new(None),
            _count: Cell::new(0),
            _rawCount: Cell::new(0),
            _dimensions: Rc::new(RefCell::new(
                inputDimensions
                    .into_iter()
                    // Only pick these two props. Not leak other properties like orderMeta.
                    .map(|dim| DataStoreDimensionDefine {
                        type_: dim.type_,
                        property: dim.property,
                        ..DataStoreDimensionDefine::default()
                    })
                    .collect(),
            )),
            _dimValueGetter: dimValueGetter,
            _calcDimNameToIdx: RefCell::default(),
        };
        store._initDataFromProvider(0, end, false);
        store
    }

    pub fn getProvider(&self) -> &DefaultDataProvider {
        &self._provider
    }

    /// Caution: even when a `source` instance owned by a series, the created data store
    /// may still be shared by different sereis (the source hash does not use all `source`
    /// props, see `sourceManager`). In this case, the `source` props that are not used in
    /// hash (like `source.dimensionDefine`) probably only belongs to a certain series and
    /// thus should not be fetch here.
    pub fn getSource(&self) -> &Rc<Source> {
        self._provider.getSource()
    }

    /// @caution Only used in dataStack.
    pub fn ensureCalculationDimension(&self, dimName: &Str, type_: Option<DimensionType>) -> usize {
        let mut dimensions = self._dimensions.borrow_mut();
        let mut chunks = self._chunks.borrow_mut();
        let mut rawExtent = self._rawExtent.borrow_mut();
        let known = self._calcDimNameToIdx.borrow().get(dimName).copied();

        let calcDimIdx = known.unwrap_or(dimensions.len());
        if known.is_some() && dimensions[calcDimIdx].type_ == type_ {
            return calcDimIdx;
        }

        let dim = DataStoreDimensionDefine { type_, ..DataStoreDimensionDefine::default() };
        let chunk = Rc::new(RefCell::new(Chunk::new(type_, self._rawCount.get())));
        if known.is_some() {
            dimensions[calcDimIdx] = dim;
            chunks[calcDimIdx] = chunk;
            rawExtent[calcDimIdx] = initExtentForUnion();
        } else {
            dimensions.push(dim);
            chunks.push(chunk);
            rawExtent.push(initExtentForUnion());
            self._calcDimNameToIdx.borrow_mut().insert(dimName.clone(), calcDimIdx);
        }

        calcDimIdx
    }

    pub fn collectOrdinalMeta(&self, dimIdx: usize, ordinalMeta: &Rc<OrdinalMeta>) {
        let chunk = self._chunk(dimIdx);
        let (Some(chunk), Some(dim)) = (chunk, self._dimensions.borrow_mut().get_mut(dimIdx).map(std::mem::take)) else {
            return;
        };
        let mut chunk = chunk.borrow_mut();
        let mut dim = dim;

        let offset = dim.ordinalOffset;
        let len = chunk.len();
        let mut rawExtents = self._rawExtent.borrow_mut();

        if offset == 0 {
            // We need to reset the rawExtent if collect is from start.
            // Because this dimension may be guessed as number and calcuating a wrong extent.
            rawExtents[dimIdx] = initExtentForUnion();
        }

        // Parse from previous data offset. len may be changed after appendData
        for i in offset..len {
            // See also CATEGORY_AXIS_MODEL_DATA_IS_EMPTY_ARRAY.
            let val = ordinalMeta.parseAndCollect(&chunk.getValue(i));
            let number = val.to_number();
            chunk.set(i, val);
            if !number.is_nan() {
                unionExtent(&mut rawExtents[dimIdx], number);
            }
        }

        // A list of numbers takes less memory.
        if let Chunk::Mixed(list) = &*chunk {
            if list.iter().all(|value| value.as_f64().is_some()) {
                let numbers = list.iter().map(Value::to_number).collect();
                *chunk = Chunk::Num(numbers);
            }
        }

        dim.ordinalMeta = Some(ordinalMeta.clone());
        dim.ordinalOffset = len;
        dim.type_ = Some(DimensionType::Ordinal); // Force to be ordinal
        self._dimensions.borrow_mut()[dimIdx] = dim;
    }

    pub fn getOrdinalMeta(&self, dimIdx: usize) -> Option<Rc<OrdinalMeta>> {
        self._dimensions.borrow().get(dimIdx)?.ordinalMeta.clone()
    }

    pub fn getDimensionProperty(&self, dimIndex: usize) -> Option<Str> {
        self._dimensions.borrow().get(dimIndex)?.property.clone()
    }

    /// Caution: Can be only called on raw data (before `this._indices` created).
    pub fn appendData(&self, data: &Value) -> [usize; 2] {
        // appendData can only be called on raw data.
        debug_assert!(self._indices.borrow().is_none());

        let provider = &self._provider;
        let start = self.count();
        provider.appendData(data);
        let mut end = provider.count();
        if !provider.persistent {
            end += start;
        }

        if start < end {
            self._initDataFromProvider(start, end, true);
        }

        [start, end]
    }

    pub fn appendValues(&self, values: &[Vec<Value>], minFillLen: usize) -> [usize; 2] {
        let start = self.count();
        let end = start + values.len().max(minFillLen);
        let dimensions = self._dimensions.borrow();
        let mut rawExtent = self._rawExtent.borrow_mut();

        for (dimIdx, dim) in dimensions.iter().enumerate() {
            self._prepareStore(dimIdx, dim.type_, end, true);
            let chunks = self._chunks.borrow();
            let mut chunk = chunks[dimIdx].borrow_mut();
            for idx in start..end {
                // Store the data by dimensions
                let raw = values.get(idx - start).and_then(|values| values.get(dimIdx));
                let val = parseDataValue(raw.unwrap_or(jsvalue::undefined()), dim.type_);
                unionExtent(&mut rawExtent[dimIdx], val.to_number());
                chunk.set(idx, val);
            }
        }

        self._rawCount.set(end);
        self._count.set(end);

        [start, end]
    }

    fn _prepareStore(&self, dimIdx: usize, dimType: Option<DimensionType>, end: usize, append: bool) {
        let mut chunks = self._chunks.borrow_mut();
        if dimIdx == chunks.len() {
            chunks.push(Rc::new(RefCell::new(Chunk::new(dimType, end))));
        } else if append {
            let mut chunk = chunks[dimIdx].borrow_mut();
            // The numbers of a dimension with ordinalMeta are followed by raw values, see `collectOrdinalMeta`.
            if let (Some(DimensionType::Ordinal), Chunk::Num(list)) = (dimType, &*chunk) {
                let values = list.iter().map(|n| (*n).into()).collect();
                *chunk = Chunk::Mixed(values);
            }
            chunk.resize(end);
        } else {
            chunks[dimIdx] = Rc::new(RefCell::new(Chunk::new(dimType, end)));
        }
    }

    fn _initDataFromProvider(&self, start: usize, end: usize, append: bool) {
        let provider = &self._provider;
        let dimensions = self._dimensions.borrow().clone();
        let mut rawExtent = self._rawExtent.borrow_mut();

        for (i, dim) in dimensions.iter().enumerate() {
            if rawExtent.len() == i {
                rawExtent.push(initExtentForUnion());
            }
            self._prepareStore(i, dim.type_, end, append);
        }

        let chunks = self._chunks.borrow();
        let mut chunks: Vec<_> = chunks.iter().map(|chunk| chunk.borrow_mut()).collect();
        if provider.getSource().sourceFormat == SourceFormat::TypedArray {
            provider.fillStorage(start, end, |dim, idx, val| {
                chunks[dim].set(idx, val.into());
                unionExtent(&mut rawExtent[dim], val);
            });
        } else {
            for idx in start..end {
                // NOTICE: Try not to write things into dataItem
                let dataItem = provider.getItem(idx);
                // Each data item is value
                // [1, 2]
                // 2
                // Bar chart, line chart which uses category axis
                // only gives the 'y' value. 'x' value is the indices of category
                // Use a tempValue to normalize the value to be a (x, y) value

                // Store the data by dimensions
                for (dimIdx, dim) in dimensions.iter().enumerate() {
                    // PENDING NULL is empty or zero
                    let val = (self._dimValueGetter.as_ref())
                        .and_then(|getter| getter(&dataItem, dim.property.as_deref(), idx, dimIdx))
                        .unwrap_or_else(|| self.defaultDimValueGetter(&dataItem, dim, dimIdx));
                    unionExtent(&mut rawExtent[dimIdx], val.to_number());
                    chunks[dimIdx].set(idx, val);
                }
            }
        }

        if !provider.persistent {
            // Clean unused data if data source is typed array.
            provider.clean();
        }

        self._rawCount.set(end);
        self._count.set(end);
        // Reset data extent
        self._extent.borrow_mut().clear();
    }

    fn defaultDimValueGetter(&self, dataItem: &Value, dim: &DataStoreDimensionDefine, dimIndex: usize) -> Value {
        let value = match self.getSource().sourceFormat {
            SourceFormat::ObjectRows => dim.property.as_ref().map_or(jsvalue::undefined(), |key| dataItem.get(key)),
            SourceFormat::Original => {
                // Performance sensitive, do not use modelUtil.getDataItemValue.
                // If dataItem is an plain object with no value field, the let `value`
                // will be assigned with the object, but it will be tread correctly
                // in the `convertValue`.
                let value = match dataItem.get("value") {
                    value if value.is_nullish() => dataItem,
                    value => value,
                };
                // If value is a single number or something else not array.
                if value.is_array() { value.at(dimIndex) } else { value }
            }
            SourceFormat::TypedArray => return dataItem.at(dimIndex).clone(),
            _ => match dataItem.native::<Vec<f64>>() {
                Some(row) => return row.get(dimIndex).copied().unwrap_or(f64::NAN).into(),
                None => dataItem.at(dimIndex),
            },
        };
        parseDataValue(value, dim.type_)
    }

    pub fn count(&self) -> usize {
        self._count.get()
    }

    fn _chunk(&self, dim: usize) -> Option<SharedChunk> {
        self._chunks.borrow().get(dim).cloned()
    }

    /// Get value. Return NaN if idx is out of range.
    /// A string (of an ordinal dimension without ordinalMeta) is converted to a number, see `getValue`.
    pub fn get(&self, dim: usize, idx: usize) -> f64 {
        if idx >= self._count.get() {
            return f64::NAN;
        }
        self._chunks.borrow().get(dim).map_or(f64::NAN, |chunk| chunk.borrow().get(self.getRawIndex(idx)))
    }

    /// upstream: `get`, where the value can be a string
    pub fn getValue(&self, dim: usize, idx: usize) -> Value {
        if idx >= self._count.get() {
            return f64::NAN.into();
        }
        self.getValueByRawIndex(dim, self.getRawIndex(idx))
    }

    pub fn getValues(&self, dimensions: &[usize], idx: usize) -> Vec<Value> {
        dimensions.iter().map(|dim| self.getValue(*dim, idx)).collect()
    }

    /// `getValues` of all dimensions
    pub fn getAllValues(&self, idx: usize) -> Vec<Value> {
        // TODO get all from store?
        (0..self._dimensions.borrow().len()).map(|dim| self.getValue(dim, idx)).collect()
    }

    /// @param dim concrete dim
    pub fn getByRawIndex(&self, dim: usize, rawIdx: usize) -> f64 {
        self._chunks.borrow().get(dim).map_or(f64::NAN, |chunk| chunk.borrow().get(rawIdx))
    }

    pub fn getValueByRawIndex(&self, dim: usize, rawIdx: usize) -> Value {
        if rawIdx >= self._rawCount.get() {
            return f64::NAN.into();
        }
        self._chunks.borrow().get(dim).map_or(f64::NAN.into(), |chunk| chunk.borrow().getValue(rawIdx))
    }

    /// Get sum of data in one dimension
    pub fn getSum(&self, dim: usize) -> f64 {
        (0..self.count()).map(|i| self.get(dim, i)).filter(|value| !value.is_nan()).fold(0.0, |sum, value| sum + value)
    }

    /// Get median of data in one dimension
    pub fn getMedian(&self, dim: usize) -> f64 {
        // map all data of one dimension
        let mut dimDataArray: Vec<f64> =
            (0..self.count()).map(|i| self.get(dim, i)).filter(|value| !value.is_nan()).collect();

        // TODO
        // Use quick select?
        asc(&mut dimDataArray);
        let len = self.count();
        let at = |index: usize| dimDataArray.get(index).copied().unwrap_or(f64::NAN);
        // calculate median
        match len {
            0 => 0.0,
            _ if len % 2 == 1 => at((len - 1) / 2),
            _ => (at(len / 2) + at(len / 2 - 1)) / 2.0,
        }
    }

    /// Retrieve the index with given raw data index.
    pub fn indexOfRawIndex(&self, rawIndex: usize) -> Option<usize> {
        if rawIndex >= self._rawCount.get() {
            return None;
        }
        match &*self._indices.borrow() {
            None => Some(rawIndex),
            // Indices are ascending
            Some(indices) => indices[..self._count.get()].binary_search(&(rawIndex as u32)).ok(),
        }
    }

    /// The raw indices of the data
    pub fn getIndices(&self) -> Rc<Vec<u32>> {
        match &*self._indices.borrow() {
            Some(indices) if indices.len() == self._count.get() => indices.clone(),
            Some(indices) => Rc::new(indices[..self._count.get()].to_vec()),
            None => Rc::new((0..self._count.get() as u32).collect()),
        }
    }

    fn _withIndices(&self, newStore: DataStore, newIndices: Vec<u32>) -> Rc<DataStore> {
        // Set indices after filtered.
        let offset = newIndices.len();
        if offset < newStore.count() {
            newStore._indices.replace(Some(Rc::new(newIndices)));
        }
        newStore._count.set(offset);
        // Reset data extent
        newStore._extent.borrow_mut().clear();
        Rc::new(newStore)
    }

    /// [NOTICE]: Performance-sensitive for large data.
    ///
    /// `cb` gets the values of `dims` and the index.
    pub fn filter(self: &Rc<Self>, dims: &[usize], mut cb: impl FnMut(&[f64], usize) -> bool) -> Rc<DataStore> {
        if self.count() == 0 {
            return self.clone();
        }
        let newStore = self.clone_store(None, false);
        let mut newIndices = Vec::with_capacity(self.count());
        self.each(dims, |values, i| {
            if cb(values, i) {
                newIndices.push(self.getRawIndex(i) as u32);
            }
        });
        self._withIndices(newStore, newIndices)
    }

    /// Select data in range. (For optimization of filter)
    /// (Manually inline code, support 5 million data filtering in data zoom.)
    pub fn selectRange(self: &Rc<Self>, range: &[(usize, Extent)]) -> Rc<DataStore> {
        if self.count() == 0 || range.is_empty() {
            return self.clone();
        }
        let dims: Vec<usize> = range.iter().map(|(dim, _)| *dim).collect();
        self.filter(&dims, |values, _| {
            // NaN will not be filtered. Consider the case, in line chart, empty
            // value indicates the line should be broken. But for the case like
            // scatter plot, a data item with empty value will not be rendered,
            // but the axis extent may be effected if some other dim of the data
            // item has value. Fortunately it is not a significant negative effect.
            values.iter().zip(range).all(|(val, (_, [min, max]))| !(val < min || val > max))
        })
    }

    /// Data mapping to a new List with given dimensions
    ///
    /// `cb` gets the values of `dims` and the index, and adds the new values to its last argument
    /// (or nothing, if it does not change them).
    pub fn map(&self, dims: &[usize], cb: impl FnMut(&[f64], usize, &mut Vec<f64>)) -> Rc<DataStore> {
        // TODO only clone picked chunks.
        let target = self.clone_store(Some(dims), false);
        target.modify(dims, cb);
        Rc::new(target)
    }

    /// @caution Danger!! Only used in dataStack.
    pub fn modify(&self, dims: &[usize], mut cb: impl FnMut(&[f64], usize, &mut Vec<f64>)) {
        let mut rawExtent: Vec<Extent> = dims.iter().map(|_| initExtentForUnion()).collect();
        let mut retValue = Vec::with_capacity(dims.len());
        let chunks: Vec<_> = dims.iter().filter_map(|dim| self._chunk(*dim)).collect();
        self.each(dims, |values, dataIndex| {
            retValue.clear();
            cb(values, dataIndex, &mut retValue);
            let rawIndex = self.getRawIndex(dataIndex);
            for (i, val) in retValue.iter().enumerate() {
                chunks[i].borrow_mut().set(rawIndex, (*val).into());
                unionExtent(&mut rawExtent[i], *val);
            }
        });
        for (dim, extent) in dims.iter().zip(rawExtent) {
            self._rawExtent.borrow_mut()[*dim] = extent;
        }
    }

    fn _withSamples(target: DataStore, newIndices: Vec<u32>) -> Rc<DataStore> {
        target._count.set(newIndices.len());
        target._indices.replace(Some(Rc::new(newIndices)));
        Rc::new(target)
    }

    /// Large data down sampling using largest-triangle-three-buckets
    pub fn lttbDownSample(&self, valueDimension: usize, rate: f64) -> Rc<DataStore> {
        let target = self.clone_store(Some(&[valueDimension]), true);
        let len = self.count();
        let y_of = |rawIndex: usize| self.getByRawIndex(valueDimension, rawIndex);

        let frameSize = (1.0 / rate).floor() as usize;

        let mut currentRawIndex = self.getRawIndex(0);

        let mut newIndices = Vec::with_capacity((len.div_ceil(frameSize) + 2) * 2);

        // First frame use the first data.
        newIndices.push(currentRawIndex as u32);
        for i in (1..len.saturating_sub(1)).step_by(frameSize) {
            let nextFrameStart = (i + frameSize).min(len - 1);
            let nextFrameEnd = (i + frameSize * 2).min(len);

            let avgX = (nextFrameEnd + nextFrameStart) as f64 / 2.0;
            let mut avgY = 0.0;

            for idx in nextFrameStart..nextFrameEnd {
                let y = y_of(self.getRawIndex(idx));
                if !y.is_nan() {
                    avgY += y;
                }
            }
            avgY /= (nextFrameEnd - nextFrameStart) as f64;

            let frameStart = i;
            let frameEnd = (i + frameSize).min(len);

            let pointAX = i as f64 - 1.0;
            let pointAY = y_of(currentRawIndex);

            let mut maxArea = -1.0;

            let mut nextRawIndex = frameStart;

            let mut firstNaNIndex = None;
            let mut countNaN = 0;
            // Find a point from current frame that construct a triangle with largest area with previous selected point
            // And the average of next frame.
            for idx in frameStart..frameEnd {
                let rawIndex = self.getRawIndex(idx);
                let y = y_of(rawIndex);
                if y.is_nan() {
                    countNaN += 1;
                    firstNaNIndex.get_or_insert(rawIndex);
                    continue;
                }
                // Calculate triangle area over three buckets
                let area = ((pointAX - avgX) * (y - pointAY) - (pointAX - idx as f64) * (avgY - pointAY)).abs();
                if area > maxArea {
                    maxArea = area;
                    nextRawIndex = rawIndex; // Next a is this b
                }
            }

            if let Some(firstNaNIndex) = firstNaNIndex.filter(|_| countNaN < frameEnd - frameStart) {
                // Append first NaN point in every bucket.
                // It is necessary to ensure the correct order of indices.
                newIndices.push(firstNaNIndex.min(nextRawIndex) as u32);
                nextRawIndex = nextRawIndex.max(firstNaNIndex);
            }

            newIndices.push(nextRawIndex as u32);

            currentRawIndex = nextRawIndex; // This a is the next a (chosen b)
        }

        // First frame use the last data.
        newIndices.push(self.getRawIndex(len - 1) as u32);
        Self::_withSamples(target, newIndices)
    }

    /// Large data down sampling using min-max
    pub fn minmaxDownSample(&self, valueDimension: usize, rate: f64) -> Rc<DataStore> {
        let target = self.clone_store(Some(&[valueDimension]), true);
        let frameSize = (1.0 / rate).floor() as usize;
        let len = self.count();

        // Each frame results in 2 data points, one for min and one for max
        let mut newIndices = Vec::with_capacity(len.div_ceil(frameSize) * 2);

        for i in (0..len).step_by(frameSize) {
            let mut minIndex = i;
            let mut minValue = self.get(valueDimension, minIndex);
            let mut maxIndex = i;
            let mut maxValue = minValue;

            // Determine min and max within the current frame
            // (Handle final smaller frame)
            for idx in i..(i + frameSize).min(len) {
                let value = self.get(valueDimension, idx);
                if value < minValue {
                    minValue = value;
                    minIndex = idx;
                }
                if value > maxValue {
                    maxValue = value;
                    maxIndex = idx;
                }
            }

            // Set the order of the min and max values, based on their ordering in the frame
            let (first, second) = if minIndex < maxIndex { (minIndex, maxIndex) } else { (maxIndex, minIndex) };
            newIndices.push(self.getRawIndex(first) as u32);
            newIndices.push(self.getRawIndex(second) as u32);
        }

        Self::_withSamples(target, newIndices)
    }

    /// Large data down sampling on given dimension
    /// @param sampleIndex Sample index for name and id
    pub fn downSample(
        &self,
        dimension: usize,
        rate: f64,
        sampleValue: impl Fn(&[f64]) -> f64,
        sampleIndex: impl Fn(&[f64], f64) -> usize,
    ) -> Rc<DataStore> {
        let target = self.clone_store(Some(&[dimension]), true);
        let frameSize = (1.0 / rate).floor() as usize;
        let len = self.count();
        let mut rawExtentOnDim = initExtentForUnion();
        let mut newIndices = Vec::with_capacity(len.div_ceil(frameSize));

        if let Some(dimStore) = target._chunk(dimension) {
            let mut dimStore = dimStore.borrow_mut();
            for i in (0..len).step_by(frameSize) {
                // Last frame can be smaller
                let frameValues: Vec<f64> =
                    (i..(i + frameSize).min(len)).map(|idx| dimStore.get(self.getRawIndex(idx))).collect();
                let value = sampleValue(&frameValues);
                let sampleFrameIdx = self.getRawIndex((i + sampleIndex(&frameValues, value)).min(len - 1));
                // Only write value on the filtered data
                dimStore.set(sampleFrameIdx, value.into());
                unionExtent(&mut rawExtentOnDim, value);
                newIndices.push(sampleFrameIdx as u32);
            }
            target._rawExtent.borrow_mut()[dimension] = rawExtentOnDim;
        }

        Self::_withSamples(target, newIndices)
    }

    /// Data iteration. `cb` gets the values of `dims` and the index.
    pub fn each(&self, dims: &[usize], mut cb: impl FnMut(&[f64], usize)) {
        let mut values = vec![f64::NAN; dims.len()];
        for i in 0..self.count() {
            for (value, dim) in values.iter_mut().zip(dims) {
                *value = self.get(*dim, i);
            }
            cb(&values, i);
        }
    }

    pub fn getDataExtent(&self, dim: usize, filter: Option<DataSanitizationFilter>) -> Extent {
        // Make sure use concrete dim as cache name.
        let Some(dimData) = self._chunk(dim) else {
            return initExtentForUnion();
        };

        // Consider the most cases when using data zoom, `getDataExtent`
        // happened before filtering. We cache raw extent, which is not
        // necessary to be cleared and recalculated when restore data.
        if self._indices.borrow().is_none() && filter.is_none() {
            return self._rawExtent.borrow()[dim];
        }

        // NOTE:
        //  - In logarithm axis, zero should be excluded, therefore the `extent[0]` should be less or equal
        //    than the min positive data item, which requires the special handling here.
        //  - "Filter non-positive values for logarithm axis" can also be implemented in a data processor
        //    but that requires more complicated code to not break all streams under the current architecture,
        //    therefore we simply implement it here.
        //  - Performance is sensitive for large data, therefore inline filters rather than cb is used here.

        let mut cache = self._extent.borrow_mut();
        let dimExtentRecord = cache.entry(dim).or_default();
        if let Some((_, extent)) = dimExtentRecord.iter().find(|(key, _)| *key == filter) {
            return *extent;
        }

        let dimData = dimData.borrow();
        let mut extent = initExtentForUnion();
        for i in 0..self.count() {
            let value = dimData.get(self.getRawIndex(i));
            if filter.is_none_or(|filter| filter.passes(value)) {
                unionExtent(&mut extent, value);
            }
        }

        dimExtentRecord.push((filter, extent));
        extent
    }

    /// Get raw data index. `INVALID_INDEX` if it is out of range.
    pub fn getRawIndex(&self, idx: usize) -> usize {
        match &*self._indices.borrow() {
            None => idx,
            Some(indices) if idx < self._count.get() => indices[idx] as usize,
            Some(_) => INVALID_INDEX,
        }
    }

    /// Get raw data item
    pub fn getRawDataItem(&self, idx: usize) -> Value {
        let rawIdx = self.getRawIndex(idx);
        if !self._provider.persistent {
            return self._chunks.borrow().iter().map(|chunk| chunk.borrow().getValue(rawIdx)).collect::<Vec<_>>().into();
        }
        if rawIdx == INVALID_INDEX { Value::Undefined } else { self._provider.getItem(rawIdx) }
    }

    /// Changes a raw data item in place, if it is one of the option. See `getRawDataItem`.
    pub fn updateRawDataItem(&self, idx: usize, change: impl FnOnce(&mut Object)) {
        let rawIdx = self.getRawIndex(idx);
        if rawIdx != INVALID_INDEX {
            self._provider.updateItem(rawIdx, change);
        }
    }

    /// Clone shallow. (upstream: `clone`)
    ///
    /// @param clonedDims Determine which dims to clone. Will share the data if not specified.
    fn clone_store(&self, clonedDims: Option<&[usize]>, ignoreIndices: bool) -> DataStore {
        let chunks = self._chunks.borrow();
        let clone = |(i, chunk): (usize, &SharedChunk)| match clonedDims {
            Some(dims) if dims.contains(&i) => Rc::new(RefCell::clone(chunk)),
            // Not clone if dim is not picked.
            _ => chunk.clone(),
        };
        DataStore {
            _chunks: RefCell::new(chunks.iter().enumerate().map(clone).collect()),
            _provider: self._provider.clone(),
            _rawExtent: self._rawExtent.clone(),
            _extent: self._extent.clone(),
            _indices: RefCell::new(self._indices.borrow().clone().filter(|_| !ignoreIndices)),
            _count: self._count.clone(),
            _rawCount: self._rawCount.clone(),
            _dimensions: self._dimensions.clone(),
            _dimValueGetter: self._dimValueGetter.clone(),
            _calcDimNameToIdx: RefCell::default(),
        }
    }
}
