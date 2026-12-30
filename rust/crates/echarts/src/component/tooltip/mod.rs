// Ported from echarts/src/component/tooltip/install.ts — keep in sync with upstream

#[path = "TooltipHTMLContent.rs"]
mod tooltip_html_content;
#[path = "TooltipModel.rs"]
mod tooltip_model;
#[path = "TooltipRichContent.rs"]
mod tooltip_rich_content;
#[path = "TooltipView.rs"]
mod tooltip_view;

pub mod helper;
mod htmlLayout;
pub mod seriesFormatTooltip;
pub mod tooltipMarkup;

pub use seriesFormatTooltip::defaultSeriesFormatTooltip;
pub use tooltipMarkup::{
    buildTooltipMarkup, getPaddingFromTooltipModel, retrieveVisualColorForTooltipMarker, TooltipMarkupFragment,
    TooltipMarkupNameValueBlock, TooltipMarkupSection, TooltipMarkupStyleCreator,
};
pub use tooltip_html_content::{IsHTMLTooltip, TooltipHTMLContent};
pub use tooltip_model::TooltipModel;
pub use tooltip_rich_content::TooltipRichContent;
pub use tooltip_view::TooltipView;

use std::rc::Rc;

use jsvalue::Value;

use crate::core::{registerAction, ActionInfo};
use crate::model::{registerClass, ComponentClass, Model};
use crate::view::registerComponentView;

/// upstream: `TooltipHTMLContent | TooltipRichContent`
pub trait TooltipContent {
    /// Update when tooltip is rendered
    fn update(&self, tooltipModel: &Model);
    fn show(&self, tooltipModel: &Model, nearPointColor: &Value);
    /// Set tooltip content
    fn setContent(
        &self,
        content: &Value,
        markupStyleCreator: &Rc<TooltipMarkupStyleCreator>,
        tooltipModel: &Model,
        borderColor: &Value,
        arrowPosition: &Value,
    );
    fn setEnterable(&self, enterable: bool);
    fn getSize(&self) -> [f64; 2];
    /// The arrow would not point at the element any more. Not in upstream, which has no arrow if it confines the tooltip.
    fn removeArrow(&self) {}
    fn moveTo(&self, x: f64, y: f64);
    fn hideLater(&self, time: f64);
    fn isShow(&self) -> bool;
    fn dispose(&self);
}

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
