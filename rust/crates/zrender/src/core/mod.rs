pub mod bbox;
pub mod curve;
pub mod env;
pub mod event;
pub mod jsMath;
pub mod matrix;
pub mod platform;
pub mod vector;

// A module and a type cannot have the same name. The files are named like upstream's.
#[path = "BoundingRect.rs"]
mod bounding_rect;
#[path = "Eventful.rs"]
mod eventful;
#[path = "LRU.rs"]
mod lru;
#[path = "OrientedBoundingRect.rs"]
mod oriented_bounding_rect;
#[path = "PathProxy.rs"]
mod path_proxy;
#[path = "Point.rs"]
mod point;
#[path = "Transformable.rs"]
mod transformable;

pub use bounding_rect::{BoundingRect, BoundingRectIntersectOpt, IntersectContext};
pub use eventful::{EventProcessor, Eventful, HandlerId};
pub use oriented_bounding_rect::OrientedBoundingRect;
pub(crate) use path_proxy::Reader;
pub use lru::LRU;
pub use path_proxy::{normalizeArcAngles, PathProxy, PathRebuilder, CMD};
pub use point::Point;
pub use transformable::{Transformable, TRANSFORMABLE_PROPS};
