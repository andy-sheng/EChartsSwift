// Ported from echarts/src/component/brush/install.ts — keep in sync with upstream

#[path = "BrushModel.rs"]
mod brush_model;
#[path = "BrushView.rs"]
mod brush_view;
pub mod preprocessor;
pub mod selector;
pub mod visualEncoding;

pub use brush_model::{setAreas, setBrushOption, BrushModel, BrushModelProps};
pub use brush_view::BrushView;

use crate::component::helper::interactionMutex;
use crate::component::toolbox::feature::BrushFeature;
use crate::component::toolbox::featureManager::{registerFeature, ToolboxFeatureCtor};
use crate::core::{registerAction, registerVisual, ActionInfo, PRIORITY_VISUAL_BRUSH};
use crate::extension::registerPreprocessorWithIsNew;
use crate::model::{registerClass, ComponentClass};
use crate::util::model::makeQueryConditionKindA;
use crate::view::registerComponentView;

pub fn install() {
    registerComponentView("brush", || Box::new(BrushView::default()));
    registerClass(ComponentClass {
        type_: "brush".into(),
        dependencies: &["geo", "grid", "xAxis", "yAxis", "parallel", "series"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/brush.json"),
        hooks: || Box::new(BrushModel),
    });

    registerPreprocessorWithIsNew(preprocessor::brushPreprocessor);

    registerVisual(PRIORITY_VISUAL_BRUSH, visualEncoding::brushVisualStageHandler());

    let action = ActionInfo::new("brush", |payload, ecModel, _api| {
        for brushModel in ecModel.queryComponents(&makeQueryConditionKindA(payload, "brush", "")) {
            setAreas(&brushModel, payload.get("areas"));
        }
        None
    });
    registerAction(action.event("brush").update("updateVisual"));

    // payload: {
    //      brushComponents: [
    //          {
    //              brushId,
    //              brushIndex,
    //              brushName,
    //              series: [
    //                  {
    //                      seriesId,
    //                      seriesIndex,
    //                      seriesName,
    //                      rawIndices: [21, 34, ...]
    //                  },
    //                  ...
    //              ]
    //          },
    //          ...
    //      ]
    // }
    registerAction(ActionInfo::new("brushSelect", |_, _, _| None).event("brushSelected").update("none"));

    registerAction(ActionInfo::new("brushEnd", |_, _, _| None).event("brushEnd").update("none"));

    registerFeature(
        "brush",
        ToolboxFeatureCtor {
            new: || Box::new(BrushFeature::default()),
            getDefaultOption: BrushFeature::getDefaultOption,
        },
    );
    interactionMutex::install();
}
