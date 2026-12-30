// Ported from echarts/src/component/timeline/{install,TimelineView,SliderTimelineModel}.ts — keep in sync with upstream

mod preprocessor;
mod timelineAction;

#[path = "SliderTimelineView.rs"]
mod sliderTimelineView;
#[path = "TimelineModel.rs"]
pub mod timelineModel;

use crate::extension::registerPreprocessor;
use crate::model::{registerClass, registerSubTypeDefaulter, ComponentClass, LayoutMode};
use crate::view::registerComponentView;

pub fn install() {
    registerClass(ComponentClass {
        type_: "timeline.slider".into(),
        dependencies: &[],
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/timeline.slider.json"),
        hooks: || Box::new(timelineModel::TimelineModelHooks),
    });
    registerComponentView("timeline.slider", || Box::<sliderTimelineView::SliderTimelineView>::default());

    registerSubTypeDefaulter("timeline", |_| {
        // Only slider now.
        "slider"
    });

    timelineAction::installTimelineAction();

    registerPreprocessor(preprocessor::timelinePreprocessor);
}
