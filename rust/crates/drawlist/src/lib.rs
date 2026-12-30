//! The frames of a chart as data. Hand-written, not a translation.
//!
//! What happens to one element, and which state outlives it, follows zrender/src/canvas/graphic.ts `brush`; the order of
//! the layers follows canvas/Painter.ts. `format` describes the result. A host needs no knowledge of zrender, only one
//! function that is a `switch` over the instructions.

mod font;
pub mod format;
mod paint;
mod painter;
mod path;
mod recorder;
mod resources;

pub use font::{Family, Font};
pub use painter::{record_image, DrawListPainter};
pub use recorder::Recorder;
