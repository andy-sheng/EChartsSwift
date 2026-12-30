// Ported from echarts/src/component/tooltip/helper.ts — keep in sync with upstream

use crate::model::Model;

pub fn shouldTooltipConfine(tooltipModel: &Model) -> bool {
    let confineOption = tooltipModel.get("confine");
    if !confineOption.is_nullish() {
        confineOption.truthy()
    } else {
        // In richText mode, the outside part can not be visible.
        // (In html mode it cannot be visible here either, see `_updatePosition` of `TooltipView`.)
        tooltipModel.get("renderMode").is("richText")
    }
}

// The DOM helpers of upstream (`testStyle`, `TRANSFORM_VENDOR`, `TRANSITION_VENDOR`,
// `toCSSVendorPrefix`, `getComputedStyle`) are for a browser. `TooltipHTMLContent` is here without them.
