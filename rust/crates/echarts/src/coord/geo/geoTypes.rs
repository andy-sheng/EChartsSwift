// Ported from echarts/src/coord/geo/geoTypes.ts — keep in sync with upstream

use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Func, Str, Value};
use zrender::core::BoundingRect;
use zrender::El;

use super::Region;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeoResourceType {
    GeoJSON,
    GeoSVG,
}

/// What `load` of a resource returns
#[derive(Clone)]
pub struct GeoSource {
    pub boundingRect: BoundingRect,
    pub regions: Rc<Vec<Rc<Region>>>,
    /// Key: region.name
    pub regionsMap: Rc<HashMap<Str, Rc<Region>>>,
}

/// upstream: the member `isGeoSVGGraphicRoot` of the group
#[derive(Default)]
pub struct GeoSVGGraphicRoot;

impl GeoSVGGraphicRoot {
    pub fn mark(root: &El) {
        root.inner::<GeoSVGGraphicRoot>();
    }

    pub fn is(el: &El) -> bool {
        el.tryInner::<GeoSVGGraphicRoot>().is_some()
    }
}

/// The projection of the option: `{project, unproject, stream}`
#[derive(Clone)]
pub struct GeoProjection {
    project: Func,
    unproject: Func,
    /// Projection stream compatitable to d3-geo projection stream.
    ///
    /// When rotate projection is used. It may have antimeridian artifacts.
    /// So we need to introduce the fule projection stream to do antimeridian clipping.
    ///
    /// project will be ignored if projectStream is given.
    pub stream: Option<Func>,
}

impl GeoProjection {
    /// @return `None` unless `project` and `unproject` are both provided
    pub fn new(option: &Value) -> Option<GeoProjection> {
        Some(GeoProjection {
            project: option.get("project").as_func()?.clone(),
            unproject: option.get("unproject").as_func()?.clone(),
            stream: option.get("stream").as_func().cloned(),
        })
    }

    /// projection may return null point.
    pub fn project(&self, point: [f64; 2]) -> Option<[f64; 2]> {
        call(&self.project, point)
    }

    /// projection may return null point.
    pub fn unproject(&self, point: [f64; 2]) -> Option<[f64; 2]> {
        call(&self.unproject, point)
    }
}

fn call(func: &Func, point: [f64; 2]) -> Option<[f64; 2]> {
    let result = (func.0)(&[point.to_vec().into()]);
    result.truthy().then(|| [result.at(0).to_number(), result.at(1).to_number()])
}
