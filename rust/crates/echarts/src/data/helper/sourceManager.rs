// Ported from echarts/src/data/helper/sourceManager.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use jsvalue::Value;

use super::dataProvider::DefaultDataProvider;
use super::sourceHelper::{queryDatasetUpstreamDatasetModels, querySeriesUpstreamDatasetModel};
use super::transform::applyDataTransform;
use super::SeriesDataSchema;
use crate::data::{
    cloneSourceShallow, createSource, isTypedArray, DataStore, DataStoreDimensionDefine, Source, SourceMetaRawOption,
};
use crate::model::ComponentModel;
use crate::util::log::log;
use crate::util::types::SourceFormat;

/// `[REQUIREMENT_MEMO]`:
/// (0) `metaRawOption` means `dimensions`/`sourceHeader`/`seriesLayoutBy` in raw option.
/// (1) Keep support the feature: `metaRawOption` can be specified both on `series` and
/// `root-dataset`. Them on `series` has higher priority.
/// (2) Do not support to set `metaRawOption` on a `non-root-dataset`, because it might
/// confuse users: whether those props indicate how to visit the upstream source or visit
/// the transform result source, and some transforms has nothing to do with these props,
/// and some transforms might have multiple upstream.
/// (3) Transforms should specify `metaRawOption` in each output, just like they can be
/// declared in `root-dataset`.
/// (4) At present only support visit source in `SERIES_LAYOUT_BY_COLUMN` in transforms.
/// That is for reducing complexity in transforms.
/// PENDING: Whether to provide transposition transform?
///
/// `[IMPLEMENTAION_MEMO]`:
/// "sourceVisitConfig" are calculated from `metaRawOption` and `data`.
/// They will not be calculated until `source` is about to be visited (to prevent from
/// duplicate calcuation). `source` is visited only in series and input to transforms.
///
/// `[DIMENSION_INHERIT_RULE]`:
/// By default the dimensions are inherited from ancestors, unless a transform return
/// a new dimensions definition.
/// Consider the case:
/// ```js
/// dataset: [{
///     source: [ ['Product', 'Sales', 'Prise'], ['Cookies', 321, 44.21], ...]
/// }, {
///     transform: { type: 'filter', ... }
/// }]
/// dataset: [{
///     dimension: ['Product', 'Sales', 'Prise'],
///     source: [ ['Cookies', 321, 44.21], ...]
/// }, {
///     transform: { type: 'filter', ... }
/// }]
/// ```
/// The two types of option should have the same behavior after transform.
///
///
/// `[SCENARIO]`:
/// (1) Provide source data directly:
/// ```js
/// series: {
///     encode: {...},
///     dimensions: [...]
///     seriesLayoutBy: 'row',
///     data: [[...]]
/// }
/// ```
/// (2) Series refer to dataset.
/// ```js
/// series: [{
///     encode: {...}
///     // Ignore datasetIndex means `datasetIndex: 0`
///     // and the dimensions defination in dataset is used
/// }, {
///     encode: {...},
///     seriesLayoutBy: 'column',
///     datasetIndex: 1
/// }]
/// ```
/// (3) dataset transform
/// ```js
/// dataset: [{
///     source: [...]
/// }, {
///     source: [...]
/// }, {
///     // By default from 0.
///     transform: { type: 'filter', config: {...} }
/// }, {
///     // Piped.
///     transform: [
///         { type: 'filter', config: {...} },
///         { type: 'sort', config: {...} }
///     ]
/// }, {
///     id: 'regressionData',
///     fromDatasetIndex: 1,
///     // Third-party transform
///     transform: { type: 'ecStat:regression', config: {...} }
/// }, {
///     // retrieve the extra result.
///     id: 'regressionFormula',
///     fromDatasetId: 'regressionData',
///     fromTransformResult: 1
/// }]
/// ```
pub struct SourceManager {
    // Currently only datasetModel can host `transform`
    _sourceHost: Weak<ComponentModel>,

    // Cached source. Do not repeat calculating if not dirty.
    _sourceList: RefCell<Vec<Rc<Source>>>,

    /// Of the main source
    _storeList: RefCell<HashMap<String, Rc<DataStore>>>,

    // version sign of each upstream source manager.
    _upstreamSignList: RefCell<Vec<String>>,

    _versionSignBase: Cell<u32>,

    _dirty: Cell<bool>,
}

impl SourceManager {
    pub fn new(sourceHost: &Rc<ComponentModel>) -> SourceManager {
        SourceManager {
            _sourceHost: Rc::downgrade(sourceHost),
            _sourceList: RefCell::default(),
            _storeList: RefCell::default(),
            _upstreamSignList: RefCell::default(),
            _versionSignBase: Cell::new(0),
            _dirty: Cell::new(true),
        }
    }

    fn host(&self) -> Rc<ComponentModel> {
        self._sourceHost.upgrade().expect("the source manager belongs to the model")
    }

    /// Mark dirty.
    pub fn dirty(&self) {
        self._setLocalSource(Vec::new(), Vec::new());
        self._storeList.borrow_mut().clear();
        self._dirty.set(true);
    }

    fn _setLocalSource(&self, sourceList: Vec<Rc<Source>>, upstreamSignList: Vec<String>) {
        self._sourceList.replace(sourceList);
        self._upstreamSignList.replace(upstreamSignList);
        self._versionSignBase.set(self._versionSignBase.get().wrapping_add(1));
    }

    /// For detecting whether the upstream source is dirty, so that
    /// the local cached source (in `_sourceList`) should be discarded.
    fn _getVersionSign(&self) -> String {
        format!("{}_{}", self.host().uid, self._versionSignBase.get())
    }

    /// Always return a source instance. Otherwise throw error.
    pub fn prepareSource(&self) {
        // For the case that call `setOption` multiple time but no data changed,
        // cache the result source to prevent from repeating transform.
        if self._isDirty() {
            self._createSource();
            self._dirty.set(false);
        }
    }

    fn _createSource(&self) {
        self._setLocalSource(Vec::new(), Vec::new());

        let sourceHost = self.host();
        let upSourceMgrList = self._getUpstreamSourceManagers();

        let (resultSourceList, upstreamSignList) = if sourceHost.isSeries() {
            // Has upstream dataset
            let upSource = upSourceMgrList.first().and_then(|upSourceMgr| {
                upSourceMgr.prepareSource();
                upSourceMgr.getSource(0)
            });
            let (data, sourceFormat) = match &upSource {
                Some(upSource) => (upSource.data.borrow().clone(), upSource.sourceFormat),
                // Series data is from own.
                None => {
                    let data = sourceHost.getIgnoreParent("data");
                    let sourceFormat =
                        if isTypedArray(&data) { SourceFormat::TypedArray } else { SourceFormat::Original };
                    (data, sourceFormat)
                }
            };
            let upstreamSignList = upSourceMgrList.first().map(|mgr| mgr._getVersionSign()).into_iter().collect();

            // See [REQUIREMENT_MEMO], merge settings on series and parent dataset if it is root.
            let newMetaRawOption = self._getSourceMetaRawOption();
            let upMetaRawOption = upSource.and_then(|source| source.metaRawOption.clone()).unwrap_or_default();
            let seriesLayoutBy =
                newMetaRawOption.seriesLayoutBy.or(upMetaRawOption.seriesLayoutBy.clone()).or_falsy(Value::Null);
            let sourceHeader = newMetaRawOption.sourceHeader.or(upMetaRawOption.sourceHeader.clone());
            // Note here we should not use `upSource.dimensionsDefine`. Consider the case:
            // `upSource.dimensionsDefine` is detected by `seriesLayoutBy: 'column'`,
            // but series need `seriesLayoutBy: 'row'`.
            let dimensions = newMetaRawOption.dimensions.or(upMetaRawOption.dimensions);

            // We share source with dataset as much as possible
            // to avoid extra memory cost of high dimensional data.
            let needsCreateSource = !seriesLayoutBy.strict_eq(&upMetaRawOption.seriesLayoutBy)
                || sourceHeader.truthy() != upMetaRawOption.sourceHeader.truthy()
                || dimensions.truthy();
            let metaRawOption = SourceMetaRawOption { seriesLayoutBy, sourceHeader, dimensions };
            let resultSourceList =
                if needsCreateSource { vec![createSource(&data, metaRawOption, Some(sourceFormat))] } else { Vec::new() };
            (resultSourceList, upstreamSignList)
        } else {
            // Has upstream dataset.
            if !upSourceMgrList.is_empty() {
                self._applyTransform(&upSourceMgrList)
            }
            // Is root dataset.
            else {
                let sourceData = sourceHost.getIgnoreParent("source");
                (vec![createSource(&sourceData, self._getSourceMetaRawOption(), None)], Vec::new())
            }
        };

        self._setLocalSource(resultSourceList, upstreamSignList);
    }

    fn _applyTransform(&self, upMgrList: &[Rc<SourceManager>]) -> (Vec<Rc<Source>>, Vec<String>) {
        let datasetModel = self.host();
        let transformOption = datasetModel.getIgnoreParent("transform");
        let fromTransformResult = datasetModel.getIgnoreParent("fromTransformResult").as_f64();

        let mut upSourceList = Vec::new();
        let mut upstreamSignList = Vec::new();
        for upMgr in upMgrList {
            upMgr.prepareSource();
            upSourceList.push(upMgr.getSource(fromTransformResult.unwrap_or(0.0) as usize));
            upstreamSignList.push(upMgr._getVersionSign());
        }

        let applied = if fromTransformResult.is_some() && upMgrList.len() != 1 {
            Err("When using `fromTransformResult`, there should be only one upstream dataset".to_string())
        } else {
            match (upSourceList.into_iter().collect::<Option<Vec<_>>>(), fromTransformResult) {
                (None, _) => Err(format!(
                    "Can not retrieve result by `fromTransformResult`: {}",
                    datasetModel.getIgnoreParent("fromTransformResult").to_js_string()
                )),
                (Some(upSourceList), _) if transformOption.truthy() => {
                    applyDataTransform(&transformOption, upSourceList, datasetModel.componentIndex)
                }
                (Some(upSourceList), _) => Ok(vec![cloneSourceShallow(&upSourceList[0])]),
            }
        };

        // (Upstream throws the error.)
        let sourceList = applied.unwrap_or_else(|error| {
            log(&error);
            vec![createSource(&Vec::<Value>::new().into(), SourceMetaRawOption::default(), None)]
        });

        (sourceList, upstreamSignList)
    }

    fn _isDirty(&self) -> bool {
        if self._dirty.get() {
            return true;
        }

        // All sourceList is from the some upstream.
        let upSourceMgrList = self._getUpstreamSourceManagers();
        let upstreamSignList = self._upstreamSignList.borrow();
        upSourceMgrList.iter().enumerate().any(|(i, upSrcMgr)| {
            // Consider the case that there is ancestor diry, call it recursively.
            // The performance is probably not an issue because usually the chain is not long.
            upSrcMgr._isDirty() || upstreamSignList.get(i) != Some(&upSrcMgr._getVersionSign())
        })
    }

    /// The sources that are not shared with an upstream dataset
    pub fn localSources(&self) -> Vec<Rc<Source>> {
        self._sourceList.borrow().clone()
    }

    /// @param sourceIndex 0 means "main source".
    ///                    In most cases there is only one source.
    pub fn getSource(&self, sourceIndex: usize) -> Option<Rc<Source>> {
        if let Some(source) = self._sourceList.borrow().get(sourceIndex) {
            return Some(source.clone());
        }
        // Series may share source instance with dataset.
        self._getUpstreamSourceManagers().first()?.getSource(sourceIndex)
    }

    /// Get a data store which can be shared across series.
    /// Only available for series.
    ///
    /// @param seriesDimRequest Dimensions that are generated in series.
    ///        Should have been sorted by `storeDimIndex` asc.
    pub fn getSharedDataStore(&self, seriesDimRequest: &SeriesDataSchema) -> Rc<DataStore> {
        let schema = seriesDimRequest.makeStoreSchema();
        self._innerGetDataStore(schema.dimensions, &seriesDimRequest.source, &schema.hash)
    }

    fn _innerGetDataStore(
        &self,
        storeDims: Vec<DataStoreDimensionDefine>,
        seriesSource: &Rc<Source>,
        sourceReadKey: &str,
    ) -> Rc<DataStore> {
        // TODO Can use other sourceIndex?
        if let Some(cachedStore) = self._storeList.borrow().get(sourceReadKey) {
            return cachedStore.clone();
        }

        let upSourceMgr = self._getUpstreamSourceManagers().into_iter().next().filter(|_| self.host().isSeries());
        let cachedStore = match upSourceMgr {
            Some(upSourceMgr) => upSourceMgr._innerGetDataStore(storeDims, seriesSource, sourceReadKey),
            None => {
                // Always create store from source of series.
                let provider = DefaultDataProvider::new(seriesSource.clone(), storeDims.len());
                Rc::new(DataStore::initData(provider, storeDims, None))
            }
        };
        self._storeList.borrow_mut().insert(sourceReadKey.to_string(), cachedStore.clone());
        cachedStore
    }

    /// PENDING: Is it fast enough?
    /// If no upstream, return empty array.
    fn _getUpstreamSourceManagers(&self) -> Vec<Rc<SourceManager>> {
        // Always get the relationship from the raw option.
        // Do not cache the link of the dependency graph, so that
        // there is no need to update them when change happens.
        let sourceHost = self.host();
        let datasetModels = if sourceHost.isSeries() {
            querySeriesUpstreamDatasetModel(&sourceHost).into_iter().collect()
        } else if isUpstreamCyclic(&sourceHost) {
            Vec::new()
        } else {
            queryDatasetUpstreamDatasetModels(&sourceHost)
        };
        datasetModels.iter().map(|datasetModel| datasetModel.getSourceManager()).collect()
    }

    fn _getSourceMetaRawOption(&self) -> SourceMetaRawOption {
        let sourceHost = self.host();
        // See [REQUIREMENT_MEMO], `non-root-dataset` do not support them.
        if !sourceHost.isSeries() && !self._getUpstreamSourceManagers().is_empty() {
            return SourceMetaRawOption::default();
        }
        SourceMetaRawOption {
            seriesLayoutBy: sourceHost.getIgnoreParent("seriesLayoutBy"),
            sourceHeader: sourceHost.getIgnoreParent("sourceHeader"),
            dimensions: sourceHost.getIgnoreParent("dimensions"),
        }
    }
}

/// Whether a dataset reads from itself. Upstream recurses then until it throws, which would end the app here. It takes only
/// `dataset: {source: [...], transform: {...}}`: without `fromDatasetIndex` a transform reads the first dataset.
fn isUpstreamCyclic(datasetModel: &Rc<ComponentModel>) -> bool {
    let mut visited = vec![datasetModel.clone()];
    // There is at most one upstream dataset.
    while let Some(next) = queryDatasetUpstreamDatasetModels(&visited[visited.len() - 1]).into_iter().next() {
        if visited.iter().any(|model| Rc::ptr_eq(model, &next)) {
            log("A dataset reads from itself. Set `fromDatasetIndex` or `fromDatasetId` for its `transform`.");
            return true;
        }
        visited.push(next);
    }
    false
}
