// Ported from echarts/src/coord/geo/Geo.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};
use zrender::core::matrix::MatrixArray;
use zrender::core::{platform, BoundingRect};

use super::geoTypes::{GeoProjection, GeoResourceType};
use super::{geoSourceManager, Region};
use crate::coord::view::{useLegacyViewCoordSysCenterBase, viewCoordSysCopyViewRect, viewCoordSysSetBoundingRect};
use crate::coord::{downcast, CoordinateSystem, CoordinateSystemClipArea, CoordinateSystemMaster, View};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::model::{ParsedModelFinder, SINGLE_REFERRING};

struct GeoDefaultParams {
    aspectScale: f64,
    invertLongitute: bool,
}

fn GEO_DEFAULT_PARAMS(type_: GeoResourceType) -> GeoDefaultParams {
    match type_ {
        GeoResourceType::GeoJSON => GeoDefaultParams { aspectScale: 0.75, invertLongitute: true },
        GeoResourceType::GeoSVG => GeoDefaultParams { aspectScale: 1.0, invertLongitute: false },
    }
}

pub const geo2DDimensions: [&str; 2] = ["lng", "lat"];

/// (Upstream lets the `Geo` be a `Transformable`, too, only for backward compatibility: see `View::tf`.)
pub struct Geo {
    // map type
    pub map: Str,
    pub resourceType: GeoResourceType,

    pub view: Rc<View>,
    pub name: Str,

    // Only store specified name coord via `addGeoCoord`.
    _nameCoordMap: RefCell<HashMap<Str, Value>>,
    _regionsMap: Rc<HashMap<Str, Rc<Region>>>,
    _clip: bool,
    pub regions: Rc<Vec<Rc<Region>>>,
    pub aspectScale: f64,

    pub projection: Option<GeoProjection>,
    // Injected outside
    pub model: RefCell<Weak<ComponentModel>>,
}

pub struct GeoOpt<'a> {
    pub projection: Value,
    // Specify name alias
    pub nameMap: Value,
    pub nameProperty: Value,
    pub aspectScale: Value,
    pub api: &'a Api,
    pub ecModel: &'a GlobalModel,
    pub clip: Value,
}

impl Geo {
    /// @return `None` if the map does not exist, for which upstream throws
    pub fn new(name: &str, map: &str, opt: GeoOpt) -> Option<Rc<Geo>> {
        let source = geoSourceManager::load(map, &opt.nameMap, &opt.nameProperty)?;
        let resourceType = geoSourceManager::getGeoResource(map)?.type_();
        let regions = source.regions;
        let defaultParams = GEO_DEFAULT_PARAMS(resourceType);

        // Not invert longitude if projection exits.
        let invertLongitute = if opt.projection.truthy() { false } else { defaultParams.invertLongitute };

        let view = View::new(invertLongitute, useLegacyViewCoordSysCenterBase(opt.ecModel, opt.api));

        let projection = if !opt.projection.truthy() {
            None
        } else if resourceType == GeoResourceType::GeoSVG {
            // Do some check
            platform::log(&format!(
                "Map {map} with SVG source can't use projection. Only GeoJSON source supports projection."
            ));
            None
        } else {
            let projection = GeoProjection::new(&opt.projection);
            if projection.is_none() {
                platform::log("project and unproject must be both provided in the projeciton.");
            }
            projection
        };

        let boundingRect = match &projection {
            // Can't reuse the raw bounding rect
            Some(projection) => {
                let regionRects = regions.iter().map(|region| region.getBoundingRect(Some(projection)));
                let union = |mut rect: BoundingRect, regionRect: BoundingRect| {
                    rect.union(&regionRect);
                    rect
                };
                regionRects.reduce(union).unwrap_or_default()
            }
            None => source.boundingRect,
        };
        viewCoordSysSetBoundingRect(&view, boundingRect.x, boundingRect.y, boundingRect.width, boundingRect.height);

        // aspectScale and invertLongitute actually is the parameters default raw projection.
        // So we ignore them if projection is given.

        // Ignore default aspect scale if projection exits.
        let aspectScale =
            if projection.is_some() { 1.0 } else { opt.aspectScale.or(defaultParams.aspectScale).to_number() };

        Some(Rc::new(Geo {
            map: Str::new(map),
            resourceType,
            view,
            name: Str::new(name),
            _nameCoordMap: RefCell::default(),
            _regionsMap: source.regionsMap,
            _clip: opt.clip.truthy(),
            regions,
            aspectScale,
            projection,
            model: RefCell::default(),
        }))
    }

    pub fn getRegion(&self, name: &str) -> Option<Rc<Region>> {
        self._regionsMap.get(name).cloned()
    }

    pub fn getRegionByCoord(&self, coord: [f64; 2]) -> Option<Rc<Region>> {
        let isAt = |region: &&Rc<Region>| region.type_() == GeoResourceType::GeoJSON && region.contain(coord);
        self.regions.iter().find(isAt).cloned()
    }

    /// Add geoCoord for indexing by name
    pub fn addGeoCoord(&self, name: Str, geoCoord: Value) {
        self._nameCoordMap.borrow_mut().insert(name, geoCoord);
    }

    /// Get geoCoord by name
    pub fn getGeoCoord(&self, name: &str) -> Option<[f64; 2]> {
        // Calculate center only on demand.
        let known = self._nameCoordMap.borrow().get(name).filter(|geoCoord| geoCoord.truthy()).map(toCoord);
        known.or_else(|| Some(self._regionsMap.get(name)?.getCenter()))
    }

    /// @return `None` for a region that does not exist or a point that the projection does not have
    pub fn dataToPoint(&self, data: [f64; 2], noRoam: bool) -> Option<[f64; 2]> {
        let data = match &self.projection {
            // projection may return null point.
            Some(projection) => projection.project(data)?,
            None => data,
        };
        Some(self.view.dataToPoint(data, noRoam))
    }

    /// `dataToPoint` of what a user can give: a coordinate or the name of a region
    pub fn valueToPoint(&self, data: &Value) -> Option<[f64; 2]> {
        let data = match data.as_str() {
            // Map area name to geoCoord
            Some(name) => self.getGeoCoord(name)?,
            None => toCoord(Some(data).filter(|data| data.truthy())?),
        };
        self.dataToPoint(data, false)
    }

    pub fn pointToData(&self, point: [f64; 2]) -> Option<[f64; 2]> {
        let point = match &self.projection {
            // projection may return null point.
            // (Upstream gives the pixel to `unproject`, and the result of it to the view.)
            Some(projection) => projection.unproject(point),
            None => Some(point),
        };
        // FIXME: if no `point`, should return [NaN, NaN], rather than undefined.
        //  null/undefined has special meaning in `convertFromPixel`.
        point.map(|point| self.view.pointToData(point))
    }

    /// Whether the coordinate system of the finder is this one
    fn isTarget(&self, finder: &ParsedModelFinder) -> bool {
        let coordSys = getCoordSys(finder);
        coordSys.is_some_and(|coordSys| Rc::as_ptr(&coordSys).cast::<()>() == (self as *const Geo).cast::<()>())
    }
}

fn toCoord(data: &Value) -> [f64; 2] {
    [data.at(0).to_number(), data.at(1).to_number()]
}

/// `model.coordinateSystem` as a `Geo`
pub fn geoOf(model: &ComponentModel) -> Option<Rc<Geo>> {
    downcast(model.series.coordinateSystem.borrow().clone()?)
}

impl CoordinateSystemMaster for Geo {
    fn dimensions(&self) -> Vec<Str> {
        geo2DDimensions.map(Str::from).to_vec()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self.model.borrow().upgrade()
    }

    fn convertToPixel(&self, _: &GlobalModel, finder: &ParsedModelFinder, value: &Value, _opt: &Value) -> Option<Value> {
        if !self.isTarget(finder) {
            return None;
        }
        self.valueToPoint(value).map(|point| point.to_vec().into())
    }

    fn convertFromPixel(&self, _: &GlobalModel, finder: &ParsedModelFinder, pixel: &Value, _opt: &Value) -> Option<Value> {
        if !self.isTarget(finder) {
            return None;
        }
        self.pointToData(toCoord(pixel)).map(|data| data.to_vec().into())
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        CoordinateSystemMaster::containPoint(&*self.view, point)
    }
}

impl CoordinateSystem for Geo {
    fn type_(&self) -> &'static str {
        "geo"
    }

    fn dimensions(&self) -> Vec<Str> {
        geo2DDimensions.map(Str::from).to_vec()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self.model.borrow().upgrade()
    }

    fn dataToPoint(&self, data: &[Value], _clamp: bool) -> [f64; 2] {
        let point = match data {
            [name] => self.valueToPoint(name),
            _ => {
                let point = |index: usize| data.get(index).map_or(f64::NAN, Value::to_number);
                self.dataToPoint([point(0), point(1)], false)
            }
        };
        point.unwrap_or([f64::NAN; 2])
    }

    fn pointToData(&self, point: [f64; 2], _clamp: bool) -> Vec<f64> {
        self.pointToData(point).map_or(Vec::new(), |data| data.to_vec())
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        CoordinateSystemMaster::containPoint(&*self.view, point)
    }

    fn getArea(&self, tolerance: f64) -> Option<CoordinateSystemClipArea> {
        let mut rect = viewCoordSysCopyViewRect(&self.view);
        rect.x -= tolerance;
        rect.y -= tolerance;
        rect.width += 2.0 * tolerance;
        rect.height += 2.0 * tolerance;
        Some(CoordinateSystemClipArea::Rect(rect))
    }

    fn shouldClip(&self) -> bool {
        self._clip
    }

    fn getViewRect(&self) -> Option<BoundingRect> {
        Some(self.view.getViewRect())
    }

    fn getRoamTransform(&self) -> Option<MatrixArray> {
        Some(self.view.getRoamTransform())
    }
}

fn getCoordSys(finder: &ParsedModelFinder) -> Option<Rc<dyn CoordinateSystem>> {
    let coordSysOf = |model: &ComponentModel| model.series.coordinateSystem.borrow().clone();
    if let Some(geoModel) = finder.model("geo") {
        return coordSysOf(geoModel);
    }
    let seriesModel = finder.model("series")?;
    // For map series.
    coordSysOf(seriesModel)
        .or_else(|| coordSysOf(seriesModel.getReferringComponents("geo", SINGLE_REFERRING).models.first()?))
}
