// Ported from echarts/src/component/axisPointer/install.ts — keep in sync with upstream

#[path = "AxisPointer.rs"]
mod axis_pointer;
#[path = "AxisPointerModel.rs"]
mod axis_pointer_model;
#[path = "AxisPointerView.rs"]
mod axis_pointer_view;
#[path = "BaseAxisPointer.rs"]
mod base_axis_pointer;
#[path = "CartesianAxisPointer.rs"]
mod cartesian_axis_pointer;
#[path = "PolarAxisPointer.rs"]
mod polar_axis_pointer;
#[path = "SingleAxisPointer.rs"]
mod single_axis_pointer;

pub mod axisTrigger;
pub mod findPointFromSeries;
pub mod globalListener;
pub mod modelHelper;
pub mod viewHelper;

pub use axis_pointer::AxisPointer;
pub use axis_pointer_model::AxisPointerModel;
pub use axis_pointer_view::AxisPointerView;
pub use base_axis_pointer::{BaseAxisPointer, BaseAxisPointerHooks};
pub use cartesian_axis_pointer::CartesianAxisPointer;
pub use polar_axis_pointer::PolarAxisPointer;
pub use single_axis_pointer::SingleAxisPointer;

use jsvalue::{Object, Value};

use crate::component::axis::AxisView;
use crate::core::{registerAction, registerProcessor, ActionInfo, StageHandler, PRIORITY_PROCESSOR_STATISTICS};
use crate::extension::registerPreprocessor;
use crate::model::{registerClass, ComponentClass};
use crate::view::registerComponentView;

pub fn install() {
    // CartesianAxisPointer is not supposed to be required here. But consider
    // echarts.simple.js and online build tooltip, which only require gridSimple,
    // CartesianAxisPointer should be able to required somewhere.
    AxisView::registerAxisPointerClass("CartesianAxisPointer", CartesianAxisPointer::new);

    registerClass(ComponentClass {
        type_: "axisPointer".into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/axisPointer.json"),
        hooks: || Box::new(AxisPointerModel),
    });
    registerComponentView("axisPointer", || Box::new(AxisPointerView));

    registerPreprocessor(|option| {
        // Always has a global axisPointerModel for default setting.
        let axisPointer = option.at("axisPointer");
        if !axisPointer.truthy() || axisPointer.as_array().is_some_and(<[Value]>::is_empty) {
            option.set("axisPointer", Object::new());
        }

        let link = option.at("axisPointer").get("link").clone();
        // Normalize to array to avoid object mergin. But if link
        // is not set, remain null/undefined, otherwise it will
        // override existent link setting.
        if link.truthy() && link.as_array().is_none() {
            if let Some(axisPointer) = option.get_mut("axisPointer").and_then(Value::object_mut) {
                axisPointer.set("link", vec![link]);
            }
        }
    });

    // This process should proformed after coordinate systems created
    // and series data processed. So put it on statistic processing stage.
    registerProcessor(
        PRIORITY_PROCESSOR_STATISTICS,
        StageHandler::overall(|ecModel, api, _payload| {
            // Build axisPointerModel, mergin tooltip.axisPointer model for each axis.
            // allAxesInfo should be updated when setOption performed.
            if let Some(axisPointerModel) = ecModel.getComponent("axisPointer", None) {
                axisPointerModel
                    .inner::<modelHelper::CoordSysAxesInfoStore>()
                    .coordSysAxesInfo
                    .replace(Some(modelHelper::collect(ecModel, api)));
            }
        }),
    );

    // Broadcast to all views.
    registerAction(
        ActionInfo::new("updateAxisPointer", |payload, ecModel, api| {
            axisTrigger::axisTrigger(payload, ecModel, api)
        })
        .event("updateAxisPointer")
        .update(":updateAxisPointer"),
    );
}
