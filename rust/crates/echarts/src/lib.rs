//! Port of Apache ECharts. Files and functions are named like their TypeScript sources in `upstream/echarts/src`.
//!
//! An option is a `jsvalue::Value`. `number` is `f64`, NaN included where upstream uses it for a missing number.

mod all;
pub mod animation;
pub mod chart;
pub mod component;
pub mod coord;
pub mod core;
pub mod data;
pub mod extension;
pub mod label;
pub mod layout;
pub mod legacy;
pub mod loading;
pub mod model;
pub mod preprocessor;
pub mod processor;
pub mod scale;
pub mod util;
pub mod view;
pub mod visual;

pub use all::installAll;
