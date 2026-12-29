pub mod constants;
pub mod helper;
pub mod shape;

// A module and a type cannot have the same name. The files are named like upstream's.
#[path = "CompoundPath.rs"]
mod compound_path;
#[path = "Displayable.rs"]
mod displayable;
#[path = "Group.rs"]
mod group;
#[path = "Image.rs"]
mod image;
#[path = "IncrementalDisplayable.rs"]
mod incremental_displayable;
#[path = "Path.rs"]
mod path;
#[path = "TSpan.rs"]
mod tspan;
#[path = "Text.rs"]
mod text;

pub use compound_path::{CompoundPath, CompoundPathShape};
pub use group::{groupBoundingRect, Group};
pub use helper::image::{PixelImage, SceneImage};
pub use image::{ImageData, ZRImage};
pub use incremental_displayable::{IncrementalData, IncrementalDisplayable, INCREMENTAL_ID_TRUE_COMPAT};
pub use path::{Path, PathData};
pub use text::{makeFont, normalizeCssArray, normalizeTextStyle, parseFontSize, TextData, ZRText};
pub use tspan::TSpan;
