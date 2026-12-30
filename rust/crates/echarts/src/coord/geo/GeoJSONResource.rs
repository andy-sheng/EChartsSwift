// Ported from echarts/src/coord/geo/GeoJSONResource.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, parse, Object, Str, Value};
use zrender::core::{platform, BoundingRect};

use super::geoTypes::GeoSource;
use super::parseGeoJson::parseGeoJSON;
use super::Region;
// Built-in GEO fixer.
use super::fix::diaoyuIsland::fixDiaoyuIsland;
use super::fix::nanhai::fixNanhai;
use super::fix::textCoord::fixTextCoords;

const DEFAULT_NAME_PROPERTY: &str = "name";

#[derive(Clone)]
struct ParsedMap {
    regions: Rc<Vec<Rc<Region>>>,
    boundingRect: Option<BoundingRect>,
}

pub struct GeoJSONResource {
    _geoJSON: RefCell<Value>,
    _specialAreas: Value,
    _mapName: Str,

    /// Key: nameProperty
    _parsedMap: RefCell<HashMap<Str, ParsedMap>>,
}

impl GeoJSONResource {
    pub fn new(mapName: Str, geoJSON: &Value, specialAreas: &Value) -> GeoJSONResource {
        GeoJSONResource {
            _mapName: mapName,
            _specialAreas: specialAreas.clone(),

            // PENDING: delay the parse to the first usage to rapid up the FMP?
            _geoJSON: RefCell::new(parseInput(geoJSON)),
            _parsedMap: RefCell::default(),
        }
    }

    /// @param nameMap can be null/undefined
    /// @param nameProperty can be null/undefined
    pub fn load(&self, nameMap: &Value, nameProperty: &Value) -> GeoSource {
        let nameProperty = if nameProperty.truthy() { nameProperty.to_js_string() } else { DEFAULT_NAME_PROPERTY.into() };

        let known = self._parsedMap.borrow().get(&*nameProperty).cloned();
        let parsed = known.unwrap_or_else(|| {
            let rawRegions = self._parseToRegions(&nameProperty);
            let boundingRect = calculateBoundingRect(&rawRegions);
            let regions = Rc::new(rawRegions.into_iter().map(Rc::new).collect());
            let parsed = ParsedMap { regions, boundingRect };
            self._parsedMap.borrow_mut().insert(Str::new(&nameProperty), parsed.clone());
            parsed
        });

        // Try use the alias in geoNameMap
        let nameMap = nameMap.as_object().filter(|nameMap| !nameMap.is_empty());
        let regions = match nameMap {
            None => parsed.regions,
            Some(nameMap) => {
                let rename = |region: &Rc<Region>| match nameMap.get(&region.name) {
                    Some(regionName) => Rc::new(region.cloneShallow(Str::new(&regionName.to_js_string()))),
                    None => region.clone(),
                };
                Rc::new(parsed.regions.iter().map(rename).collect())
            }
        };
        let regionsMap = regions.iter().map(|region| (region.name.clone(), region.clone())).collect();

        GeoSource { regions, boundingRect: parsed.boundingRect.unwrap_or_default(), regionsMap: Rc::new(regionsMap) }
    }

    fn _parseToRegions(&self, nameProperty: &str) -> Vec<Region> {
        let mapName = &self._mapName;
        let mut rawRegions = parseGeoJSON(&mut self._geoJSON.borrow_mut(), nameProperty);

        fixNanhai(mapName, &mut rawRegions);

        for region in &mut rawRegions {
            fixTextCoords(mapName, region);
            fixDiaoyuIsland(mapName, region);

            // Some area like Alaska in USA map needs to be tansformed
            // to look better
            let specialArea = self._specialAreas.get(&region.name);
            if specialArea.truthy() {
                let size = |key: &str| Some(specialArea.get(key)).filter(|size| size.truthy()).map(Value::to_number);
                region.transformTo(
                    specialArea.get("left").to_number(),
                    specialArea.get("top").to_number(),
                    size("width"),
                    size("height"),
                );
            }
        }

        rawRegions
    }

    /// Only for exporting to users.
    /// **MUST NOT** used internally.
    pub fn getMapForUser(&self) -> Object {
        let geoJSON = self._geoJSON.borrow();
        obj! {
            // For backward compatibility, use geoJson
            // PENDING: it has been returning them without clone.
            // do we need to avoid outsite modification?
            geoJson: geoJSON.clone(),
            geoJSON: geoJSON.clone(),
            specialAreas: self._specialAreas.clone(),
        }
    }
}

fn calculateBoundingRect(regions: &[Region]) -> Option<BoundingRect> {
    regions.iter().map(|region| region.getBoundingRect(None)).reduce(|mut rect, regionRect| {
        rect.union(&regionRect);
        rect
    })
}

fn parseInput(source: &Value) -> Value {
    let Some(text) = source.as_str() else { return source.clone() };
    parse(text).unwrap_or_else(|e| {
        platform::log(&format!("Invalid geoJson format\n{e:?}"));
        Value::Undefined
    })
}
