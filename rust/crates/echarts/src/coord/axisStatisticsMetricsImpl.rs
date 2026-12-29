// Ported from echarts/src/coord/axisStatisticsMetricsImpl.ts — keep in sync with upstream

use super::axisStatistics::{
    eachSeriesDealForAxisStat, AxisStatECPrepareCachePerKeyPerAxis, AxisStatPerKeyPerAxis,
    LINEAR_POSITIVE_MIN_GAP_NO_VALID_VALUE, LINEAR_POSITIVE_MIN_GAP_SINGLE_VALID_VALUE,
};
use crate::model::GlobalModel;
use crate::scale::ScaleMapperDepth;

pub(super) fn metricLiPosMinGapImpl(
    ecModel: &GlobalModel,
    perKeyPerAxis: &AxisStatPerKeyPerAxis,
    ecPreparePerKeyPerAxis: &AxisStatECPrepareCachePerKeyPerAxis,
) {
    let axis = &perKeyPerAxis.axis;
    let scale = &axis.scale;
    let needTransform = scale.needTransform();
    let filter = scale.getFilter();

    let mut newSerUids = Vec::new();
    let mut stores = Vec::new();
    eachSeriesDealForAxisStat(ecModel, &perKeyPerAxis.sers.borrow(), |seriesModel| {
        let rawData = seriesModel.getRawData();
        // NOTE: Currently there is no series that a "base axis" can map to multiple dimensions.
        if let Some(dimStoreIdx) = rawData.mapDimension(&axis.dim).and_then(|dim| rawData.getDimensionIndex(&dim)) {
            newSerUids.push(seriesModel.uid.clone());
            stores.push((dimStoreIdx, rawData.getStore()));
        }
    });

    let ecPrepareCacheHit = ecPreparePerKeyPerAxis
        .serUids
        .borrow()
        .as_ref()
        .is_some_and(|uids| uids.len() == newSerUids.len() && newSerUids.iter().all(|uid| uids.contains(uid)));
    if let Some(ecPrepareLiPosMinGap) = ecPreparePerKeyPerAxis.liPosMinGap.get().filter(|_| ecPrepareCacheHit) {
        // Consider the fact in practice:
        //  - Series data can only be changed in EC_PREPARE.
        //  - The relationship between series and axes can only be changed in EC_PREPARE and
        //    SERIES_FILTER.
        //  (See EC_CYCLE for more info)
        // Therefore, some statistics results can be cached in `GlobalModelCachePerECPrepare` to avoid
        // repeated time-consuming calculation for large data (e.g., over 1e5 data items).
        perKeyPerAxis.liPosMinGap.set(Some(ecPrepareLiPosMinGap));
        return;
    }

    let mut values: Vec<f64> = Vec::with_capacity(stores.iter().map(|(_, store)| store.count()).sum());
    for (dimStoreIdx, store) in &stores {
        // NOTE: It appears to be optimized by traveling only in a specific window (e.g., the current window)
        // instead of the entire data, but that would likely generate inconsistent result and bring
        // jitter when dataZoom roaming.
        for i in 0..store.count() {
            let val = store.get(*dimStoreIdx, i);
            // NOTE: in most cases, filter does not exist.
            if val.is_finite() && filter.is_none_or(|filter| filter.passes(val)) {
                values.push(if needTransform { scale.transformIn(val, ScaleMapperDepth::Innermost) } else { val });
            }
        }
    }

    // Sort axis values into ascending order to calculate gaps.
    values.sort_unstable_by(f64::total_cmp);

    // - Different series normally have the same values (e.g., barA, barB, barC),
    //   which should be ignored.
    // - A single series with multiple same values is often not meaningful to
    //   create `bandWidth`, so it is also ignored.
    let deltas = values.windows(2).map(|pair| pair[1] - pair[0]).filter(|delta| *delta > 0.0);
    let min = deltas.fold(f64::INFINITY, f64::min);

    let liPosMinGap = if min.is_finite() {
        min
    } else if !values.is_empty() {
        LINEAR_POSITIVE_MIN_GAP_SINGLE_VALID_VALUE
    } else {
        LINEAR_POSITIVE_MIN_GAP_NO_VALID_VALUE
    };
    perKeyPerAxis.liPosMinGap.set(Some(liPosMinGap));
    ecPreparePerKeyPerAxis.liPosMinGap.set(Some(liPosMinGap));
    ecPreparePerKeyPerAxis.serUids.replace(Some(newSerUids));
}
