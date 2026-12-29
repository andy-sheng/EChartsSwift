// Ported from echarts/src/coord/geo/geoCreator.ts — keep in sync with upstream

use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::core::{platform, vector, BoundingRect};

use super::{geoOf, geoSourceManager, Geo, GeoOpt};
use crate::chart::map::{buildAllMapSeriesGroups, getHostGeoModel, mapSeriesGroupHasOwnGeo, mapSeriesState, SERIES_TYPE_MAP};
use crate::coord::view::{viewCoordSysSetBoundingRect, viewCoordSysSetRoamOptionFromModel, viewCoordSysSetViewRect};
use crate::coord::{CoordinateSystem, CoordinateSystemMaster};
use crate::core::coordinateSystem::{injectCoordSysByOption, InjectCoordSysOpt};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::layout::{applyPreserveAspect, getLayoutRect, getRefContainer};
use crate::util::model::SINGLE_REFERRING;
use crate::util::number::parsePercent;

/// Resize method bound to the geo
///
/// upstream: `Geo['resize']`
fn resizeGeo(geo: &Geo, geoModel: &ComponentModel, api: &Api) {
    let viewCoordSys = &geo.view;
    let boundingCoords = geoModel.get("boundingCoords");
    if !boundingCoords.is_nullish() {
        let coord = |i: usize| [boundingCoords.at(i).at(0).to_number(), boundingCoords.at(i).at(1).to_number()];
        let mut leftTop = coord(0);
        let mut rightBottom = coord(1);
        if ![leftTop, rightBottom].iter().flatten().all(|value| value.is_finite()) {
            platform::log("Invalid boundingCoords");
        } else {
            // Sample around the lng/lat rect and use projection to calculate actual bounding rect.
            if let Some(projection) = &geo.projection {
                let [xMin, yMin] = leftTop;
                let [xMax, yMax] = rightBottom;
                leftTop = [f64::INFINITY; 2];
                rightBottom = [f64::NEG_INFINITY; 2];

                // TODO better way?
                let mut sampleLine = |x0: f64, y0: f64, x1: f64, y1: f64| {
                    let dx = x1 - x0;
                    let dy = y1 - y0;
                    for i in 0..=100 {
                        let p = f64::from(i) / 100.0;
                        // (Upstream fails if there is no such point.)
                        if let Some(pt) = projection.project([x0 + dx * p, y0 + dy * p]) {
                            leftTop = vector::min(leftTop, pt);
                            rightBottom = vector::max(rightBottom, pt);
                        }
                    }
                };
                // Top
                sampleLine(xMin, yMin, xMax, yMin);
                // Right
                sampleLine(xMax, yMin, xMax, yMax);
                // Bottom
                sampleLine(xMax, yMax, xMin, yMax);
                // Left
                sampleLine(xMin, yMax, xMax, yMin);
            }

            viewCoordSysSetBoundingRect(
                viewCoordSys,
                leftTop[0],
                leftTop[1],
                rightBottom[0] - leftTop[0],
                rightBottom[1] - leftTop[1],
            );
        }
    }

    let rect = viewCoordSys.getBoundingRect();

    let centerOption = geoModel.get("layoutCenter");
    let sizeOption = geoModel.get("layoutSize");

    // Laying out geo on Cartesian works theoretically but not supported yet.
    // Currently, we only support to lay out on matrix/calendar.
    let refContainer = getRefContainer(geoModel, api);

    let aspect = rect.width / rect.height * geo.aspectScale;

    let mut centerAndSize = None;

    if centerOption.truthy() && sizeOption.truthy() {
        let center = [
            parsePercent(centerOption.at(0), refContainer.width, 0.0) + refContainer.x,
            parsePercent(centerOption.at(1), refContainer.height, 0.0) + refContainer.y,
        ];
        let size = parsePercent(&sizeOption, refContainer.width.min(refContainer.height), 0.0);

        if !center[0].is_nan() && !center[1].is_nan() && !size.is_nan() {
            centerAndSize = Some((center, size));
        } else {
            platform::log("Given layoutCenter or layoutSize data are invalid. Use left/top/width/height instead.");
        }
    }

    let viewRect = if let Some((center, size)) = centerAndSize {
        let (width, height) = if aspect > 1.0 {
            // Width is same with size
            (size, size / aspect)
        } else {
            (size * aspect, size)
        };
        BoundingRect { x: center[0] - width / 2.0, y: center[1] - height / 2.0, width, height }
    } else {
        // Use left/top/width/height
        let mut boxLayoutOption = geoModel.getBoxLayoutParams();
        boxLayoutOption.set("aspect", aspect);

        let viewRect = getLayoutRect(&boxLayoutOption, &refContainer, &Value::Undefined);
        applyPreserveAspect(geoModel, viewRect, aspect).rect
    };

    viewCoordSysSetViewRect(viewCoordSys, viewRect.x, viewRect.y, viewRect.width, viewRect.height);
    viewCoordSysSetRoamOptionFromModel(viewCoordSys, geoModel);
}

// Back compat for ECharts2, where the coord map is set on map series:
// {type: 'map', geoCoord: {'cityA': [116.46,39.92], 'cityA': [119.12,24.61]}},
fn setGeoCoords(geo: &Geo, model: &SeriesModel) {
    if let Some(geoCoords) = model.get("geoCoord").as_object() {
        geoCoords.iter().for_each(|(name, geoCoord)| geo.addGeoCoord(name.clone(), geoCoord.clone()));
    }
}

pub fn create(ecModel: &Rc<GlobalModel>, api: &Api) -> Vec<Rc<dyn CoordinateSystemMaster>> {
    let mut geoList: Vec<Rc<dyn CoordinateSystemMaster>> = Vec::new();

    let createGeo = |name: &str, map: &str, model: &ComponentModel, nameMap: Value| {
        Geo::new(
            name,
            map,
            GeoOpt {
                nameMap,
                api,
                ecModel,
                // upstream: `getCommonGeoProperties`
                nameProperty: model.get("nameProperty"),
                aspectScale: model.get("aspectScale"),
                projection: model.get("projection"),
                clip: model.getShallowIgnoreParent("clip", true),
            },
        )
    };

    // FIXME Create each time may be slow
    ecModel.eachComponent("geo", |geoModel, idx| {
        let mapName = geoModel.get("map").to_js_string();

        // (Upstream fails for a map that does not exist.)
        let geo = createGeo(&format!("{mapName}{idx}"), &mapName, geoModel, geoModel.get("nameMap"));

        // setGeoCoords(geo, geoModel);

        geoModel.series.coordinateSystem.replace(geo.clone().map(|geo| geo as Rc<dyn CoordinateSystem>));
        let Some(geo) = geo else { return };
        geoList.push(geo.clone());
        geo.model.replace(Rc::downgrade(geoModel));

        resizeGeo(&geo, geoModel, api);
    });

    ecModel.eachSeries(|seriesModel, _| {
        injectCoordSysByOption(InjectCoordSysOpt {
            targetModel: seriesModel,
            coordSysType: "geo",
            coordSysProvider: &|_, seriesModel| {
                let geoModel = if seriesModel.subType == SERIES_TYPE_MAP {
                    getHostGeoModel(seriesModel)
                } else {
                    seriesModel.getReferringComponents("geo", SINGLE_REFERRING).models.into_iter().next()
                };
                geoOf(&*geoModel?).map(|geo| geo as Rc<dyn CoordinateSystem>)
            },
            isDefaultDataCoordSys: false,
            allowNotFound: true,
        });
    });

    // If has map series
    for (groupKey, mapSeriesGroup) in buildAllMapSeriesGroups(ecModel, true) {
        if !mapSeriesGroupHasOwnGeo(&groupKey) {
            continue;
        }

        let firstDeclaredMapSeries = &mapSeriesGroup.r[0];
        for mapSeries in &mapSeriesGroup.r {
            // MAP_SERIES_GROUP must not be set here, as series filtering is not performed.
            // Clear it first, including series to be filtered.
            mapSeriesState(mapSeries).seriesGroup.replace(None);
        }
        let nameMapList = mapSeriesGroup.r.iter().map(|mapSeries| mapSeries.get("nameMap"));
        let nameMap = nameMapList.reduce(|merged, nameMap| merged.merge(&nameMap, false)).unwrap_or_default();

        let mapType = &groupKey[1..];
        let geo = createGeo(mapType, mapType, firstDeclaredMapSeries, nameMap);

        // (Upstream collects a `scaleLimit` here, which it does not use.)

        if let Some(geo) = &geo {
            geoList.push(geo.clone());

            resizeGeo(geo, firstDeclaredMapSeries, api);
        }

        for mapSeries in &mapSeriesGroup.r {
            mapSeries.series.coordinateSystem.replace(geo.clone().map(|geo| geo as Rc<dyn CoordinateSystem>));
            if let Some(geo) = &geo {
                setGeoCoords(geo, mapSeries);
            }
        }
    }

    geoList
}

/// Fill given regions array
pub fn getFilledRegions(originRegionArr: &Value, mapName: &str, nameMap: &Value, nameProperty: &Value) -> Vec<Value> {
    // Not use the original
    let mut regionsArr = originRegionArr.as_array().unwrap_or(&[]).to_vec();

    let mut dataNameMap: HashMap<Str, usize> = HashMap::new();
    for (i, region) in regionsArr.iter().enumerate() {
        dataNameMap.insert(Str::new(&region.get("name").to_js_string()), i);
    }

    let source = geoSourceManager::load(mapName, nameMap, nameProperty);
    for region in source.iter().flat_map(|source| &*source.regions) {
        let name = &region.name;
        // apply specified echarts style in GeoJSON data
        let specifiedGeoJSONRegionStyle = region.echartsStyle();
        let index = dataNameMap.get(name).copied().unwrap_or_else(|| {
            regionsArr.push(obj! { name: name.clone() }.into());
            regionsArr.len() - 1
        });
        if specifiedGeoJSONRegionStyle.truthy() {
            let regionOption = std::mem::take(&mut regionsArr[index]);
            regionsArr[index] = regionOption.merge(specifiedGeoJSONRegionStyle, false);
        }
    }

    regionsArr
}
