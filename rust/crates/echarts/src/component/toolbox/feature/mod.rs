#[path = "Brush.rs"]
mod brush;
#[path = "DataView.rs"]
mod data_view;
#[path = "DataZoom.rs"]
mod data_zoom;
#[path = "MagicType.rs"]
mod magic_type;
#[path = "Restore.rs"]
mod restore;
#[path = "SaveAsImage.rs"]
mod save_as_image;

pub use brush::BrushFeature;
pub use data_view::{installDataView, DataViewFeature};
pub use data_zoom::{installDataZoom, DataZoomFeature};
pub use magic_type::{installMagicType, MagicType};
pub use restore::{installRestore, RestoreOption};
pub use save_as_image::SaveAsImage;
