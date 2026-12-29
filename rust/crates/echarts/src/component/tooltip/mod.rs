// Ported from echarts/src/component/tooltip/install.ts — keep in sync with upstream

#[path = "TooltipModel.rs"]
mod tooltip_model;
#[path = "TooltipRichContent.rs"]
mod tooltip_rich_content;
#[path = "TooltipView.rs"]
mod tooltip_view;

pub mod helper;
pub mod seriesFormatTooltip;
pub mod tooltipMarkup;

pub use seriesFormatTooltip::defaultSeriesFormatTooltip;
pub use tooltipMarkup::{
    buildTooltipMarkup, getPaddingFromTooltipModel, retrieveVisualColorForTooltipMarker, TooltipMarkupFragment,
    TooltipMarkupNameValueBlock, TooltipMarkupSection, TooltipMarkupStyleCreator,
};
pub use tooltip_model::TooltipModel;
pub use tooltip_rich_content::TooltipRichContent;
pub use tooltip_view::TooltipView;

use crate::core::{registerAction, ActionInfo};
use crate::model::{registerClass, ComponentClass};
use crate::view::registerComponentView;

pub fn install() {
    crate::extension::install(&[crate::component::axisPointer::install]);

    registerClass(ComponentClass {
        type_: "tooltip".into(),
        dependencies: &["axisPointer"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/tooltip.json"),
        hooks: || Box::new(TooltipModel),
    });
    registerComponentView("tooltip", || Box::new(TooltipView::new()));

    // @action
    // @property {string} type
    // @property {number} seriesIndex
    // @property {number} dataIndex
    // @property {number} [x]
    // @property {number} [y]
    registerAction(
        ActionInfo::new("showTip", |_payload, _ecModel, _api| None)
            .event("showTip")
            .update("tooltip:manuallyShowTip"),
    );

    registerAction(
        ActionInfo::new("hideTip", |_payload, _ecModel, _api| None)
            .event("hideTip")
            .update("tooltip:manuallyHideTip"),
    );
}
