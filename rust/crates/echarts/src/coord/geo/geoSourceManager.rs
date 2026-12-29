// Ported from echarts/src/coord/geo/geoSourceManager.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Object, Str, Value};
use zrender::core::platform;

use super::geoTypes::{GeoResourceType, GeoSource};
use super::{GeoJSONResource, GeoSVGResource};

#[derive(Clone)]
pub enum GeoResource {
    GeoJSON(Rc<GeoJSONResource>),
    GeoSVG(Rc<GeoSVGResource>),
}

impl GeoResource {
    pub fn type_(&self) -> GeoResourceType {
        match self {
            GeoResource::GeoJSON(_) => GeoResourceType::GeoJSON,
            GeoResource::GeoSVG(_) => GeoResourceType::GeoSVG,
        }
    }

    pub fn load(&self, nameMap: &Value, nameProperty: &Value) -> GeoSource {
        match self {
            GeoResource::GeoJSON(resource) => resource.load(nameMap, nameProperty),
            GeoResource::GeoSVG(resource) => resource.load(),
        }
    }
}

thread_local! {
    static storage: RefCell<HashMap<Str, GeoResource>> = RefCell::default();
}

/// Compatible with previous `echarts.registerMap`.
///
/// @usage
/// ```js
///
/// echarts.registerMap('USA', geoJson, specialAreas);
///
/// echarts.registerMap('USA', {
///     geoJson: geoJson,
///     specialAreas: {...}
/// });
/// echarts.registerMap('USA', {
///     geoJSON: geoJson,
///     specialAreas: {...}
/// });
///
/// echarts.registerMap('airport', {
///     svg: svg
/// }
/// ```
///
/// Note:
/// Do not support that register multiple geoJSON or SVG
/// one map name. Because different geoJSON and SVG have
/// different unit. It's not easy to make sure how those
/// units are mapping/normalize.
/// If intending to use multiple geoJSON or SVG, we can
/// use multiple geo coordinate system.
pub fn registerMap(mapName: &str, rawDef: &Value, rawSpecialAreas: &Value) {
    let mapName = Str::new(mapName);
    let svg = rawDef.get("svg");
    let resource = if svg.truthy() {
        // (Upstream also takes a parsed document.)
        GeoResource::GeoSVG(Rc::new(GeoSVGResource::new(mapName.clone(), Str::new(&svg.to_js_string()))))
    } else {
        // Recommend:
        //     echarts.registerMap('eu', { geoJSON: xxx, specialAreas: xxx });
        // Backward compatibility:
        //     echarts.registerMap('eu', geoJSON, specialAreas);
        //     echarts.registerMap('eu', { geoJson: xxx, specialAreas: xxx });
        let geoJSON = rawDef.get("geoJson").or_falsy_ref(rawDef.get("geoJSON"));
        let (geoJSON, specialAreas) = if geoJSON.truthy() && !rawDef.get("features").truthy() {
            (geoJSON, rawDef.get("specialAreas"))
        } else {
            (rawDef, rawSpecialAreas)
        };
        GeoResource::GeoJSON(Rc::new(GeoJSONResource::new(mapName.clone(), geoJSON, specialAreas)))
    };
    storage.with_borrow_mut(|resources| resources.insert(mapName, resource));
}

pub fn getGeoResource(mapName: &str) -> Option<GeoResource> {
    storage.with_borrow(|resources| resources.get(mapName).cloned())
}

/// Only for exporting to users.
/// **MUST NOT** used internally.
pub fn getMapForUser(mapName: &str) -> Option<Object> {
    match getGeoResource(mapName)? {
        GeoResource::GeoJSON(resource) => Some(resource.getMapForUser()),
        // Do not support return SVG until some real requirement come.
        GeoResource::GeoSVG(_) => None,
    }
}

/// @return `None` if the map does not exist
pub fn load(mapName: &str, nameMap: &Value, nameProperty: &Value) -> Option<GeoSource> {
    let resource = getGeoResource(mapName);

    if resource.is_none() {
        platform::log(&format!("Map {mapName} not exists. The GeoJSON of the map must be provided."));
    }

    Some(resource?.load(nameMap, nameProperty))
}
