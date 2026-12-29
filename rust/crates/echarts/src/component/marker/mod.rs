// Ported from echarts/src/component/marker/{installMarkPoint,installMarkLine,installMarkArea}.ts — keep in sync with upstream

mod checkMarkerInSeries;
pub mod markerHelper;
#[path = "MarkerModel.rs"]
mod markerModel;
#[path = "MarkerView.rs"]
mod markerView;
#[path = "MarkAreaView.rs"]
mod markAreaView;
#[path = "MarkLineView.rs"]
mod markLineView;
#[path = "MarkPointView.rs"]
mod markPointView;

pub use markerModel::getMarkerModelFromSeries;

use jsvalue::Object;

use crate::extension::registerPreprocessor;
use crate::model::{registerClass, ComponentClass};
use crate::view::{registerComponentView, ViewHooks};
use checkMarkerInSeries::checkMarkerInSeries;
use markAreaView::MarkAreaView;
use markLineView::MarkLineView;
use markPointView::MarkPointView;
use markerModel::MarkerModelHooks;
use markerView::MarkerView;

fn install(markerType: &'static str, defaultOption: &'static str, view: fn() -> Box<dyn ViewHooks>) {
    registerClass(ComponentClass {
        type_: markerType.into(),
        dependencies: &["series", "grid", "polar", "geo"],
        layoutMode: None,
        defaultOption,
        hooks: || Box::new(MarkerModelHooks),
    });
    registerComponentView(markerType, view);

    registerPreprocessor(move |opt| {
        if checkMarkerInSeries(opt.at("series"), markerType) {
            // Make sure the component is enabled
            if !opt.at(markerType).truthy() {
                opt.set(markerType, Object::new());
            }
        }
    });
}

pub fn installMarkPoint() {
    install("markPoint", include_str!("../../defaults/markPoint.json"), || Box::new(MarkerView::<MarkPointView>::default()));
}

pub fn installMarkLine() {
    install("markLine", include_str!("../../defaults/markLine.json"), || Box::new(MarkerView::<MarkLineView>::default()));
}

pub fn installMarkArea() {
    install("markArea", include_str!("../../defaults/markArea.json"), || Box::new(MarkerView::<MarkAreaView>::default()));
}
