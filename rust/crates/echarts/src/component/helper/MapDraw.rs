// Ported from echarts/src/component/helper/MapDraw.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{num_to_string, obj, Func, Object, Str, Value};
use zrender::core::vector::applyTransform;
use zrender::graphic::shape::{PolygonShape, PolylineShape, RectShape};
use zrender::graphic::{CompoundPath, Group, Path};
use zrender::El;

use super::roamHelper::updateRoamControllerSimply;
use super::RoamController;
use crate::chart::map::getHostGeoModel;
use crate::coord::geo::region::{GeoJSONGeometry, Points};
use crate::coord::geo::{geoOf, geoSourceManager, geo_model, Geo, GeoResourceType, GeoSVGGraphicRecord};
use crate::coord::geo::geoSourceManager::GeoResource;
use crate::coord::view::{
    applyViewCoordSysTransToElement, viewCoordSysCopyTrans, viewCoordSysCopyViewRect, VIEW_COORD_SYS_TRANS_RAW,
    VIEW_COORD_SYS_TRANS_ROAM,
};
use crate::coord::{CoordinateSystem, View};
use crate::core::Api;
use crate::data::{SeriesData, INVALID_INDEX};
use crate::label::labelStyle::{
    getLabelStatesModels, seriesLabelFetcher, setLabelStyle, DefaultText, LabelFetcher, SetLabelStyleOpt,
};
use crate::model::{ComponentModel, GlobalModel, Model};
use crate::util::decal::createOrUpdatePatternFromDecal;
use crate::util::graphic::setTooltipConfig;
use crate::util::innerStore::getECData;
use crate::util::states::{enableComponentHighDownFeatures, setDefaultStateProxy, toggleHoverEmphasis};
use crate::util::types::getECElement;

/// Only these tags enable use `itemStyle` if they are named in SVG.
/// Other tags like <text> <tspan> <image> might not suitable for `itemStyle`.
/// They will not be considered to be styled until some requirements come.
const OPTION_STYLE_ENABLED_TAGS: [&str; 7] = ["rect", "circle", "line", "ellipse", "polygon", "polyline", "path"];

/// upstream: `STATE_TRIGGER_TAG_MAP` and `LABEL_HOST_MAP`, which are the same
fn isStateTriggerAndLabelHost(tag: &str) -> bool {
    OPTION_STYLE_ENABLED_TAGS.contains(&tag) || tag == "g"
}

/// upstream: `mapLabelRaw`
#[derive(Default)]
struct MapLabelRaw {
    ignore: Cell<bool>,
}

fn getFixedItemStyle(model: &Model) -> Object {
    let mut itemStyle = model.getItemStyle(&[], None);
    let areaColor = model.get("areaColor");

    // If user want the color not to be changed when hover,
    // they should both set areaColor and color to be null.
    if !areaColor.is_nullish() {
        itemStyle.set("fill", areaColor);
    }

    itemStyle
}

// Only stroke can be used for line.
// Using fill in style if stroke not exits.
// TODO Not sure yet. Perhaps a separate `lineStyle`?
fn fixLineStyle(style: &mut Object) {
    let stroke = style.at("stroke").clone().or_falsy(style.at("fill").clone());
    style.set("stroke", stroke);
    style.set("fill", Value::Null);
}

/// What the elements of one region name share
struct RegionInfo {
    regionName: Str,
    regionGroup: El,
    dataIdx: Option<usize>,
    regionModel: Model,
}

pub struct MapDraw {
    uid: Str,

    _controller: Rc<RoamController>,

    pub group: El,

    /// This flag is used to make sure that only one among
    /// `pan`, `zoom`, `click` can occurs, otherwise 'selected'
    /// action may be triggered when `pan`, which is unexpected.
    _mouseDownFlag: Rc<Cell<bool>>,

    _transformGroup: El,

    _regionsGroup: El,

    _regionsGroupByName: RefCell<HashMap<Str, El>>,

    _svgMapName: RefCell<Option<Str>>,

    _svgGroup: El,

    _svgGraphicRecord: RefCell<Option<Rc<GeoSVGGraphicRecord>>>,

    // A name may correspond to multiple graphics.
    // Used as event dispatcher.
    _svgDispatcherMap: RefCell<HashMap<Str, Vec<El>>>,
}

thread_local!(static NEXT_UID: Cell<u32> = const { Cell::new(0) });

impl MapDraw {
    pub fn new(api: &Api) -> Rc<MapDraw> {
        let group = Group::new();
        let transformGroup = Group::new();
        group.add(&transformGroup);

        let regionsGroup = Group::new();
        let svgGroup = Group::new();
        transformGroup.add(&regionsGroup);
        transformGroup.add(&svgGroup);

        Rc::new(MapDraw {
            uid: format!("ec_map_draw_{}", NEXT_UID.replace(NEXT_UID.get() + 1)).into(),
            _controller: RoamController::new(&api.getZr()),
            group,
            _mouseDownFlag: Rc::default(),
            _transformGroup: transformGroup,
            _regionsGroup: regionsGroup,
            _regionsGroupByName: RefCell::default(),
            _svgMapName: RefCell::default(),
            _svgGroup: svgGroup,
            _svgGraphicRecord: RefCell::default(),
            _svgDispatcherMap: RefCell::default(),
        })
    }

    /// (Upstream also gets the view, which it does not use any more.)
    pub fn draw(&self, mapOrGeoModel: &Rc<ComponentModel>, ecModel: &GlobalModel, api: &Api, payload: &Value) {
        // Map series has data. GEO model that controlled by map series
        // will be assigned with map data. Other GEO model has no data.
        let mut data = mapOrGeoModel.isSeries().then(|| mapOrGeoModel.getData());
        if isGeoModel(mapOrGeoModel) {
            ecModel.eachRawSeriesByType("map", |mapSeries, _| {
                let hostGeoModel = getHostGeoModel(mapSeries);
                if data.is_none() && hostGeoModel.is_some_and(|geoModel| Rc::ptr_eq(&geoModel, mapOrGeoModel)) {
                    data = Some(mapSeries.getData());
                }
            });
        }

        // (There is none if the map does not exist, for which upstream throws much earlier.)
        let Some(geo) = geoOf(mapOrGeoModel) else { return };
        let viewCoordSys = &geo.view;

        let regionsGroup = &self._regionsGroup;
        let transformGroup = &self._transformGroup;

        // No animation when first draw or in action
        let isFirstDraw = regionsGroup.children().is_empty() || payload.truthy();

        let mut clipRect = None;
        if geo.shouldClip() {
            let rect = viewCoordSysCopyViewRect(viewCoordSys);
            clipRect = Some(rect);
            let shape = RectShape { x: rect.x, y: rect.y, width: rect.width, height: rect.height, ..Default::default() };
            self.group.setClipPath(&Path::new(shape));
        } else {
            self.group.removeClipPath();
        }

        applyViewCoordSysTransToElement(
            transformGroup,
            VIEW_COORD_SYS_TRANS_ROAM,
            viewCoordSys,
            if isFirstDraw { None } else { Some(&**mapOrGeoModel) },
        );

        let data = data.as_ref();
        let isVisualEncodedByVisualMap = data
            .is_some_and(|data| data.getVisual("visualMeta").as_array().is_some_and(|visualMeta| !visualMeta.is_empty()));

        match geo.resourceType {
            GeoResourceType::GeoJSON => {
                self._buildGeoJSON(viewCoordSys, api, &geo, mapOrGeoModel, data, isVisualEncodedByVisualMap);
            }
            GeoResourceType::GeoSVG => {
                self._buildSVG(viewCoordSys, api, &geo, mapOrGeoModel, data, isVisualEncodedByVisualMap);
            }
        }

        let weakModel = Rc::downgrade(mapOrGeoModel);
        let mouseDownFlag = self._mouseDownFlag.clone();
        updateRoamControllerSimply(
            mapOrGeoModel,
            api,
            &self._controller,
            Rc::new(move |_e, x, y| {
                let geo = weakModel.upgrade().and_then(|mapOrGeoModel| geoOf(&mapOrGeoModel));
                geo.is_some_and(|geo| CoordinateSystem::containPoint(&*geo, [x, y]))
            }),
            clipRect,
            Some(Rc::new(move |_| mouseDownFlag.set(false))),
            false.into(), // Default roam type.
            true,
        );

        self._updateMapSelectHandler(mapOrGeoModel, regionsGroup);
    }

    pub fn __updateOnOwnRoam(&self, mapOrGeoModel: &ComponentModel) {
        if let Some(geo) = geoOf(mapOrGeoModel) {
            applyViewCoordSysTransToElement(&self._transformGroup, VIEW_COORD_SYS_TRANS_ROAM, &geo.view, None);
        }
    }

    fn _buildGeoJSON(
        &self,
        viewCoordSys: &View,
        api: &Api,
        geo: &Geo,
        mapOrGeoModel: &Rc<ComponentModel>,
        data: Option<&Rc<SeriesData>>,
        isVisualEncodedByVisualMap: bool,
    ) {
        let mut regionsInfo: Vec<RegionInfo> = Vec::new();
        let mut regionsInfoByName: HashMap<Str, usize> = HashMap::new();
        let regionsGroup = &self._regionsGroup;
        let projection = geo.projection.as_ref();
        let projectionStream = projection.and_then(|projection| projection.stream.as_ref());

        let transMt = viewCoordSysCopyTrans(viewCoordSys, VIEW_COORD_SYS_TRANS_RAW).getLocalTransform();

        let transformPoint = |point: [f64; 2], project: bool| {
            let point = match projection.filter(|_| project) {
                // projection may return null point.
                Some(projection) => projection.project(point)?,
                None => point,
            };
            Some(applyTransform(point, &transMt))
        };

        // If projectionStream is provided. Use it instead of single point project.
        let transformPolygonPoints = |inPoints: &Points| -> Option<Rc<Points>> {
            let toPoint = |point: &[f64; 2]| transformPoint(*point, projectionStream.is_none());
            Some(Rc::new(inPoints.iter().filter_map(toPoint).collect()))
        };

        regionsGroup.removeAll();

        // Only when the resource is GeoJSON, there is `geo.regions`.
        for region in &*geo.regions {
            let regionName = &region.name;

            // Consider in GeoJson properties.name may be duplicated, for example,
            // there is multiple region named "United Kindom" or "France" (so many
            // colonies). And it is not appropriate to merge them in geo, which
            // will make them share the same label and bring trouble in label
            // location calculation.
            let index = *regionsInfoByName.entry(regionName.clone()).or_insert_with(|| {
                let regionGroup = Group::new();
                regionsGroup.add(&regionGroup);

                let dataIdx = data.and_then(|data| data.indexOfName(regionName));
                let regionModel = match data {
                    Some(data) if !isGeoModel(mapOrGeoModel) => match dataIdx {
                        Some(dataIdx) => data.getItemModel(dataIdx),
                        None => Model::child(Value::Undefined, mapOrGeoModel),
                    },
                    _ => geo_model::getRegionModel(mapOrGeoModel, regionName),
                };

                let silent = regionModel.getIgnoreParent("silent");
                if !silent.is_nullish() {
                    regionGroup.silent.set(silent.truthy());
                }

                regionsInfo.push(RegionInfo { regionName: regionName.clone(), regionGroup, dataIdx, regionModel });
                regionsInfo.len() - 1
            });
            let RegionInfo { regionGroup, dataIdx, regionModel, .. } = &regionsInfo[index];

            let mut polygonSubpaths: Vec<El> = Vec::new();
            let mut polylineSubpaths: Vec<El> = Vec::new();

            for geometry in region.geometries() {
                match geometry {
                    // Polygon and MultiPolygon
                    GeoJSONGeometry::Polygon(geometry) => {
                        let mut addPolygon = |poly: &Points| {
                            let points = transformPolygonPoints(poly);
                            polygonSubpaths.push(Path::new(PolygonShape { points, ..Default::default() }));
                        };
                        let polys = std::iter::once(&geometry.exterior).chain(&geometry.interiors);
                        match projectionStream {
                            Some(stream) => projectPolys(polys, stream, false).iter().for_each(addPolygon),
                            None => polys.for_each(&mut addPolygon),
                        }
                    }
                    // LineString and MultiLineString
                    GeoJSONGeometry::LineString(geometry) => {
                        let mut addPolyline = |points: &Points| {
                            let points = transformPolygonPoints(points);
                            polylineSubpaths.push(Path::new(PolylineShape { points, ..Default::default() }));
                        };
                        match projectionStream {
                            Some(stream) => projectPolys(geometry.points.iter(), stream, true).iter().for_each(addPolyline),
                            None => geometry.points.iter().for_each(&mut addPolyline),
                        }
                    }
                }
            }

            let centerPt = transformPoint(region.getCenter(), true);

            let createCompoundPath = |subpaths: Vec<El>, isLine: bool| {
                if subpaths.is_empty() {
                    return;
                }
                let compoundPath = CompoundPath::new(subpaths);
                compoundPath.culling.set(true);
                if let Some(path) = compoundPath.asPath() {
                    path.segmentIgnoreThreshold.set(1.0);
                }
                regionGroup.add(&compoundPath);

                applyOptionStyleForRegion(api, data, isVisualEncodedByVisualMap, &compoundPath, *dataIdx, regionModel);
                resetLabelForRegion(mapOrGeoModel, data, &compoundPath, regionName, regionModel, *dataIdx, centerPt);

                if isLine {
                    let mut style = compoundPath.style().clone();
                    fixLineStyle(&mut style);
                    compoundPath.setStyle(&style);
                    for state in ["emphasis", "select", "blur"] {
                        compoundPath.ensureState(state, |state| {
                            if let Some(style) = state.get_mut("style").and_then(Value::object_mut) {
                                fixLineStyle(style);
                            }
                        });
                    }
                }
            };

            createCompoundPath(polygonSubpaths, false);
            createCompoundPath(polylineSubpaths, true);
        }

        // Ensure children have been added to `regionGroup` before calling them.
        for RegionInfo { regionName, regionGroup, dataIdx, regionModel } in &regionsInfo {
            resetEventTriggerForRegion(mapOrGeoModel, data, regionGroup, regionName, regionModel, *dataIdx);
            resetTooltipForRegion(mapOrGeoModel, data, regionGroup, regionName, regionModel);
            resetStateTriggerForRegion(mapOrGeoModel, regionGroup, regionName, regionModel);
        }

        let groupByName = regionsInfo.into_iter().map(|info| (info.regionName, info.regionGroup)).collect();
        self._regionsGroupByName.replace(groupByName);
    }

    fn _buildSVG(
        &self,
        viewCoordSys: &View,
        api: &Api,
        geo: &Geo,
        mapOrGeoModel: &Rc<ComponentModel>,
        data: Option<&Rc<SeriesData>>,
        isVisualEncodedByVisualMap: bool,
    ) {
        let mapName = &geo.map;

        self._svgGroup.tfMut().copyTransform(&viewCoordSysCopyTrans(viewCoordSys, VIEW_COORD_SYS_TRANS_RAW));

        if self._svgResourceChanged(mapName) {
            self._freeSVG();
            self._useSVG(mapName);
        }

        let mut svgDispatcherMap: HashMap<Str, Vec<El>> = HashMap::new();

        let mut focusSelf = false;
        let svgGraphicRecord = self._svgGraphicRecord.borrow().clone();
        for namedItem in svgGraphicRecord.iter().flat_map(|record| &record.named) {
            // Note that we also allow different elements have the same name.
            // For example, a glyph of a city and the label of the city have
            // the same name and their tooltip info can be defined in a single
            // region option.

            let regionName = &namedItem.name;
            let svgNodeTagLower = namedItem.svgNodeTagLower;
            let el = &namedItem.el;

            let dataIdx = data.and_then(|data| data.indexOfName(regionName));
            let regionModel = if isGeoModel(mapOrGeoModel) {
                geo_model::getRegionModel(mapOrGeoModel, regionName)
            } else {
                crate::chart::map::getRegionModel(mapOrGeoModel, regionName)
            };

            if !el.isGroup() {
                if OPTION_STYLE_ENABLED_TAGS.contains(&svgNodeTagLower) {
                    applyOptionStyleForRegion(api, data, isVisualEncodedByVisualMap, el, dataIdx, &regionModel);
                }
                el.culling.set(true);
            }

            let silent = regionModel.getIgnoreParent("silent");
            if !silent.is_nullish() {
                el.silent.set(silent.truthy());
            }

            // We do not know how the SVG like so we'd better not to change z2.
            // Otherwise it might bring some unexpected result. For example,
            // an area hovered that make some inner city can not be clicked.
            getECElement(el).z2EmphasisLift.set(Some(0.0));

            // If self named:
            if namedItem.namedFrom.is_none() {
                // label should batter to be displayed based on the center of <g>
                // if it is named rather than displayed on each child.
                if isStateTriggerAndLabelHost(svgNodeTagLower) {
                    resetLabelForRegion(mapOrGeoModel, data, el, regionName, &regionModel, dataIdx, None);
                }

                resetEventTriggerForRegion(mapOrGeoModel, data, el, regionName, &regionModel, dataIdx);

                resetTooltipForRegion(mapOrGeoModel, data, el, regionName, &regionModel);

                if isStateTriggerAndLabelHost(svgNodeTagLower) {
                    let focus = resetStateTriggerForRegion(mapOrGeoModel, el, regionName, &regionModel);
                    if focus.is("self") {
                        focusSelf = true;
                    }
                    svgDispatcherMap.entry(regionName.clone()).or_default().push(el.clone());
                }
            }
        }
        self._svgDispatcherMap.replace(svgDispatcherMap);

        self._enableBlurEntireSVG(focusSelf, mapOrGeoModel);
    }

    fn _enableBlurEntireSVG(&self, focusSelf: bool, mapOrGeoModel: &ComponentModel) {
        // It's a little complicated to support blurring the entire geoSVG in series-map.
        // So do not support it until some requirements come.
        // At present, in series-map, only regions can be blurred.
        if focusSelf && isGeoModel(mapOrGeoModel) {
            let blurStyle = mapOrGeoModel.getModel(["blur", "itemStyle"]).getItemStyle(&[], None);
            // Only support `opacity` here. Because not sure that other props are suitable for
            // all of the elements generated by SVG (especially for Text/TSpan/Image/... ).
            let opacity = blurStyle.at("opacity");
            let Some(svgGraphicRecord) = self._svgGraphicRecord.borrow().clone() else { return };
            svgGraphicRecord.root.traverse(&mut |el| {
                if !el.isGroup() {
                    // PENDING: clear those settings to SVG elements when `_freeSVG`.
                    // (Currently it happen not to be needed.)
                    setDefaultStateProxy(el);
                    el.ensureState("blur", |state| {
                        // Do not overwrite the region style that already set from region option.
                        // (Upstream does not store the style that it creates here if there is none.)
                        if let Some(style) = state.get_mut("style").and_then(Value::object_mut) {
                            if style.at("opacity").is_nullish() && !opacity.is_nullish() {
                                style.set("opacity", opacity.clone());
                            }
                        }
                        // If `ensureState('blur').style = {}`, there will be default opacity.
                    });

                    // Enable `stateTransition` (animation).
                    el.ensureState("emphasis", |_| {});
                }
                false
            });
        }
    }

    pub fn remove(&self) {
        self._regionsGroup.removeAll();
        self._regionsGroupByName.take();
        self._svgGroup.removeAll();
        self._freeSVG();
        self._controller.disable();
    }

    pub fn findHighDownDispatchers(&self, name: &str, geoModel: &ComponentModel) -> Vec<El> {
        match geoOf(geoModel).map(|geo| geo.resourceType) {
            Some(GeoResourceType::GeoJSON) => self._regionsGroupByName.borrow().get(name).cloned().into_iter().collect(),
            Some(GeoResourceType::GeoSVG) => self._svgDispatcherMap.borrow().get(name).cloned().unwrap_or_default(),
            None => Vec::new(),
        }
    }

    fn _svgResourceChanged(&self, mapName: &Str) -> bool {
        self._svgMapName.borrow().as_ref() != Some(mapName)
    }

    fn _useSVG(&self, mapName: &Str) {
        if let Some(GeoResource::GeoSVG(resource)) = geoSourceManager::getGeoResource(mapName) {
            let svgGraphic = resource.useGraphic(&self.uid);
            self._svgGroup.add(&svgGraphic.root);
            self._svgGraphicRecord.replace(Some(svgGraphic));
            self._svgMapName.replace(Some(mapName.clone()));
        }
    }

    fn _freeSVG(&self) {
        let Some(mapName) = self._svgMapName.take() else { return };

        if let Some(GeoResource::GeoSVG(resource)) = geoSourceManager::getGeoResource(&mapName) {
            resource.freeGraphic(&self.uid);
        }
        self._svgGraphicRecord.take();
        self._svgDispatcherMap.take();
        self._svgGroup.removeAll();
    }

    /// FIXME: this is a temporarily workaround.
    /// When `geoRoam` the elements need to be reset in `MapView['render']`, because the props like
    /// `ignore` might have been modified by `LabelManager`, and `LabelManager#addLabelsOfSeries`
    /// will subsequently cache `defaultAttr` like `ignore`. If do not do this reset, the modified
    /// props will have no chance to be restored.
    /// Note: This reset should be after `clearStates` in `renderSeries` because `useStates` in
    /// `renderSeries` will cache the modified `ignore` to `el._normalState`.
    /// TODO:
    /// Use clone/immutable in `LabelManager`?
    pub fn resetForLabelLayout(&self) {
        self.group.traverse(&mut |el| {
            if let Some(label) = el.getTextContent() {
                label.ignore.set(label.inner::<MapLabelRaw>().ignore.get());
            }
            false
        });
    }

    fn _updateMapSelectHandler(&self, mapOrGeoModel: &ComponentModel, regionsGroup: &El) {
        regionsGroup.events.off(Some("mousedown"), None);
        regionsGroup.events.off(Some("click"), None);

        if mapOrGeoModel.get("selectedMode").truthy() {
            let mouseDownFlag = self._mouseDownFlag.clone();
            regionsGroup.events.on("mousedown", move |_| mouseDownFlag.set(true));

            let mouseDownFlag = self._mouseDownFlag.clone();
            regionsGroup.events.on("click", move |_| mouseDownFlag.set(false));
        }
    }
}

fn applyOptionStyleForRegion(
    api: &Api,
    data: Option<&Rc<SeriesData>>,
    isVisualEncodedByVisualMap: bool,
    el: &El,
    dataIndex: Option<usize>,
    regionModel: &Model,
) {
    // All of the path are using `itemStyle`, because
    // (1) Some SVG also use fill on polyline (The different between
    // polyline and polygon is "open" or "close" but not fill or not).
    // (2) For the common props like opacity, if some use itemStyle
    // and some use `lineStyle`, it might confuse users.
    // (3) Most SVG use <path>, where can not detect whether to draw a "line"
    // or a filled shape, so use `itemStyle` for <path>.

    let normalStyleModel = regionModel.getModel("itemStyle");
    let emphasisStyleModel = regionModel.getModel(["emphasis", "itemStyle"]);
    let blurStyleModel = regionModel.getModel(["blur", "itemStyle"]);
    let selectStyleModel = regionModel.getModel(["select", "itemStyle"]);

    // NOTE: DON'T use 'style' in visual when drawing map.
    // This component is used for drawing underlying map for both geo component and map series.
    let mut normalStyle = getFixedItemStyle(&normalStyleModel);
    let emphasisStyle = getFixedItemStyle(&emphasisStyleModel);
    let selectStyle = getFixedItemStyle(&selectStyleModel);
    let blurStyle = getFixedItemStyle(&blurStyleModel);

    // Update the itemStyle if has data visual
    if let Some(data) = data {
        // Only visual color of each item will be used. It can be encoded by visualMap
        // But visual color of series is used in symbol drawing

        // Visual color for each series is for the symbol draw
        let visual = |key: &str| match dataIndex {
            Some(dataIndex) => data.getItemVisual(dataIndex, key),
            None => data.getVisual(key),
        };
        let style = visual("style");
        let decal = visual("decal");
        if isVisualEncodedByVisualMap && style.get("fill").truthy() {
            normalStyle.set("fill", style.get("fill").clone());
        }
        if decal.truthy() {
            normalStyle.set("decal", createOrUpdatePatternFromDecal(&decal, api));
        }
    }

    // SVG text, tspan and image can be named but not supporeted
    // to be styled by region option yet.
    el.setStyle(&normalStyle);
    el.setStyleValue("strokeNoScale", true);
    el.ensureState("emphasis", |state| state.set("style", emphasisStyle));
    el.ensureState("select", |state| state.set("style", selectStyle));
    el.ensureState("blur", |state| state.set("style", blurStyle));

    // Enable blur
    setDefaultStateProxy(el);
}

/// `dataIdx`: Exist only if `data` exists.
/// `labelXY`: If not provided, use `textConfig.position: 'inside'`
fn resetLabelForRegion(
    mapOrGeoModel: &Rc<ComponentModel>,
    data: Option<&Rc<SeriesData>>,
    el: &El,
    regionName: &Str,
    regionModel: &Model,
    dataIdx: Option<usize>,
    labelXY: Option<[f64; 2]>,
) {
    let isGeo = isGeoModel(mapOrGeoModel);
    let isDataNaN = data.is_some_and(|data| {
        let value = dataIdx.zip(data.mapDimension("value")).map_or(f64::NAN, |(idx, dim)| data.get(&dim, idx));
        value.is_nan()
    });
    let itemLayout = data.zip(dataIdx).map(|(data, dataIdx)| data.getItemLayout(dataIdx)).unwrap_or_default();

    // In the following cases label will be drawn
    // 1. In map series and data value is NaN
    // 2. In geo component
    // 3. Region has no series legendIcon, which will be add a showLabel flag in mapSymbolLayout
    if isGeo || isDataNaN || itemLayout.get("showLabel").truthy() {
        // Consider dataIdx not found.
        let labelFetcher: Option<LabelFetcher> = if data.is_some() && dataIdx.is_none() {
            None
        } else if isGeo {
            // (Upstream has the name as the `labelDataIndex`.)
            let (weakModel, regionName) = (Rc::downgrade(mapOrGeoModel), regionName.clone());
            Some(Rc::new(move |_, status, _| {
                let geoModel = weakModel.upgrade();
                geoModel.map_or(Value::Undefined, |geoModel| geo_model::getFormattedLabel(&geoModel, &regionName, status))
            }))
        } else {
            Some(seriesLabelFetcher(mapOrGeoModel))
        };

        let specifiedTextOpt = labelXY.map(|_| {
            let normal = obj! {
                align: "center",
                verticalAlign: "middle",
            };
            [normal, Object::new(), Object::new(), Object::new()]
        });

        // Caveat: must be called after `setDefaultStateProxy(el);` called.
        // because textContent will be assign with `el.stateProxy` inside.
        setLabelStyle(
            el,
            &getLabelStatesModels(regionModel, "label"),
            &SetLabelStyleOpt {
                labelFetcher,
                labelDataIndex: dataIdx.unwrap_or(0),
                defaultText: DefaultText::Text(regionName.clone().into()),
                ..Default::default()
            },
            specifiedTextOpt.as_ref(),
        );

        if let Some(textEl) = el.getTextContent() {
            textEl.inner::<MapLabelRaw>().ignore.set(textEl.ignore.get());

            if let (Some(textConfig), Some(labelXY)) = (el.textConfig.borrow_mut().as_mut(), labelXY) {
                // Compute a relative offset based on the el bounding rect.
                let rect = el.getBoundingRect();
                // Need to make sure the percent position base on the same rect in normal and
                // emphasis state. Otherwise if using boundingRect of el, but the emphasis state
                // has borderWidth (even 0.5px), the text position will be changed obviously
                // if the position is very big like ['1234%', '1345%'].
                textConfig.set("layoutRect", obj! { x: rect.x, y: rect.y, width: rect.width, height: rect.height });
                let percent = |value: f64| Value::from(num_to_string(value * 100.0) + "%");
                let position =
                    vec![percent((labelXY[0] - rect.x) / rect.width), percent((labelXY[1] - rect.y) / rect.height)];
                textConfig.set("position", position);
            }
        }

        // PENDING:
        // If labelLayout is enabled (test/label-layout.html), el.dataIndex should be specified.
        // But el.dataIndex is also used to determine whether user event should be triggered,
        // where el.seriesIndex or el.dataModel must be specified. At present for a single el
        // there is not case that "only label layout enabled but user event disabled", so here
        // we depends `resetEventTriggerForRegion` to do the job of setting `el.dataIndex`.

        getECElement(el).disableLabelAnimation.set(true);
    } else {
        el.removeTextContent();
        el.removeTextConfig();
        getECElement(el).disableLabelAnimation.set(false);
    }
}

/// `dataIdx`: Exist only if `data` exists.
fn resetEventTriggerForRegion(
    mapOrGeoModel: &ComponentModel,
    data: Option<&Rc<SeriesData>>,
    eventTrigger: &El,
    regionName: &Str,
    regionModel: &Model,
    dataIdx: Option<usize>,
) {
    // setItemGraphicEl, setHoverStyle after all polygons and labels
    // are added to the regionGroup
    if let Some(data) = data {
        // FIXME: when series-map use a SVG map, and there are duplicated name specified
        // on different SVG elements, after `data.setItemGraphicEl(...)`:
        // (1) all of them will be mounted with `dataIndex`, `seriesIndex`, so that tooltip
        // can be triggered only mouse hover. That's correct.
        // (2) only the last element will be kept in `data`, so that if trigger tooltip
        // by `dispatchAction`, only the last one can be found and triggered. That might be
        // not correct. We will fix it in future if anyone demanding that.
        // (A region can be without an item if the data comes from a `dataset`.)
        data.setItemGraphicEl(dataIdx.unwrap_or(INVALID_INDEX), Some(eventTrigger));
    }
    // series-map will not trigger "geoselectchange" no matter it is
    // based on a declared geo component. Because series-map will
    // trigger "selectchange". If it trigger both the two events,
    // If users call `chart.dispatchAction({type: 'toggleSelect'})`,
    // it not easy to also fire event "geoselectchanged".
    else {
        // Package custom mouse event for geo component
        let region = regionModel.option().clone();
        getECData(eventTrigger).borrow_mut().eventData = Some(obj! {
            componentType: "geo",
            componentIndex: mapOrGeoModel.componentIndex,
            geoIndex: mapOrGeoModel.componentIndex,
            name: regionName.clone(),
            region: region.or_falsy(Object::new()),
        });
    }
}

fn resetTooltipForRegion(
    mapOrGeoModel: &ComponentModel, data: Option<&Rc<SeriesData>>, el: &El, regionName: &Str, regionModel: &Model,
) {
    if data.is_none() {
        setTooltipConfig(el, mapOrGeoModel, regionName, &regionModel.get("tooltip"), None);
    }
}

/// @return The focus of the emphasis state
fn resetStateTriggerForRegion(mapOrGeoModel: &ComponentModel, el: &El, regionName: &Str, regionModel: &Model) -> Value {
    getECElement(el).highDownSilentOnTouch.set(mapOrGeoModel.get("selectedMode").truthy());
    let emphasisModel = regionModel.getModel("emphasis");
    let focus = emphasisModel.get("focus");
    toggleHoverEmphasis(el, &focus, &emphasisModel.get("blurScope"), emphasisModel.get("disabled").truthy());
    if isGeoModel(mapOrGeoModel) {
        enableComponentHighDownFeatures(el, mapOrGeoModel, regionName);
    }

    focus
}

/// `rings`: Polygons include exterior and interiors. Or polylines.
fn projectPolys<'a>(rings: impl Iterator<Item = &'a Points>, createStream: &Func, isLine: bool) -> Vec<Points> {
    let polygons: Rc<RefCell<Vec<Points>>> = Rc::default();
    let curPoly: Rc<RefCell<Points>> = Rc::default();

    let startPolygon = || {
        let curPoly = curPoly.clone();
        Value::func(move |_| {
            curPoly.take();
            Value::Undefined
        })
    };
    let endPolygon = || {
        let (polygons, curPoly) = (polygons.clone(), curPoly.clone());
        Value::func(move |_| {
            let points = curPoly.take();
            if !points.is_empty() {
                polygons.borrow_mut().push(points);
            }
            Value::Undefined
        })
    };
    let point = {
        let curPoly = curPoly.clone();
        Value::func(move |args| {
            let at = |index: usize| args.get(index).map_or(f64::NAN, Value::to_number);
            // May have NaN values from stream.
            if at(0).is_finite() && at(1).is_finite() {
                curPoly.borrow_mut().push([at(0), at(1)]);
            }
            Value::Undefined
        })
    };
    let stream = (createStream.0)(&[obj! {
        polygonStart: startPolygon(),
        polygonEnd: endPolygon(),
        lineStart: startPolygon(),
        lineEnd: endPolygon(),
        point: point,
        sphere: Value::func(|_| Value::Undefined),
    }
    .into()]);
    let call = |method: &str, args: &[Value]| {
        if let Some(method) = stream.get(method).as_func() {
            (method.0)(args);
        }
    };
    if !isLine {
        call("polygonStart", &[]);
    }
    for ring in rings {
        call("lineStart", &[]);
        for [x, y] in ring {
            call("point", &[(*x).into(), (*y).into()]);
        }
        call("lineEnd", &[]);
    }
    if !isLine {
        call("polygonEnd", &[]);
    }
    polygons.take()
}

fn isGeoModel(mapOrGeoModel: &ComponentModel) -> bool {
    mapOrGeoModel.mainType == "geo"
}
