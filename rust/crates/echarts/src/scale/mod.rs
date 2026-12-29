//! The coordinate systems see one type: `Scale`, which is one of the four kinds.
//!
//! TODO: Axis breaks (`break.ts`, `breakImpl.ts`)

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
pub use scale_::{Scale, ScaleGetTicksOpt, ScaleKind, ScaleTick, ScaleType};
pub use scaleMapper::{ScaleExtentKind, ScaleMapperDepth};
pub use time::{calcNiceForTimeScale, TimeScale, TimeScaleSetting};
