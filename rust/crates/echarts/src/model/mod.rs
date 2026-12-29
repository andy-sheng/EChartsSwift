pub mod internalComponentCreator;
pub mod mixin;
pub mod referHelper;

#[path = "Component.rs"]
mod component;
#[path = "Global.rs"]
mod global;
#[path = "Model.rs"]
mod model_;
#[path = "OptionManager.rs"]
mod option_manager;
#[path = "Series.rs"]
mod series;

pub use component::{
    AxisTooltipData,
    determineSubType, getAllClassMainTypes, getClass, hasClass, inheritDefaultOption, parseClassType, registerClass,
    registerSubTypeDefaulter, topologicalTravel, BrushSelector, ComponentClass, ComponentHooks, ComponentModel, LayoutMode,
};
pub use global::{ComponentQuery, GlobalModel, ResetOptionType};
pub use model_::{Model, ModelPath, ResolveParentPath};
pub use option_manager::{OptionManager, OptionPreprocessor};
pub use series::{changeSharedSourceData, fillDataTextStyle, DrawType, PipelineContext, SeriesProps, SeriesState};

/// A series is a component.
pub type SeriesModel = ComponentModel;
