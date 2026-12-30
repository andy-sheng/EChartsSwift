// Ported from echarts/src/component/dataZoom/install.ts — keep in sync with upstream
// (also holds `installCommon.ts`, `installDataZoomInside.ts`, `installDataZoomSelect.ts` and `installDataZoomSlider.ts`)

#[path = "AxisProxy.rs"]
mod axis_proxy;
#[path = "DataZoomModel.rs"]
pub mod dataZoomModel;
#[path = "DataZoomView.rs"]
mod data_zoom_view;
#[path = "InsideZoomModel.rs"]
mod inside_zoom_model;
#[path = "InsideZoomView.rs"]
mod inside_zoom_view;
#[path = "SelectZoomModel.rs"]
mod select_zoom_model;
#[path = "SelectZoomView.rs"]
mod select_zoom_view;
#[path = "SliderZoomModel.rs"]
mod slider_zoom_model;
#[path = "SliderZoomView.rs"]
mod slider_zoom_view;

pub mod dataZoomAction;
pub mod dataZoomProcessor;
pub mod helper;
pub mod history;
pub mod roams;

pub use axis_proxy::{AxisProxy, AxisProxyWindow, MinMaxSpan};
pub use data_zoom_view::DataZoomView;
pub use inside_zoom_model::InsideZoomModel;
pub use inside_zoom_view::{DataZoomGetRangeHandler, DataZoomGetRangeHandlers, InsideZoomView};
pub use select_zoom_model::SelectDataZoomModel;
pub use select_zoom_view::SelectDataZoomView;
pub use slider_zoom_model::SliderZoomModel;
pub use slider_zoom_view::SliderZoomView;

use crate::core::{registerProcessor, PRIORITY_PROCESSOR_FILTER};
use crate::model::{registerClass, registerSubTypeDefaulter, ComponentClass, LayoutMode};
use crate::view::registerComponentView;

/// upstream: `installCommon.ts` (its `makeCallOnlyOnce` is `extension::install`'s dedupe here)
fn installCommon() {
    registerProcessor(PRIORITY_PROCESSOR_FILTER, dataZoomProcessor::dataZoomProcessor());

    dataZoomAction::installDataZoomAction();

    registerSubTypeDefaulter("dataZoom", |_option| {
        // Default 'slider' when no type specified.
        "slider"
    });
}

/// upstream: `installDataZoomInside.ts`
pub fn installDataZoomInside() {
    crate::extension::install(&[installCommon]);

    registerClass(ComponentClass {
        type_: "dataZoom.inside".into(),
        dependencies: dataZoomModel::DATA_ZOOM_DEPENDENCIES,
        layoutMode: None,
        defaultOption: include_str!("../../defaults/dataZoom.inside.json"),
        hooks: || Box::new(InsideZoomModel),
    });
    registerComponentView("dataZoom.inside", || Box::new(InsideZoomView::new()));

    roams::installDataZoomRoamProcessor();
}

/// upstream: `installDataZoomSelect.ts`
pub fn installDataZoomSelect() {
    registerClass(ComponentClass {
        type_: "dataZoom.select".into(),
        dependencies: dataZoomModel::DATA_ZOOM_DEPENDENCIES,
        layoutMode: None,
        defaultOption: include_str!("../../defaults/dataZoom.select.json"),
        hooks: || Box::new(SelectDataZoomModel),
    });
    registerComponentView("dataZoom.select", || Box::new(SelectDataZoomView::default()));

    crate::extension::install(&[installCommon]);
}

/// upstream: `installDataZoomSlider.ts`
pub fn installDataZoomSlider() {
    registerClass(ComponentClass {
        type_: "dataZoom.slider".into(),
        dependencies: dataZoomModel::DATA_ZOOM_DEPENDENCIES,
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/dataZoom.slider.json"),
        hooks: || Box::new(SliderZoomModel),
    });
    registerComponentView("dataZoom.slider", || Box::new(SliderZoomView::new()));

    crate::extension::install(&[installCommon]);
}

pub fn install() {
    crate::extension::install(&[installDataZoomInside, installDataZoomSlider]);

    // Do not install './dataZoomSelect',
    // since it only work for toolbox dataZoom.
}
