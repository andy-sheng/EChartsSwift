//! The coordinate systems see one type: `Scale`, which is one of the four kinds.

#[path = "break.rs"]
pub mod break_;
pub mod breakImpl;
pub mod helper;
pub mod minorTicks;
pub mod scaleMapper;

#[path = "Interval.rs"]
mod interval;
#[path = "Log.rs"]
mod log;
#[path = "Ordinal.rs"]
mod ordinal;
#[path = "Scale.rs"]
mod scale_;
#[path = "Time.rs"]
mod time;

pub use interval::{parse as parseNumber, IntervalScale, IntervalScaleConfig};
pub use log::LogScale;
pub use ordinal::OrdinalScale;
pub use scale_::{BreakTicks, Scale, ScaleGetTicksOpt, ScaleKind, ScaleTick, ScaleType};
pub use scaleMapper::{ScaleExtentKind, ScaleMapperDepth};
pub use time::{calcNiceForTimeScale, TimeScale, TimeScaleSetting};
