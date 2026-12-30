// Ported from echarts/src/component/parallel/install.ts — keep in sync with upstream

#[path = "ParallelView.rs"]
mod parallel_view;

use crate::axisModelCreator;
use crate::component::axis::parallelAxisAction::installParallelActions;
use crate::component::axis::ParallelAxisView;
use crate::coord::parallel::parallelCreator::createParallelCoordSys;
use crate::coord::parallel::parallelPreprocessor::parallelPreprocessor;
use crate::coord::parallel::{ParallelModelHooks, COMPONENT_TYPE_PARALLEL, COORD_SYS_TYPE_PARALLEL};
use crate::core::coordinateSystem::{CoordinateSystemCreator, CoordinateSystemManager};
use crate::extension::registerPreprocessor;
use crate::model::{registerClass, ComponentClass, LayoutMode};
use crate::view::registerComponentView;

pub fn install() {
    registerComponentView(COMPONENT_TYPE_PARALLEL, || Box::<parallel_view::ParallelView>::default());
    registerClass(ComponentClass {
        type_: COMPONENT_TYPE_PARALLEL.into(),
        dependencies: &["parallelAxis"],
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/parallel.json"),
        hooks: || Box::new(ParallelModelHooks),
    });

    CoordinateSystemManager::register(
        COORD_SYS_TYPE_PARALLEL,
        // The dimensions are those of the component.
        CoordinateSystemCreator { create: createParallelCoordSys, dimensions: &[], dimensionTypes: &[] },
    );
    registerPreprocessor(parallelPreprocessor);

    // In upstream the static member `type` of the base class of `ParallelAxisModel` is only declared, without a value. So
    // the class is registered under the name that it inherits, `component`, and `getOption` of a chart with a `dataset`,
    // on which every class depends, has an empty list `component`.
    registerClass(ComponentClass {
        type_: "component".into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: "{}",
        hooks: || Box::new(ParallelModelHooks),
    });
    registerComponentView("parallelAxis", || Box::<ParallelAxisView>::default());

    // (The default options in `defaults` contain `defaultAxisOption` of upstream.)
    axisModelCreator!("parallel", None);

    installParallelActions();
}
