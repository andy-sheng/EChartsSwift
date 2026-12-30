//! Port of ZRender. Files, types and functions are named like their TypeScript sources in `upstream/zrender/src`.
//!
//! `number` is `f64`. A function that writes its result into an `out` parameter returns it instead.

pub mod animation;
pub mod contain;
pub mod core;
pub mod graphic;
pub mod tool;
pub mod zrender;

#[path = "Element.rs"]
pub mod element;
#[path = "Handler.rs"]
pub mod handler;
#[path = "Storage.rs"]
pub mod storage;

pub use element::{El, Element, ElementAnimateConfig, ElementEvent, ElementHooks};
pub use zrender::{PainterBase, ZRender, ZRenderInitOpt};
