// Ported from echarts/src/component/legend/{install,installLegendPlain,installLegendScroll}.ts — keep in sync with upstream

#[path = "LegendModel.rs"]
mod legendModel;
#[path = "LegendView.rs"]
mod legendView;
#[path = "ScrollableLegendModel.rs"]
mod scrollableLegendModel;
#[path = "ScrollableLegendView.rs"]
mod scrollableLegendView;

mod legendAction;
mod legendFilter;
mod scrollableLegendAction;

pub use legendModel::{
    allSelect, getData, getOrient, inverseSelect, isSelected, select, toggleSelected, unSelect, LegendModelHooks,
};
pub use legendView::{LegendIconParams, LegendView};

use crate::core::{registerProcessor, PRIORITY_PROCESSOR_SERIES_FILTER};
use crate::model::{registerClass, registerSubTypeDefaulter, ComponentClass, LayoutMode};
use crate::view::registerComponentView;

pub fn installLegendPlain() {
    registerClass(ComponentClass {
        type_: "legend.plain".into(),
        dependencies: &["series"],
        layoutMode: Some(LEGEND_LAYOUT_MODE),
        defaultOption: include_str!("../../defaults/legend.plain.json"),
        hooks: || Box::new(LegendModelHooks),
    });
    registerComponentView("legend.plain", || Box::new(LegendView::new(false)));

    registerProcessor(PRIORITY_PROCESSOR_SERIES_FILTER, legendFilter::legendFilterStageHandler());
    registerSubTypeDefaulter("legend", |_| "plain");

    legendAction::installLegendAction();
}

pub fn installLegendScroll() {
    crate::extension::install(&[installLegendPlain]);

    registerClass(ComponentClass {
        type_: "legend.scroll".into(),
        dependencies: &["series"],
        layoutMode: Some(LEGEND_LAYOUT_MODE),
        defaultOption: include_str!("../../defaults/legend.scroll.json"),
        hooks: || Box::new(scrollableLegendModel::ScrollableLegendModelHooks),
    });
    registerComponentView("legend.scroll", || Box::new(LegendView::new(true)));

    scrollableLegendAction::installScrollableLegendAction();
}

pub fn install() {
    crate::extension::install(&[installLegendPlain, installLegendScroll]);
}

// legend.width/height are maxWidth/maxHeight actually,
// whereas real width/height is calculated by its content.
// (Setting {left: 10, right: 10} does not make sense).
// So consider the case:
// `setOption({legend: {left: 10});`
// then `setOption({legend: {right: 10});`
// The previous `left` should be cleared by setting `ignoreSize`.
const LEGEND_LAYOUT_MODE: LayoutMode = LayoutMode { ignoreSize: [true, true] };
