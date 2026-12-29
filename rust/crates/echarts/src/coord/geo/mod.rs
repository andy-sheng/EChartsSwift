pub mod fix;
#[path = "Geo.rs"]
#[allow(clippy::module_inception)]
mod geo;
pub mod geoCreator;
#[path = "GeoJSONResource.rs"]
mod geo_json_resource;
#[path = "GeoModel.rs"]
pub mod geo_model;
pub mod geoSourceManager;
#[path = "GeoSVGResource.rs"]
mod geo_svg_resource;
pub mod geoTypes;
pub mod parseGeoJson;
pub mod prepareCustom;
#[path = "Region.rs"]
pub mod region;

pub use geo::{geo2DDimensions, geoOf, Geo, GeoOpt};
pub use geoTypes::{GeoProjection, GeoResourceType, GeoSource};
pub use geo_json_resource::GeoJSONResource;
pub use geo_model::GeoModelHooks;
pub use geo_svg_resource::{GeoSVGGraphicRecord, GeoSVGResource};
pub use region::Region;
