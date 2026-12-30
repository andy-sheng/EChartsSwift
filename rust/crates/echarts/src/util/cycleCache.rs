// Ported from echarts/src/util/cycleCache.ts — keep in sync with upstream

use std::rc::Rc;

use super::innerStore::Inner;
use crate::model::GlobalModel;

/// upstream: `ecModelCacheInner`
#[derive(Default)]
pub struct CycleCache {
    fullUpdate: Inner,
    prepare: Inner,
}

/// CAVEAT: Can only be called by `echarts.ts`
pub fn resetCachePerECPrepare(ecModel: &GlobalModel) {
    ecModel.cycleCache.prepare.clear();
}

/// CAVEAT: Can only be called by `echarts.ts`
pub fn resetCachePerECFullUpdate(ecModel: &GlobalModel) {
    ecModel.cycleCache.fullUpdate.clear();
}

/// The cache is auto cleared at the beginning of EC_PREPARE.
/// See also comments in EC_CYCLE.
///
/// NOTICE:
///  - EC_PREPARE is not necessarily executed before each EC_FULL_UPDATE performing.
///    Typically, `setOption` trigger EC_PREPARE, but `dispatchAction` does not.
///  - It is not cleared in EC_PARTIAL_UPDATE and EC_PROGRESSIVE_CYCLE.
///
/// `T`: what upstream's `makeInner` is declared with
pub fn getCachePerECPrepare<T: Default + 'static>(ecModel: &GlobalModel) -> Rc<T> {
    ecModel.cycleCache.prepare.get()
}

/// The cache is auto cleared at the beginning of EC_FULL_UPDATE.
/// See also comments in EC_CYCLE.
///
/// NOTICE:
///  - It is not cleared in EC_PARTIAL_UPDATE and EC_PROGRESSIVE_CYCLE.
///  - The cache should NOT be written before EC_FULL_UPDATE started, such as:
///      - should NOT in `getTargetSeries` methods of data processors.
///      - should NOT in `init`/`mergeOption`/`optionUpdated`/`getData` methods of component/series models.
///  - See `getCachePerECPrepare` for details.
pub fn getCachePerECFullUpdate<T: Default + 'static>(ecModel: &GlobalModel) -> Rc<T> {
    ecModel.cycleCache.fullUpdate.get()
}
