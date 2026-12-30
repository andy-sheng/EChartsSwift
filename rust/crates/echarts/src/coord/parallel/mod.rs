#[path = "AxisModel.rs"]
mod axis_model;
#[path = "Parallel.rs"]
mod parallel;
#[path = "ParallelModel.rs"]
mod parallel_model;
pub mod parallelCreator;
pub mod parallelPreprocessor;

pub use axis_model::{getActiveIntervals, getActiveState, getAreaSelectStyle, setActiveIntervals, ParallelActiveState};
pub use parallel::{parallelOf, Parallel, ParallelAxisLayoutInfo, SlidedAxisExpandBehavior, SlidedAxisExpandWindow};
pub use parallel_model::{
    contains, getDimensions, getParallelAxisIndex, setAxisExpand, ParallelModelHooks, COMPONENT_TYPE_PARALLEL,
    COORD_SYS_TYPE_PARALLEL,
};
