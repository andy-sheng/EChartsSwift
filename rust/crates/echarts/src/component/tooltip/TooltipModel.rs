// Ported from echarts/src/component/tooltip/TooltipModel.ts — keep in sync with upstream

use crate::model::ComponentHooks;

/// The hooks of the `tooltip` component model. Its default option is `defaults/tooltip.json`;
/// the type and the dependencies (`["axisPointer"]`) are in the registration in `mod.rs`.
pub struct TooltipModel;

impl ComponentHooks for TooltipModel {}
