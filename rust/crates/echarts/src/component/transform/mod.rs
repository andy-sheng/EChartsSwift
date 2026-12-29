// Ported from echarts/src/component/transform/install.ts — keep in sync with upstream

#[path = "filterTransform.rs"]
mod filterTransform;
#[path = "sortTransform.rs"]
mod sortTransform;

use crate::data::helper::transform::registerExternalTransform;

pub fn install() {
    registerExternalTransform("echarts:filter", filterTransform::filterTransform);
    registerExternalTransform("echarts:sort", sortTransform::sortTransform);
}
