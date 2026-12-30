// Ported from echarts/src/component/visualMap/{install,installCommon,installVisualMapContinuous,installVisualMapPiecewise,typeDefaulter}.ts
// — keep in sync with upstream

#[path = "ContinuousModel.rs"]
pub mod continuous_model;
#[path = "ContinuousView.rs"]
pub mod continuous_view;
pub mod helper;
#[path = "PiecewiseModel.rs"]
pub mod piecewise_model;
#[path = "PiecewiseView.rs"]
pub mod piecewise_view;
pub mod preprocessor;
#[path = "VisualMapModel.rs"]
pub mod visual_map_model;
#[path = "VisualMapView.rs"]
pub mod visual_map_view;
#[path = "visualEncoding.rs"]
pub mod visual_encoding;
#[path = "visualMapAction.rs"]
pub mod visual_map_action;

use std::cell::Cell;

use crate::core::{registerAction, registerVisual, PRIORITY_VISUAL_COMPONENT};
use crate::model::registerSubTypeDefaulter;
use crate::view::registerComponentView;

thread_local! {
    static INSTALLED: Cell<bool> = const { Cell::new(false) };
}

/// upstream: `installCommon.ts`
fn installCommon() {
    if INSTALLED.replace(true) {
        return;
    }

    // upstream: `typeDefaulter.ts` registers the same defaulter
    registerSubTypeDefaulter("visualMap", |option| {
        // Compatible with ec2, when splitNumber === 0, continuous visualMap will be used.
        let pieces = option.get("pieces");
        let piecewiseCould = if pieces.truthy() {
            pieces.as_array().is_some_and(|pieces| !pieces.is_empty())
        } else {
            option.get("splitNumber").to_number() > 0.0
        };
        if !option.get("categories").truthy() && (!piecewiseCould || option.get("calculable").truthy()) {
            "continuous"
        } else {
            "piecewise"
        }
    });

    registerAction(visual_map_action::visualMapAction());

    for handler in visual_encoding::visualMapEncodingHandlers() {
        registerVisual(PRIORITY_VISUAL_COMPONENT, handler);
    }

    crate::extension::registerPreprocessor(preprocessor::visualMapPreprocessor);
}

/// upstream: `installVisualMapContinuous.ts`
pub fn installVisualMapContinuous() {
    continuous_model::register();
    registerComponentView("visualMap.continuous", || Box::new(continuous_view::ContinuousView));
    installCommon();
}

/// upstream: `installVisualMapPiecewise.ts`
pub fn installVisualMapPiecewise() {
    piecewise_model::register();
    registerComponentView("visualMap.piecewise", || Box::new(piecewise_view::PiecewiseView));
    installCommon();
}

/// upstream: `install.ts`
pub fn install() {
    installVisualMapContinuous();
    installVisualMapPiecewise();
}
