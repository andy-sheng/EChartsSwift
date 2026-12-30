// Ported from echarts/src/coord/axisStatistics.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::Str;

use super::axisStatisticsMetricsImpl::metricLiPosMinGapImpl;
use super::Axis;
use crate::core::{registerProcessor, StageHandler, PRIORITY_PROCESSOR_AXIS_STATISTICS};
use crate::model::{GlobalModel, SeriesModel};
use crate::util::cycleCache::{getCachePerECFullUpdate, getCachePerECPrepare};

// Ensure that it never appears in internal generated uid and pre-defined coordSysType.
pub const AXIS_STAT_KEY_DELIMITER: &str = "|&";

/// A map in the order of insertion with few entries
type SmallMap<T> = Vec<(Str, T)>;

fn find<'a, T>(map: &'a SmallMap<T>, key: &str) -> Option<&'a T> {
    map.iter().find(|(name, _)| **name == *key).map(|(_, value)| value)
}

fn findOrInsert<'a, T: Default>(map: &'a mut SmallMap<T>, key: &Str) -> &'a mut T {
    let index = map.iter().position(|(name, _)| name == key).unwrap_or_else(|| {
        map.push((key.clone(), T::default()));
        map.len() - 1
    });
    &mut map[index].1
}

/// upstream: `ecModelCacheFullUpdateInner`
#[derive(Default)]
struct FullUpdateCache {
    // It stores all <axis, series> pairs, aggregated by axis, based on which axis scale extent is calculated.
    // NOTICE: series that has been filtered out are included.
    // It is unrelated to `AxisStatKeyedClient`.
    axSer: RefCell<SmallMap<Vec<Rc<SeriesModel>>>>,

    // AxisStatKey based statistics records.
    // Only `AxisStatKeyedClient` concerned <axis, series> pairs are collected, based on which
    // statistics are calculated.
    keyed: RefCell<SmallMap<SmallMap<Option<Rc<AxisStatPerKeyPerAxis>>>>>,
    // `keys` is only used to quick travel.
    keys: RefCell<SmallMap<Vec<Str>>>,
}

pub struct AxisStatPerKeyPerAxis {
    pub axis: Rc<Axis>,

    // This is series use this axis as base axis and need to be laid out.
    // The order is determined by the client and must be respected.
    // Never be length === 0;
    // series filtered out is included.
    pub sers: RefCell<Vec<Rc<SeriesModel>>>,

    /// Minimal positive gap of values (in the linear space) of all relevant series (e.g. per `BaseBarSeriesSubType`)
    /// on this axis.
    ///
    /// Can only be a positive number rather than zero, or LINEAR_POSITIVE_MIN_GAP_NO_VALID_VALUE or
    /// LINEAR_POSITIVE_MIN_GAP_SINGLE_VALID_VALUE if a positive min gap can not be calculated.
    /// Be `None` if this metric is not required.
    pub liPosMinGap: Cell<Option<f64>>,

    // metrics corresponds to this record.
    pub metrics: AxisStatMetrics,
}

// In this case, there are one or multiple valid data value but all the same.
pub const LINEAR_POSITIVE_MIN_GAP_SINGLE_VALID_VALUE: f64 = -2.0;
pub const LINEAR_POSITIVE_MIN_GAP_NO_VALID_VALUE: f64 = -1.0;

/// upstream: `ecModelCachePrepareInner`
#[derive(Default)]
struct PrepareCache {
    keyed: RefCell<SmallMap<SmallMap<Rc<AxisStatECPrepareCachePerKeyPerAxis>>>>,
}

#[derive(Default)]
pub struct AxisStatECPrepareCachePerKeyPerAxis {
    pub liPosMinGap: Cell<Option<f64>>,
    // Used for cache validity.
    pub serUids: RefCell<Option<Vec<Str>>>,
}

#[derive(Clone)]
pub struct AxisStatKeyedClient {
    // A key for retrieving result.
    pub key: Str,

    // Only the specific `seriesType` is covered.
    pub seriesType: &'static str,
    // `true` by default - the <axis, series> pair is collected only if series's base axis is that axis.
    pub baseAxis: bool,
    // `None` by default - all coordinate systems are covered.
    pub coordSysType: Option<&'static str>,

    pub getMetrics: fn(&Axis) -> AxisStatMetrics,
}

/// Within each individual axis, different groups of relevant series and statistics are
/// designated by a `AxisStatKey`. (It is a `Str` here.)
///
/// `AxisStatKey` is a static definition.
///  In most case a `seriesType` is used as a `AxisStatKey` (See `makeAxisStatKey`).
///  Sometimes a `seriesType`+`coordSysType` is used as a `AxisStatKey` (See `makeAxisStatKey2`).
///
/// A <axis, series> pair can only own to one `AxisStatKey`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AxisStatMetrics {
    // NOTICE:
    //  May be time-consuming in large data due to some metrics requiring travel and sort of
    //  series data, especially when axis break is used, so it is performed only if required.
    pub liPosMinGap: bool,
}

fn getAxisStatPerKeyPerAxis(axis: &Axis, axisStatKey: &str) -> Option<Rc<AxisStatPerKeyPerAxis>> {
    let axisModel = axis.model();
    let cache = getCachePerECFullUpdate::<FullUpdateCache>(&axisModel.ecModel());
    let keyed = cache.keyed.borrow();
    find(find(&keyed, axisStatKey)?, &axisModel.uid)?.clone()
}

/// @return `liPosMinGap`
pub fn getAxisStat(axis: &Axis, axisStatKey: &str) -> Option<f64> {
    getAxisStatPerKeyPerAxis(axis, axisStatKey)?.liPosMinGap.get()
}

/// @return `liPosMinGap` of each of the records
pub fn getAxisStatBySeries(axis: &Axis, seriesList: &[Rc<SeriesModel>]) -> Vec<Option<f64>> {
    let mut result = Vec::new();
    eachKeyEachAxis(&axis.model().ecModel(), |perKeyPerAxis, _, _| {
        let sers = perKeyPerAxis.sers.borrow();
        let found = seriesList.iter().filter(|series| sers.iter().any(|known| Rc::ptr_eq(known, series)));
        result.extend(found.map(|_| perKeyPerAxis.liPosMinGap.get()));
    });
    result
}

fn eachKeyEachAxis(ecModel: &GlobalModel, mut cb: impl FnMut(&AxisStatPerKeyPerAxis, &Str, &Str)) {
    let cache = getCachePerECFullUpdate::<FullUpdateCache>(ecModel);
    let keyed = cache.keyed.borrow().clone();
    for (axisStatKey, perKey) in &keyed {
        for (axisModelUid, perKeyPerAxis) in perKey {
            if let Some(perKeyPerAxis) = perKeyPerAxis {
                cb(perKeyPerAxis, axisStatKey, axisModelUid);
            }
        }
    }
}

pub fn eachSeriesOnAxis(axis: &Axis, cb: impl FnMut(&Rc<SeriesModel>)) {
    let axisModel = axis.model();
    let ecModel = axisModel.ecModel();
    let cache = getCachePerECFullUpdate::<FullUpdateCache>(&ecModel);
    let seriesOnAxis = find(&cache.axSer.borrow(), &axisModel.uid).cloned();
    if let Some(seriesOnAxis) = seriesOnAxis {
        eachSeriesDealForAxisStat(&ecModel, &seriesOnAxis, cb);
    }
}

/// NOTE:
///  - series declaration order is respected (some ec option precedence matters, e.g., bar series).
///  - series filtered out are excluded.
pub fn eachSeriesOnAxisOnKey(axis: &Axis, axisStatKey: &str, cb: impl FnMut(&Rc<SeriesModel>)) {
    if let Some(perKeyPerAxis) = getAxisStatPerKeyPerAxis(axis, axisStatKey) {
        eachSeriesDealForAxisStat(&axis.model().ecModel(), &perKeyPerAxis.sers.borrow(), cb);
    }
}

pub fn eachSeriesDealForAxisStat(ecModel: &GlobalModel, seriesList: &[Rc<SeriesModel>], cb: impl FnMut(&Rc<SeriesModel>)) {
    // Legend-filtered series need to be ignored since series are registered before `legendFilter`.
    seriesList.iter().filter(|seriesModel| !ecModel.isSeriesFiltered(seriesModel)).for_each(cb);
}

/// NOTE:
///  - series filtered out are excluded.
pub fn countSeriesOnAxisOnKey(axis: &Axis, axisStatKey: &str) -> usize {
    let mut count = 0;
    eachSeriesOnAxisOnKey(axis, axisStatKey, |_| count += 1);
    count
}

/// NOTICE: Available after `CoordinateSystem['create']` (not included).
///
/// Query all axes that have at least one associated series (via `associateSeriesWithAxis`)
/// by the given key.
pub fn eachAxisOnKey(ecModel: &GlobalModel, axisStatKey: &str, mut cb: impl FnMut(&Rc<Axis>)) {
    eachKeyEachAxis(ecModel, |perKeyPerAxis, key, _| {
        if **key == *axisStatKey {
            cb(&perKeyPerAxis.axis);
        }
    });
}

/// NOTICE: Available after `CoordinateSystem['create']` (not included).
///
/// Query all `AxisStatKey`s that have at least one associated series (via `associateSeriesWithAxis`)
/// by the given axis.
pub fn eachKeyOnAxis(axis: &Axis, cb: impl FnMut(&Str)) {
    let model = axis.model();
    let cache = getCachePerECFullUpdate::<FullUpdateCache>(&model.ecModel());
    let keys = find(&cache.keys.borrow(), &model.uid).cloned();
    keys.iter().flatten().for_each(cb);
}

/// NOTICE: this processor may be omitted - it is registered only if required.
fn performAxisStatisticsOnOverallReset(ecModel: &GlobalModel) {
    let ecPrepareCache = getCachePerECPrepare::<PrepareCache>(ecModel);

    eachKeyEachAxis(ecModel, |perKeyPerAxis, axisStatKey, axisModelUid| {
        let ecPreparePerKeyPerAxis = {
            let mut keyed = ecPrepareCache.keyed.borrow_mut();
            findOrInsert(findOrInsert(&mut keyed, axisStatKey), axisModelUid).clone()
        };

        if perKeyPerAxis.metrics.liPosMinGap {
            metricLiPosMinGapImpl(ecModel, perKeyPerAxis, &ecPreparePerKeyPerAxis);
        }
    });
}

/// NOTICE:
///  - It must be called in `CoordinateSystem['create']`, before series filtering.
///  - It must be called in `seriesIndex` ascending order (series declaration order).
///    i.e., iterated by `ecModel.eachSeries`.
///  - Every <axis, series> pair can only call this method once.
///
/// @see scaleRawExtentInfoCreate in `scaleRawExtentInfo.ts`
pub fn associateSeriesWithAxis(axis: &Rc<Axis>, seriesModel: &Rc<SeriesModel>, coordSysType: &str) {
    let ecModel = seriesModel.ecModel();
    let ecFullUpdateCache = getCachePerECFullUpdate::<FullUpdateCache>(&ecModel);
    let axisModelUid = axis.model().uid.clone();

    // Series order should respect to the input order, since it matters in some cases
    // (e.g., see `barGrid.ts` and `barPolar.ts` - ec option declaration order matters).
    findOrInsert(&mut ecFullUpdateCache.axSer.borrow_mut(), &axisModelUid).push(seriesModel.clone());

    let seriesType = &*seriesModel.subType;
    let isBaseAxis = seriesModel.getBaseAxis().is_some_and(|baseAxis| Rc::ptr_eq(&baseAxis, axis));

    let client = clientsForLookup.with_borrow(|clients| {
        let lookup = |coordSysType: Option<&str>| {
            clients.iter().find(|client| {
                client.seriesType == seriesType && client.baseAxis == isBaseAxis && client.coordSysType == coordSysType
            })
        };
        lookup(Some(coordSysType)).or_else(|| lookup(None)).cloned()
    });
    let Some(client) = client else { return };

    let axisStatKey = &client.key;
    let mut keyed = ecFullUpdateCache.keyed.borrow_mut();
    let perKeyPerAxis = findOrInsert(findOrInsert(&mut keyed, axisStatKey), &axisModelUid);
    let perKeyPerAxis = perKeyPerAxis.get_or_insert_with(|| {
        // They should only be executed for each <key, axis> pair once:
        findOrInsert(&mut ecFullUpdateCache.keys.borrow_mut(), &axisModelUid).push(axisStatKey.clone());
        Rc::new(AxisStatPerKeyPerAxis {
            axis: axis.clone(),
            sers: RefCell::default(),
            liPosMinGap: Cell::new(None),
            metrics: (client.getMetrics)(axis),
        })
    });

    // series order should respect to the input order.
    perKeyPerAxis.sers.borrow_mut().push(seriesModel.clone());
}

/// NOTICE: Can only be called in "install" stage.
///
/// See `axisSnippets.ts` for some commonly used clients.
pub fn requireAxisStatistics(client: AxisStatKeyedClient) {
    let isFirst = clientsForLookup.with_borrow_mut(|clients| {
        debug_assert!(!clients.iter().any(|known| known.key == client.key));
        clients.push(client);
        clients.len() == 1
    });

    if isFirst {
        registerProcessor(
            PRIORITY_PROCESSOR_AXIS_STATISTICS,
            // NOTE: Theoretically, `appendData` requires `dirtyOnOverallProgress: true` here to re-calculate them.
            // But this OVERALL_STAGE_TASK is applied to all series (no `getTargetSeries` specified),
            // `dirtyOnOverallProgress: true` can cause irrelevant series (e.g., series on geo)
            // to be re-rendered when `appendData` is called, which cause `appendData` meaningless,
            // thereby not setting `dirtyOnOverallProgress: true`.
            StageHandler::overall(|ecModel, _, _| performAxisStatisticsOnOverallReset(ecModel)),
        );
    }
}

thread_local! {
    static clientsForLookup: RefCell<Vec<AxisStatKeyedClient>> = const { RefCell::new(Vec::new()) };
}
