// Ported from echarts/src/data/SeriesData.ts — keep in sync with upstream

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use jsvalue::{Object, Str, Value};
use zrender::El;

use super::helper::dataProvider::DefaultDataProvider;
use super::helper::dataValueHelper::DataSanitizationFilter;
use super::helper::dimensionHelper::{summarizeDimensions, DimensionSummary};
use super::helper::linkSeriesData::{changeInjection, cloneShallowInjection, transferInjection, DataLink};
use super::helper::SeriesDataSchema;
use super::{
    createSourceFromSeriesDataOption, DataDiffMode, DataDiffer, DataStore, DataStoreDimensionDefine, DimValueGetter,
    OrdinalMeta, SeriesDimensionDefine, Source, INVALID_INDEX,
};
use crate::model::{ComponentModel, Model};
use crate::util::innerStore::setCommonECData;
use crate::util::model::{convertOptionIdName, isDataItemOption};
use crate::util::types::{DimensionLoose, DimensionType, SourceFormat};

// Use prefix to avoid index to be the same as otherIdList[idx],
// which will cause weird update animation.
const ID_PREFIX: &str = "e\0\0";

#[derive(Clone, Default)]
pub struct DataCalculationInfo {
    pub stackedDimension: Option<Str>,
    pub stackedByDimension: Option<Str>,
    pub isStackedByIndex: bool,
    pub stackedOverDimension: Option<Str>,
    pub stackResultDimension: Option<Str>,
    pub stackedOnSeries: Option<Weak<ComponentModel>>,
}

/// The `data` of `SeriesData['initData']`
pub enum InitData {
    Source(Rc<Source>),
    Store(Rc<DataStore>),
}

impl From<Rc<Source>> for InitData {
    fn from(source: Rc<Source>) -> Self {
        InitData::Source(source)
    }
}
impl From<Rc<DataStore>> for InitData {
    fn from(store: Rc<DataStore>) -> Self {
        InitData::Store(store)
    }
}
impl From<&Value> for InitData {
    fn from(data: &Value) -> Self {
        InitData::Source(createSourceFromSeriesDataOption(data))
    }
}

type OnDataChange = Rc<dyn Fn(&SeriesData)>;
type Extent = [f64; 2];
/// Shared by a data and its clones, so that all of them see what `appendData` adds.
type Shared<T> = RefCell<Rc<RefCell<T>>>;
/// A list with holes
type Names = Shared<Vec<Option<Str>>>;

pub struct SeriesData {
    /// Name of dimensions list of SeriesData.
    ///
    /// @caution Carefully use the index of this array.
    /// Because when DataStore is an extra high dimension(>30) dataset. We will only pick
    /// the used dimensions from DataStore to avoid performance issue.
    pub dimensions: Rc<Vec<Str>>,

    // Information of each data dimension, like data type.
    _dimInfos: Rc<HashMap<Str, Rc<SeriesDimensionDefine>>>,

    _schema: Option<Rc<SeriesDataSchema>>,

    pub hostModel: Weak<ComponentModel>,

    pub dataType: RefCell<Option<Str>>,

    /// Host graph (tree) if List is used to store graph nodes / edges (tree nodes), see `linkSeriesData`.
    pub(crate) _link: DataLink,

    _store: RefCell<Option<Rc<DataStore>>>,

    _nameList: Names,
    _idList: Names,

    // Global visual properties after visual coding
    _visual: RefCell<Object>,

    // Global layout properties.
    _layout: RefCell<Object>,

    // Item visual properties after visual coding
    _itemVisuals: RefCell<Vec<Object>>,

    // Item layout properties after layout
    _itemLayouts: RefCell<Vec<Value>>,

    // Graphic elements
    _graphicEls: RefCell<Vec<Option<El>>>,

    // key: dim, value: extent
    _approximateExtent: RefCell<HashMap<Str, Extent>>,

    _dimSummary: RefCell<Rc<DimensionSummary>>,

    _invertedIndicesMap: Shared<HashMap<Str, Vec<Option<usize>>>>,

    _calculationInfo: RefCell<DataCalculationInfo>,

    // Having detected that there is data item is non primitive type
    // (in type `OptionDataItemObject`).
    // Like `data: [ { value: xx, itemStyle: {...} }, ...]`
    // At present it only happen in `SOURCE_FORMAT_ORIGINAL`.
    pub hasItemOption: Cell<bool>,

    // id or name is used on dynamic data, mapping old and new items.
    // When generating id from name, avoid repeat.
    _nameRepeatCount: Shared<HashMap<Str, usize>>,
    _nameDimIdx: Option<usize>,
    _idDimIdx: Option<usize>,

    /// Is called with the new data after a method of upstream's `CHANGABLE_METHODS` and `DOWNSAMPLE_METHODS`.
    /// upstream: `wrapMethod` (the wrapping of `linkSeriesData` is called directly, see `_cloneForMapAndSample`)
    _onDataChange: OnceCell<OnDataChange>,

    /// The item model is passed through this before `getItemModel` returns it.
    /// upstream: `wrapMethod('getItemModel', …)`, which `transferProperties` carries over to clones
    _wrapItemModel: RefCell<Option<Rc<dyn Fn(Model, usize) -> Model>>>,
}

impl SeriesData {
    /// @param schema Dimensions should be concrete names like x, y, z, lng, lat, angle, radius
    pub fn new(schema: SeriesDataSchema, hostModel: Weak<ComponentModel>) -> SeriesData {
        let dimensions = schema.dimensions.clone();
        SeriesData::create(dimensions, Some(Rc::new(schema)), hostModel)
    }

    pub fn fromDimensions(mut dimensions: Vec<SeriesDimensionDefine>, hostModel: Weak<ComponentModel>) -> SeriesData {
        for (i, dimension) in dimensions.iter_mut().enumerate() {
            dimension.storeDimIndex = i;
        }
        SeriesData::create(dimensions, None, hostModel)
    }

    fn create(
        dimensions: Vec<SeriesDimensionDefine>,
        schema: Option<Rc<SeriesDataSchema>>,
        hostModel: Weak<ComponentModel>,
    ) -> SeriesData {
        let mut dimensionInfos = HashMap::new();
        let mut dimensionNames = Vec::new();
        let mut nameDimIdx = None;
        let mut idDimIdx = None;

        for mut dimensionInfo in dimensions {
            let dimensionName = dimensionInfo.name.clone().unwrap_or_default();
            dimensionInfo.type_.get_or_insert(DimensionType::Float);
            if dimensionInfo.coordDim.is_none() {
                dimensionInfo.coordDim = Some(dimensionName.clone());
                dimensionInfo.coordDimIndex = 0;
            }

            if dimensionInfo.otherDims.at("itemName").as_f64() == Some(0.0) {
                nameDimIdx = Some(dimensionInfo.storeDimIndex);
            }
            if dimensionInfo.otherDims.at("itemId").as_f64() == Some(0.0) {
                idDimIdx = Some(dimensionInfo.storeDimIndex);
            }

            dimensionNames.push(dimensionName.clone());
            dimensionInfos.insert(dimensionName, Rc::new(dimensionInfo));
        }

        SeriesData {
            dimensions: Rc::new(dimensionNames),
            _dimInfos: Rc::new(dimensionInfos),
            _schema: schema,
            hostModel,
            dataType: RefCell::default(),
            _link: DataLink::default(),
            _store: RefCell::default(),
            _nameList: RefCell::default(),
            _idList: RefCell::default(),
            _visual: RefCell::default(),
            _layout: RefCell::default(),
            _itemVisuals: RefCell::default(),
            _itemLayouts: RefCell::default(),
            _graphicEls: RefCell::default(),
            _approximateExtent: RefCell::default(),
            _dimSummary: RefCell::default(),
            _invertedIndicesMap: RefCell::default(),
            _calculationInfo: RefCell::default(),
            hasItemOption: Cell::new(false),
            _nameRepeatCount: RefCell::default(),
            _nameDimIdx: nameDimIdx,
            _idDimIdx: idDimIdx,
            _onDataChange: OnceCell::new(),
            _wrapItemModel: RefCell::default(),
        }
    }

    pub fn onDataChange(&self, callback: impl Fn(&SeriesData) + 'static) {
        let _ = self._onDataChange.set(Rc::new(callback));
    }

    /// upstream: `wrapMethod('getItemModel', …)`: the item model is passed through `wrap` from then on
    pub fn wrapItemModel(&self, wrap: impl Fn(Model, usize) -> Model + 'static) {
        self._wrapItemModel.replace(Some(Rc::new(wrap)));
    }

    fn _omittedSchema(&self) -> Option<&SeriesDataSchema> {
        self._schema.as_deref().filter(|schema| schema.isDimensionOmitted())
    }

    /// Get concrete dimension name by dimension name or dimension index.
    /// If input a dimension name, do not validate whether the dimension name exits.
    ///
    /// @caution
    /// @param dim Must make sure the dimension is `SeriesDimensionLoose`.
    /// Because only those dimensions will have auto-generated dimension names if not
    /// have a user-specified name, and other dimensions will get a return of null/undefined.
    ///
    /// @notice Because of this reason, should better use `getDimensionIndex` instead, for examples:
    /// ```js
    /// const val = data.getStore().get(data.getDimensionIndex(dim), dataIdx);
    /// ```
    ///
    /// @return Concrete dim name.
    pub fn getDimension(&self, dim: impl Into<DimensionLoose>) -> Option<Str> {
        let dim = dim.into();
        let Some(dimIdx) = self._recognizeDimIndex(&dim) else {
            return match dim {
                DimensionLoose::Name(name) => Some(name),
                _ => None,
            };
        };

        let Some(schema) = self._omittedSchema() else {
            return self.dimensions.get(dimIdx).cloned();
        };

        // Retrieve from series dimension definition because it probably contains
        // generated dimension name (like 'x', 'y').
        let defined = self._dimInfos.values().find(|dim| dim.storeDimIndex == dimIdx);
        match defined {
            Some(dim) => dim.name.clone(),
            None => schema.getSourceDimension(dimIdx)?.name.clone(),
        }
    }

    /// Get dimension index in data store. Return None if not found.
    /// Can be used to index value from getRawValue.
    pub fn getDimensionIndex(&self, dim: impl Into<DimensionLoose>) -> Option<usize> {
        let dim = dim.into();
        if let Some(dimIdx) = self._recognizeDimIndex(&dim) {
            return Some(dimIdx);
        }
        let DimensionLoose::Name(name) = dim else {
            return None;
        };
        match self._dimInfos.get(&name) {
            Some(dimInfo) => Some(dimInfo.storeDimIndex),
            None => self._omittedSchema()?.getSourceDimensionIndex(&name),
        }
    }

    /// The meanings of the input parameter `dim`:
    ///
    /// + If dim is a number (e.g., `1`), it means the index of the dimension.
    ///   For example, `getDimension(0)` will return 'x' or 'lng' or 'radius'.
    /// + If dim is a number-like string (e.g., `"1"`):
    ///     + If there is the same concrete dim name defined in `series.dimensions` or `dataset.dimensions`,
    ///       it means that concrete name.
    ///     + If not, it will be converted to a number, which means the index of the dimension.
    ///       (why? because of the backward compatibility. We have been tolerating number-like string in
    ///       dimension setting, although now it seems that it is not a good idea.)
    ///
    ///   For example, `visualMap[i].dimension: "1"` is the same meaning as `visualMap[i].dimension: 1`,
    ///   if no dimension name is defined as `"1"`.
    /// + If dim is a not-number-like string, it means the concrete dim name.
    ///   For example, it can be be default name `"x"`, `"y"`, `"z"`, `"lng"`, `"lat"`, `"angle"`, `"radius"`,
    ///   or customized in `dimensions` property of option like `"age"`.
    ///
    /// @return recognized `DimensionIndex`. Otherwise return null/undefined (means that dim is `DimensionName`).
    fn _recognizeDimIndex(&self, dim: &DimensionLoose) -> Option<usize> {
        let index = match dim {
            DimensionLoose::None => return None,
            DimensionLoose::Index(index) => *index,
            // If being a number-like string but not being defined as a dimension name.
            DimensionLoose::Name(name) => {
                let index = jsvalue::str_to_number(name);
                if index.is_nan()
                    || self._dimInfos.contains_key(name)
                    || self._omittedSchema().is_some_and(|schema| schema.getSourceDimensionIndex(name).is_some())
                {
                    return None;
                }
                index
            }
        };
        (index >= 0.0).then_some(index as usize)
    }

    /// Get type and calculation info of particular dimension
    /// @param dim
    ///        Dimension can be concrete names like x, y, z, lng, lat, angle, radius
    ///        Or a ordinal number. For example getDimensionInfo(0) will return 'x' or 'lng' or 'radius'
    pub fn getDimensionInfo(&self, dim: impl Into<DimensionLoose>) -> Option<Rc<SeriesDimensionDefine>> {
        self._dimInfos.get(&self.getDimension(dim)?).cloned()
    }

    pub fn getDimensionSummary(&self) -> Rc<DimensionSummary> {
        self._dimSummary.borrow().clone()
    }

    /// concrete dimension name list on coord.
    pub fn getDimensionsOnCoord(&self) -> Vec<Str> {
        self._dimSummary.borrow().dataDimsOnCoord.clone()
    }

    /// @return concrete data dim, the first one that is not extra. If not found, return null/undefined
    pub fn mapDimension(&self, coordDim: &str) -> Option<Str> {
        self._dimSummary.borrow().encodeFirstDimNotExtra.get(coordDim).cloned()
    }

    /// @param idx A coordDim may map to more than one data dim.
    pub fn mapDimensionAt(&self, coordDim: &str, idx: usize) -> Option<Str> {
        self._dimSummary.borrow().encode.get(coordDim)?.get(idx)?.clone()
    }

    pub fn mapDimensionsAll(&self, coordDim: &str) -> Vec<Str> {
        match coordDim {
            "defaultedLabel" => self._dimSummary.borrow().defaultedLabel.clone(),
            "defaultedTooltip" => self._dimSummary.borrow().defaultedTooltip.clone(),
            _ => {
                let summary = self._dimSummary.borrow();
                summary.encode.get(coordDim).map(|dims| dims.iter().flatten().cloned().collect()).unwrap_or_default()
            }
        }
    }

    pub fn getStore(&self) -> Rc<DataStore> {
        self._store.borrow().clone().expect("the data has been initialized")
    }

    /// Initialize from data
    /// @param data source or data or data store.
    /// @param nameList The name of a datum is used on data diff and
    ///        default label/tooltip.
    ///        A name can be specified in encode.itemName,
    ///        or dataItem.name (only for series option data),
    ///        or provided in nameList from outside.
    pub fn initData(&self, data: impl Into<InitData>, nameList: Vec<Option<Str>>, dimValueGetter: Option<DimValueGetter>) {
        let store = match data.into() {
            InitData::Store(store) => store,
            InitData::Source(source) => {
                let dimensionInfos = self.dimensions.iter().map(|dimName| DataStoreDimensionDefine {
                    type_: self._dimInfos[dimName].type_,
                    property: Some(dimName.clone()),
                    ..DataStoreDimensionDefine::default()
                });
                let provider = DefaultDataProvider::new(source, self.dimensions.len());
                Rc::new(DataStore::initData(provider, dimensionInfos.collect(), dimValueGetter))
            }
        };
        let count = store.count();
        self._store.replace(Some(store));

        // Reset
        self._nameList.replace(Rc::new(RefCell::new(nameList)));
        self._idList.replace(Rc::default());
        self._nameRepeatCount.replace(Rc::default());

        self._doInit(0, count);

        // Cache summary info for fast visit. See "dimensionHelper".
        // Needs to be initialized after store is prepared.
        let summary = summarizeDimensions(self, self._schema.clone());
        self._dimSummary.replace(Rc::new(summary));
    }

    /// Caution: Can be only called on raw data (before `this._indices` created).
    pub fn appendData(&self, data: &Value) {
        let [start, end] = self.getStore().appendData(data);
        self._doInit(start, end);
    }

    /// Caution: Can be only called on raw data (before `this._indices` created).
    /// This method does not modify `rawData` (`dataProvider`), but only
    /// add values to store.
    ///
    /// The final count will be increased by `Math.max(values.length, names.length)`.
    ///
    /// @param values That is the SourceType: 'arrayRows', like
    ///        [
    ///            [12, 33, 44],
    ///            [NaN, 43, 1],
    ///            ['-', 'asdf', 0]
    ///        ]
    ///        Each item is exactly corresponding to a dimension.
    pub fn appendValues(&self, values: &[Vec<Value>], names: &[Option<Str>]) {
        let [start, _] = self.getStore().appendValues(values, names.len());
        let shouldMakeIdFromName = self._shouldMakeIdFromName();

        self._updateOrdinalMeta();

        for (sourceIdx, name) in names.iter().enumerate() {
            let idx = start + sourceIdx;
            setAt(&self._nameList, idx, name.clone());
            if shouldMakeIdFromName {
                self._makeIdFromName(idx);
            }
        }
    }

    fn _updateOrdinalMeta(&self) {
        let store = self.getStore();
        for dimName in self.dimensions.iter() {
            let dimInfo = &self._dimInfos[dimName];
            if let Some(ordinalMeta) = &dimInfo.ordinalMeta {
                store.collectOrdinalMeta(dimInfo.storeDimIndex, ordinalMeta);
            }
        }
    }

    fn _shouldMakeIdFromName(&self) -> bool {
        self._idDimIdx.is_none() && self.getStore().getSource().sourceFormat != SourceFormat::TypedArray
    }

    fn _doInit(&self, start: usize, end: usize) {
        if start >= end {
            return;
        }

        let store = self.getStore();
        let provider = store.getProvider();

        self._updateOrdinalMeta();

        // Each data item is value
        // [1, 2]
        // 2
        // Bar chart, line chart which uses category axis
        // only gives the 'y' value. 'x' value is the indices of category
        // Use a tempValue to normalize the value to be a (x, y) value
        // If dataItem is {name: ...} or {id: ...}, it has highest priority.
        // This kind of ids and names are always stored `_nameList` and `_idList`.
        if !provider.pure {
            for idx in start..end {
                let dataItem = provider.getItem(idx);
                if !isDataItemOption(&dataItem) {
                    continue;
                }
                self.hasItemOption.set(true);
                let itemName = dataItem.get("name");
                if nameAt(&self._nameList, idx).is_none() && !itemName.is_nullish() {
                    setAt(&self._nameList, idx, convertOptionIdName(itemName));
                }
                let itemId = dataItem.get("id");
                if nameAt(&self._idList, idx).is_none() && !itemId.is_nullish() {
                    setAt(&self._idList, idx, convertOptionIdName(itemId));
                }
            }
        }

        if self._shouldMakeIdFromName() {
            for idx in start..end {
                self._makeIdFromName(idx);
            }
        }

        self._prepareInvertedIndex();
    }

    /// Optimize for the scenario that data is filtered by a given extent.
    /// Consider that if data amount is more than hundreds of thousand,
    /// extent calculation will cost more than 10ms and the cache will
    /// be erased because of the filtering.
    pub fn getApproximateExtent(&self, dim: &str, filter: Option<DataSanitizationFilter>) -> Extent {
        if let Some(extent) = self._approximateExtent.borrow().get(dim) {
            return *extent;
        }
        self._getDataExtent(dim, filter)
    }

    fn _getDataExtent(&self, dim: impl Into<DimensionLoose>, filter: Option<DataSanitizationFilter>) -> Extent {
        match self.getDimensionIndex(dim) {
            Some(dim) => self.getStore().getDataExtent(dim, filter),
            None => crate::util::model::initExtentForUnion(),
        }
    }

    /// NOTICE: `_approximateExtent` does not support filter. Callers must ensure the input extent
    /// to be handled by `scale.sanitizeExtent`.
    ///
    /// Calculate extent on a filtered data might be time consuming.
    /// Approximate extent is only used for: calculate extent of filtered data outside.
    pub fn setApproximateExtent(&self, extent: Extent, dim: impl Into<DimensionLoose>) {
        if let Some(dim) = self.getDimension(dim) {
            self._approximateExtent.borrow_mut().insert(dim, extent);
        }
    }

    pub fn getCalculationInfo(&self) -> std::cell::Ref<'_, DataCalculationInfo> {
        self._calculationInfo.borrow()
    }

    pub fn setCalculationInfo(&self, change: impl FnOnce(&mut DataCalculationInfo)) {
        change(&mut self._calculationInfo.borrow_mut());
    }

    /// @return Never be null/undefined. `number` will be converted to string. Because:
    /// In most cases, name is used in display, where returning a string is more convenient.
    /// In other cases, name is used in query (see `indexOfName`), where we can keep the
    /// rule that name `2` equals to name `'2'`.
    pub fn getName(&self, idx: usize) -> Str {
        let rawIndex = self.getRawIndex(idx);
        nameAt(&self._nameList, rawIndex)
            .or_else(|| self._getIdNameFromStore(self._nameDimIdx?, rawIndex))
            .unwrap_or_default()
    }

    fn _getCategory(&self, dimIdx: usize, idx: usize) -> Value {
        let store = self.getStore();
        let ordinal = store.getValue(dimIdx, idx);
        match store.getOrdinalMeta(dimIdx) {
            Some(ordinalMeta) => {
                ordinal.as_f64().and_then(|ordinal| ordinalMeta.categories.borrow().get(ordinal as usize).cloned()).into()
            }
            None => ordinal,
        }
    }

    /// @return Never null/undefined. `number` will be converted to string. Because:
    /// In all cases having encountered at present, id is used in making diff comparison, which
    /// are usually based on hash map. We can keep the rule that the internal id are always string
    /// (treat `2` is the same as `'2'`) to make the related logic simple.
    pub fn getId(&self, idx: usize) -> Str {
        self._getIdByRawIndex(self.getRawIndex(idx))
    }

    pub fn count(&self) -> usize {
        self.getStore().count()
    }

    /// Get value. Return NaN if idx is out of range (or if there is no such dimension).
    ///
    /// @notice Should better to use `data.getStore().get(dimIndex, dataIdx)` instead.
    pub fn get(&self, dim: &str, idx: usize) -> f64 {
        self._dimInfos.get(dim).map_or(f64::NAN, |dimInfo| self.getStore().get(dimInfo.storeDimIndex, idx))
    }

    /// @notice Should better to use `data.getStore().getByRawIndex(dimIndex, dataIdx)` instead.
    pub fn getByRawIndex(&self, dim: &str, rawIdx: usize) -> f64 {
        self._dimInfos.get(dim).map_or(f64::NAN, |dimInfo| self.getStore().getByRawIndex(dimInfo.storeDimIndex, rawIdx))
    }

    pub fn getIndices(&self) -> Rc<Vec<u32>> {
        self.getStore().getIndices()
    }

    pub fn getDataExtent(&self, dim: impl Into<DimensionLoose>) -> Extent {
        self._getDataExtent(dim, None)
    }

    pub fn getSum(&self, dim: impl Into<DimensionLoose>) -> f64 {
        self.getDimensionIndex(dim).map_or(0.0, |dim| self.getStore().getSum(dim))
    }

    pub fn getMedian(&self, dim: impl Into<DimensionLoose>) -> f64 {
        self.getDimensionIndex(dim).map_or(0.0, |dim| self.getStore().getMedian(dim))
    }

    /// Get value for multi dimensions.
    pub fn getValues(&self, dimensions: &[Str], idx: usize) -> Vec<Value> {
        let store = self.getStore();
        let value = |dim: &Str| match self.getDimensionIndex(dim) {
            Some(dim) => store.getValue(dim, idx),
            None => f64::NAN.into(),
        };
        dimensions.iter().map(value).collect()
    }

    /// `getValues` of all dimensions
    pub fn getAllValues(&self, idx: usize) -> Vec<Value> {
        self.getStore().getAllValues(idx)
    }

    /// If value is NaN. Including '-'
    /// Only check the coord dimensions.
    pub fn hasValue(&self, idx: usize) -> bool {
        let store = self.getStore();
        // Ordinal type originally can be string or number.
        // But when an ordinal type is used on coord, it can
        // not be string but only number. So we can also use isNaN.
        let hasValue = |dim: &Option<usize>| dim.is_some_and(|dim| !store.get(dim, idx).is_nan());
        self._dimSummary.borrow().dataDimIndicesOnCoord.iter().all(hasValue)
    }

    /// Retrieve the index with given name
    pub fn indexOfName(&self, name: &str) -> Option<usize> {
        (0..self.count()).find(|i| *self.getName(*i) == *name)
    }

    pub fn getRawIndex(&self, idx: usize) -> usize {
        self.getStore().getRawIndex(idx)
    }

    pub fn indexOfRawIndex(&self, rawIndex: usize) -> Option<usize> {
        self.getStore().indexOfRawIndex(rawIndex)
    }

    /// Only support the dimension which inverted index created.
    /// Do not support other cases until required.
    /// @param dim concrete dim
    /// @param value ordinal index
    /// @return rawIndex
    pub fn rawIndexOf(&self, dim: &str, value: f64) -> Option<usize> {
        let map = self._invertedIndicesMap.borrow();
        let map = map.borrow();
        let invertedIndices = map.get(dim)?;
        if value >= 0.0 && value.fract() == 0.0 { *invertedIndices.get(value as usize)? } else { None }
    }

    fn _dimIndices<D: Clone + Into<DimensionLoose>>(&self, dims: &[D]) -> Vec<usize> {
        // `usize::MAX`: no such dimension, its values are NaN
        dims.iter().map(|dim| self.getDimensionIndex(dim.clone()).unwrap_or(usize::MAX)).collect()
    }

    /// Data iteration. `cb` gets the values of `dims` and the index.
    pub fn each<D: Clone + Into<DimensionLoose>>(&self, dims: &[D], cb: impl FnMut(&[f64], usize)) {
        self.getStore().each(&self._dimIndices(dims), cb);
    }

    fn _changed(&self) {
        if let Some(onDataChange) = self._onDataChange.get() {
            onDataChange(self);
        }
    }

    /// Data filter
    pub fn filterSelf<D: Clone + Into<DimensionLoose>>(&self, dims: &[D], cb: impl FnMut(&[f64], usize) -> bool) {
        let store = self.getStore().filter(&self._dimIndices(dims), cb);
        self._store.replace(Some(store));
        self._changed();
        changeInjection(self);
    }

    /// Select data in range. (For optimization of filter)
    /// (Manually inline code, support 5 million data filtering in data zoom.)
    pub fn selectRange(&self, range: &[(Str, Extent)]) {
        let innerRange: Vec<_> =
            range.iter().filter_map(|(dim, extent)| Some((self.getDimensionIndex(dim)?, *extent))).collect();
        let store = self.getStore().selectRange(&innerRange);
        self._store.replace(Some(store));
        self._changed();
        changeInjection(self);
    }

    /// Data mapping to a new List with given dimensions
    pub fn map<D: Clone + Into<DimensionLoose>>(
        &self,
        dims: &[D],
        cb: impl FnMut(&[f64], usize, &mut Vec<f64>),
    ) -> Rc<SeriesData> {
        self._cloneForMapAndSample(self.getStore().map(&self._dimIndices(dims), cb))
    }

    /// !!Danger: used on stack dimension only.
    pub fn modify<D: Clone + Into<DimensionLoose>>(&self, dims: &[D], cb: impl FnMut(&[f64], usize, &mut Vec<f64>)) {
        // If do shallow clone here, if there are too many stacked series,
        // it still cost lots of memory, because `_store.dimensions` are not shared.
        // We should consider there probably be shallow clone happen in each series
        // in consequent filter/map.
        self.getStore().modify(&self._dimIndices(dims), cb);
    }

    fn _sampled(&self, store: Rc<DataStore>) -> Rc<SeriesData> {
        let list = self._cloneForMapAndSample(store);
        list._changed();
        list
    }

    /// Large data down sampling on given dimension
    /// @param sampleIndex Sample index for name and id
    pub fn downSample(
        &self,
        dimension: &str,
        rate: f64,
        sampleValue: impl Fn(&[f64]) -> f64,
        sampleIndex: impl Fn(&[f64], f64) -> usize,
    ) -> Rc<SeriesData> {
        let dim = self.getDimensionIndex(dimension).unwrap_or(usize::MAX);
        self._sampled(self.getStore().downSample(dim, rate, sampleValue, sampleIndex))
    }

    /// Large data down sampling using min-max
    pub fn minmaxDownSample(&self, valueDimension: &str, rate: f64) -> Rc<SeriesData> {
        let dim = self.getDimensionIndex(valueDimension).unwrap_or(usize::MAX);
        self._sampled(self.getStore().minmaxDownSample(dim, rate))
    }

    /// Large data down sampling using largest-triangle-three-buckets
    pub fn lttbDownSample(&self, valueDimension: &str, rate: f64) -> Rc<SeriesData> {
        let dim = self.getDimensionIndex(valueDimension).unwrap_or(usize::MAX);
        self._sampled(self.getStore().lttbDownSample(dim, rate))
    }

    pub fn getRawDataItem(&self, idx: usize) -> Value {
        self.getStore().getRawDataItem(idx)
    }

    /// Changes a raw data item in place, if it is one of the option. See `getRawDataItem`.
    pub fn updateRawDataItem(&self, idx: usize, change: impl FnOnce(&mut Object)) {
        self.getStore().updateRawDataItem(idx, change);
    }

    /// Get model of one data item.
    // TODO: Type of data item
    pub fn getItemModel(&self, idx: usize) -> Model {
        let dataItem = self.getRawDataItem(idx);
        let model = match self.hostModel.upgrade() {
            Some(hostModel) => Model::child(dataItem, &hostModel),
            None => Model::new(dataItem, None, Weak::new()),
        };
        let wrap = self._wrapItemModel.borrow().clone();
        match wrap {
            Some(wrap) => wrap(model, idx),
            None => model,
        }
    }

    /// Create a data differ
    pub fn diff(&self, otherList: Option<&SeriesData>) -> DataDiffer {
        let ids = |list: &SeriesData| list.getIndices().iter().map(|idx| list._getIdByRawIndex(*idx as usize)).collect();
        DataDiffer::new(otherList.map(ids).unwrap_or_default(), ids(self), DataDiffMode::OneToOne)
    }

    /// Get visual property.
    pub fn getVisual(&self, key: &str) -> Value {
        self._visual.borrow().at(key).clone()
    }

    /// Set visual property
    pub fn setVisual(&self, key: impl Into<Str>, val: impl Into<Value>) {
        self._visual.borrow_mut().set(key, val);
    }

    /// `setVisual` of several properties
    pub fn setVisuals(&self, kvObj: &Object) {
        self._visual.borrow_mut().extend(kvObj);
    }

    /// Changes an object that is a visual property (`style`).
    pub fn updateVisual(&self, key: &'static str, change: impl FnOnce(&mut Object)) {
        updateObject(&mut self._visual.borrow_mut(), key, change);
    }

    /// Get visual property of single data item
    pub fn getItemVisual(&self, idx: usize, key: &str) -> Value {
        match self._itemVisuals.borrow().get(idx).map(|visual| visual.at(key)) {
            Some(val) if !val.is_nullish() => val.clone(),
            // Use global visual property
            _ => self.getVisual(key),
        }
    }

    /// If exists visual property of single data item
    pub fn hasItemVisual(&self) -> bool {
        !self._itemVisuals.borrow().is_empty()
    }

    /// Changes a visual property of single data item that is an object, starting with the global one.
    /// upstream: `ensureUniqueItemVisual`, which returns the object
    // TODO: use key to save visual to reduce memory.
    pub fn updateItemVisual(&self, idx: usize, key: &'static str, change: impl FnOnce(&mut Object)) {
        let val = self.getItemVisual(idx, key);
        self.setItemVisual(idx, key, val);
        updateObject(&mut self._itemVisuals.borrow_mut()[idx], key, change);
    }

    /// Set visual property of single data item
    pub fn setItemVisual(&self, idx: usize, key: impl Into<Str>, value: impl Into<Value>) {
        self._withItemVisual(idx, |visual| visual.set(key, value));
    }

    /// `setItemVisual` of several properties
    pub fn setItemVisuals(&self, idx: usize, kvObject: &Object) {
        self._withItemVisual(idx, |visual| visual.extend(kvObject));
    }

    fn _withItemVisual(&self, idx: usize, change: impl FnOnce(&mut Object)) {
        let mut itemVisuals = self._itemVisuals.borrow_mut();
        if itemVisuals.len() <= idx {
            itemVisuals.resize_with(idx + 1, Object::new);
        }
        change(&mut itemVisuals[idx]);
    }

    /// Clear itemVisuals and list visual.
    pub fn clearAllVisual(&self) {
        self._visual.replace(Object::new());
        self._itemVisuals.replace(Vec::new());
    }

    /// Set layout property.
    pub fn setLayout(&self, key: impl Into<Str>, val: impl Into<Value>) {
        self._layout.borrow_mut().set(key, val);
    }

    /// Get layout property.
    pub fn getLayout(&self, key: &str) -> Value {
        self._layout.borrow().at(key).clone()
    }

    /// Get layout of single data item
    pub fn getItemLayout(&self, idx: usize) -> Value {
        self._itemLayouts.borrow().get(idx).cloned().unwrap_or_default()
    }

    /// Set layout of single data item
    pub fn setItemLayout(&self, idx: usize, layout: impl Into<Value>) {
        let mut itemLayouts = self._itemLayouts.borrow_mut();
        if itemLayouts.len() <= idx {
            itemLayouts.resize(idx + 1, Value::Undefined);
        }
        itemLayouts[idx] = layout.into();
    }

    /// upstream: `setItemLayout(idx, layout, true)`
    pub fn mergeItemLayout(&self, idx: usize, layout: &Object) {
        let mut merged = self.getItemLayout(idx).as_object().cloned().unwrap_or_default();
        merged.extend(layout);
        self.setItemLayout(idx, merged);
    }

    /// Clear all layout of single data item
    pub fn clearItemLayouts(&self) {
        self._itemLayouts.borrow_mut().clear();
    }

    /// Set graphic element relative to data. It can be set as null
    pub fn setItemGraphicEl(&self, idx: usize, el: Option<&El>) {
        if let Some(el) = el {
            let seriesIndex = self.hostModel.upgrade().map_or(0, |hostModel| hostModel.seriesIndex());
            setCommonECData(seriesIndex, self.dataType.borrow().clone(), idx, el);
        }
        // (It is a member named "-1" in upstream, so that a `highlight` with an unknown name finds it by accident.)
        if idx == INVALID_INDEX {
            return;
        }
        let mut graphicEls = self._graphicEls.borrow_mut();
        if graphicEls.len() <= idx {
            graphicEls.resize(idx + 1, None);
        }
        graphicEls[idx] = el.cloned();
    }

    pub fn getItemGraphicEl(&self, idx: usize) -> Option<El> {
        self._graphicEls.borrow().get(idx)?.clone()
    }

    pub fn eachItemGraphicEl(&self, mut cb: impl FnMut(&El, usize)) {
        let graphicEls = self._graphicEls.borrow().clone();
        for (idx, el) in graphicEls.iter().enumerate() {
            if let Some(el) = el {
                cb(el, idx);
            }
        }
    }

    /// Shallow clone a new list except visual and layout properties, and graph elements.
    /// New list only change the indices.
    pub fn cloneShallow(&self) -> Rc<SeriesData> {
        let list = self._cloneForMapAndSample(self.getStore());
        // Beyond transfer, additional features should be added to `cloneShallow`: see `linkSeriesData`.
        cloneShallowInjection(&list);
        list
    }

    /// upstream: `cloneShallow(list)`: `list`, a clone of this data, gets what has changed here since.
    pub fn cloneShallowTo(&self, list: &Rc<SeriesData>) {
        list.hasItemOption.set(self.hasItemOption.get());
        list._nameList.replace(self._nameList.borrow().clone());
        list._idList.replace(self._idList.borrow().clone());
        list._nameRepeatCount.replace(self._nameRepeatCount.borrow().clone());
        list._invertedIndicesMap.replace(self._invertedIndicesMap.borrow().clone());
        list._dimSummary.replace(self._dimSummary.borrow().clone());
        list._approximateExtent.replace(self._approximateExtent.borrow().clone());
        list._calculationInfo.replace(self._calculationInfo.borrow().clone());
        list._store.replace(Some(self.getStore()));
        transferInjection(self, list);
        cloneShallowInjection(list);
    }

    /// upstream: `cloneListForMapAndSample` and `transferProperties`, and the common part of the
    /// TRANSFERABLE_METHODS that `linkSeriesData` proxies
    fn _cloneForMapAndSample(&self, store: Rc<DataStore>) -> Rc<SeriesData> {
        // FIXME If needs stackedOn, value may already been stacked
        let list = Rc::new(SeriesData {
            dimensions: self.dimensions.clone(),
            _dimInfos: self._dimInfos.clone(),
            _schema: self._schema.clone(),
            hostModel: self.hostModel.clone(),
            dataType: self.dataType.clone(),
            _store: RefCell::new(Some(store)),
            _nameList: self._nameList.clone(),
            _idList: self._idList.clone(),
            _visual: RefCell::default(),
            _layout: RefCell::default(),
            _itemVisuals: RefCell::default(),
            _itemLayouts: RefCell::default(),
            _graphicEls: RefCell::default(),
            _approximateExtent: self._approximateExtent.clone(),
            _dimSummary: self._dimSummary.clone(),
            _invertedIndicesMap: self._invertedIndicesMap.clone(),
            _calculationInfo: self._calculationInfo.clone(),
            hasItemOption: self.hasItemOption.clone(),
            _nameRepeatCount: self._nameRepeatCount.clone(),
            _nameDimIdx: self._nameDimIdx,
            _idDimIdx: self._idDimIdx,
            _onDataChange: self._onDataChange.clone(),
            _wrapItemModel: self._wrapItemModel.clone(),
            _link: DataLink::default(),
        });
        transferInjection(self, &list);
        list
    }

    fn _prepareInvertedIndex(&self) {
        let store = self.getStore();
        for (dim, dimInfo) in self._dimInfos.iter() {
            // Currently, only dimensions that has ordinalMeta can create inverted indices.
            let Some(ordinalMeta) = dimInfo.ordinalMeta.as_ref().filter(|_| dimInfo.createInvertedIndices) else {
                continue;
            };
            let mut invertedIndices = vec![None; ordinalMeta.categories.borrow().len()];
            for i in 0..store.count() {
                // Only support the case that all values are distinct.
                let value = store.get(dimInfo.storeDimIndex, i);
                if value >= 0.0 && (value as usize) < invertedIndices.len() {
                    invertedIndices[value as usize] = Some(i);
                }
            }
            self._invertedIndicesMap.borrow().borrow_mut().insert(dim.clone(), invertedIndices);
        }
    }

    fn _getIdNameFromStore(&self, dimIdx: usize, idx: usize) -> Option<Str> {
        convertOptionIdName(&self._getCategory(dimIdx, idx))
    }

    /// @see the comment of `List['getId']`.
    fn _getIdByRawIndex(&self, rawIndex: usize) -> Str {
        nameAt(&self._idList, rawIndex)
            .or_else(|| self._getIdNameFromStore(self._idDimIdx?, rawIndex))
            .unwrap_or_else(|| format!("{ID_PREFIX}{rawIndex}").into())
    }

    fn _makeIdFromName(&self, idx: usize) {
        let mut name = nameAt(&self._nameList, idx);
        if let (None, Some(nameDimIdx)) = (&name, self._nameDimIdx) {
            name = self._getIdNameFromStore(nameDimIdx, idx);
            setAt(&self._nameList, idx, name.clone());
        }
        // (There is no `_idDimIdx` if this is called.)
        let Some(name) = name.filter(|_| nameAt(&self._idList, idx).is_none()) else {
            return;
        };
        let nameRepeatCount = self._nameRepeatCount.borrow();
        let mut nameRepeatCount = nameRepeatCount.borrow_mut();
        let nmCnt = nameRepeatCount.entry(name.clone()).or_insert(0);
        *nmCnt += 1;
        let id = if *nmCnt > 1 { format!("{name}__ec__{nmCnt}").into() } else { name };
        setAt(&self._idList, idx, Some(id));
    }

    /// The categories of a dimension
    pub fn getOrdinalMeta(&self, dim: &str) -> Option<Rc<OrdinalMeta>> {
        self.getDimensionInfo(dim)?.ordinalMeta.clone()
    }
}

fn nameAt(names: &Names, idx: usize) -> Option<Str> {
    names.borrow().borrow().get(idx)?.clone()
}

fn setAt(names: &Names, idx: usize, name: Option<Str>) {
    let names = names.borrow();
    let mut names = names.borrow_mut();
    if names.len() <= idx {
        names.resize(idx + 1, None);
    }
    names[idx] = name;
}

fn updateObject(visual: &mut Object, key: &'static str, change: impl FnOnce(&mut Object)) {
    if !visual.at(key).is_object() {
        visual.set(key, Object::new());
    }
    if let Some(object) = visual.get_mut(key).and_then(Value::object_mut) {
        change(object);
    }
}
