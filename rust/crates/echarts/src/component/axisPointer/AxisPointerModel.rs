// Ported from echarts/src/component/axisPointer/AxisPointerModel.ts — keep in sync with upstream

use crate::model::ComponentHooks;

/// The hooks of the `axisPointer` component model. Its default option is `defaults/axisPointer.json`.
///
/// `coordSysAxesInfo` ("Will be injected and read in modelHelper and axisTrigger.
/// No need to care about it.") is kept with `model.inner::<CoordSysAxesInfoStore>()`, see `modelHelper`.
pub struct AxisPointerModel;

impl ComponentHooks for AxisPointerModel {}
