// Ported from echarts/src/chart/map/MapSeries.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Str, Value};
use zrender::El;

use crate::chart::helper::createSeriesDataSimply::createSeriesDataSimply;
use crate::component::legend::LegendIconParams;
use crate::component::tooltip::{TooltipMarkupFragment, TooltipMarkupNameValueBlock, TooltipMarkupSection};
use crate::coord::geo::{geoOf, geoSourceManager};
use crate::coord::View;
use crate::core::coordinateSystem::{decideCoordSysUsageKind, CoordinateSystemUsageKind};
use crate::data::helper::createDimensions::PrepareSeriesDataSchemaParams;
use crate::data::helper::sourceHelper::makeSeriesEncodeForNameBased;
use crate::data::SeriesData;
use crate::model::mixin::TooltipFormatResult;
use crate::model::{
    changeSharedSourceData, registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, LayoutMode, Model,
    SeriesModel,
};
use crate::util::model::QueryReferringOpt;
use crate::util::symbol::createSymbol;
use crate::visual::tokens;

pub const SERIES_TYPE_MAP: &str = "map";

// See MAP_SERIES_GROUP
#[derive(Clone, Default)]
pub struct MapSeriesGroup {
    // Raw (a group of series before series filtering)
    // Never be empty.
    pub r: Vec<Rc<SeriesModel>>,
    // Filtered (a group of series after series filtering)
    // If `getMainMapSeries(seriesGroup)` is falsy, `f` is an empty array.
    pub f: Vec<Rc<SeriesModel>>,
}

/// The group that a series keeps, which must not keep the series
#[derive(Clone, Default)]
pub struct WeakMapSeriesGroup {
    r: Vec<Weak<SeriesModel>>,
    f: Vec<Weak<SeriesModel>>,
}

impl MapSeriesGroup {
    pub fn downgrade(&self) -> WeakMapSeriesGroup {
        let weak = |series: &Vec<Rc<SeriesModel>>| series.iter().map(Rc::downgrade).collect();
        WeakMapSeriesGroup { r: weak(&self.r), f: weak(&self.f) }
    }
}

/// The members that upstream has on the series model instance.
#[derive(Default)]
pub struct MapSeriesState {
    // -----------------
    // Injected outside
    pub originalData: RefCell<Option<Rc<SeriesData>>>,
    pub seriesGroup: RefCell<Option<WeakMapSeriesGroup>>,
}

impl MapSeriesState {
    /// `mapSeries.seriesGroup`
    pub fn group(&self) -> Option<MapSeriesGroup> {
        let strong = |series: &Vec<Weak<SeriesModel>>| series.iter().filter_map(Weak::upgrade).collect();
        self.seriesGroup.borrow().as_ref().map(|group| MapSeriesGroup { r: strong(&group.r), f: strong(&group.f) })
    }
}

pub fn mapSeriesState(this: &ComponentModel) -> Rc<MapSeriesState> {
    this.inner()
}

struct MapSeriesModel;

impl ComponentHooks for MapSeriesModel {
    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        let data = createSeriesDataSimply(
            this,
            PrepareSeriesDataSchemaParams {
                coordDimensions: vec!["value".into()],
                encodeDefaulter: Some(&|source, dimCount| makeSeriesEncodeForNameBased(this, source, dimCount)),
                ..Default::default()
            },
        );
        let dataNameIndexMap: HashMap<Str, usize> = (0..data.count()).map(|i| (data.getName(i), i)).collect();
        let mut toAppendItems: Vec<Value> = Vec::new();

        let geoSource = {
            let option = this.option();
            geoSourceManager::load(&getMapType(this), option.get("nameMap"), option.get("nameProperty"))
        };
        for region in geoSource.iter().flat_map(|geoSource| &*geoSource.regions) {
            let name = &region.name;
            // apply specified echarts style in GeoJSON data
            let specifiedGeoJSONRegionStyle = region.echartsStyle();
            match dataNameIndexMap.get(name) {
                None => {
                    let dataItem = Value::from(obj! { name: name.clone() });
                    toAppendItems.push(dataItem.merge(specifiedGeoJSONRegionStyle, false));
                }
                Some(dataNameIdx) => {
                    // (Without an effect for the rows of a dataset that are arrays)
                    if let Some(style) = specifiedGeoJSONRegionStyle.as_object() {
                        data.updateRawDataItem(*dataNameIdx, |dataItem| dataItem.merge(style, false));
                    }
                }
            }
        }

        // Complete data with missing regions. The consequent processes (like visual
        // map and render) can not be performed without a "full data". For example,
        // find `dataIndex` by name.
        changeSharedSourceData(this, &data, || data.appendData(&toAppendItems.into()));

        Some(data)
    }

    fn getRawValue(&self, this: &ComponentModel, dataIndex: usize, _dataType: Option<&str>) -> Value {
        // Use value stored in data instead because it is calculated from multiple series
        // FIXME Provide all value of multiple series ?
        let data = this.getData();
        data.mapDimension("value").map_or(f64::NAN, |dim| data.get(&dim, dataIndex)).into()
    }

    /// Map tooltip formatter
    fn formatTooltip(
        &self,
        this: &Rc<ComponentModel>,
        dataIndex: usize,
        _multipleSeries: bool,
        _dataType: Option<&str>,
    ) -> TooltipFormatResult {
        // FIXME originalData and data is a bit confusing
        let data = this.getData();
        let value = this.getRawValue(dataIndex, None);
        let name = data.getName(dataIndex);

        let mut seriesNames: Vec<String> = Vec::new();
        for mapSeries in mapSeriesState(this).group().unwrap_or_default().f {
            let Some(originalData) = mapSeriesState(&mapSeries).originalData.borrow().clone() else { continue };
            let otherIndex = originalData.indexOfName(&name);
            let valueDim = data.mapDimension("value");
            let value = otherIndex.zip(valueDim).map_or(f64::NAN, |(index, dim)| originalData.get(&dim, index));
            if !value.is_nan() {
                seriesNames.push(mapSeries.name().to_string());
            }
        }

        TooltipFormatResult::Fragment(TooltipMarkupFragment::Section(TooltipMarkupSection {
            header: seriesNames.join(", ").into(),
            noHeader: seriesNames.is_empty(),
            blocks: vec![TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
                name: name.into(),
                value,
                ..Default::default()
            })],
            ..Default::default()
        }))
    }

    fn getTooltipPosition(&self, this: &ComponentModel, dataIndex: usize) -> Option<Vec<f64>> {
        let name = this.getData().getName(dataIndex);
        let geo = geoOf(this)?;
        let region = geo.getRegion(&name)?;
        geo.dataToPoint(region.getCenter(), false).map(|point| point.to_vec())
    }

    fn getLegendIcon(&self, _this: &ComponentModel, opt: &LegendIconParams) -> Option<El> {
        let iconType = if opt.icon.is_empty() { "roundRect" } else { &*opt.icon };
        let icon = createSymbol(iconType, 0.0, 0.0, opt.itemWidth, opt.itemHeight, opt.itemStyle.at("fill"), false);

        icon.setStyle(&opt.itemStyle);
        // Map do not use itemStyle.borderWidth as border width
        icon.setStyleValue("stroke", "none");
        // No rotation because no series visual symbol for map

        if iconType.contains("empty") {
            let fill = icon.styleValue("fill");
            icon.setStyle(&obj! {
                stroke: fill,
                fill: tokens::color::neutral00,
                lineWidth: 2,
            });
        }
        Some(icon)
    }

    fn __ownRoamView(&self, this: &Rc<ComponentModel>) -> Option<Rc<View>> {
        if mapSeriesNeedsDrawMap(this) { Some(geoOf(this)?.view.clone()) } else { None }
    }
}

/// If no host geo model, return null, which means using a
/// inner exclusive geo model.
///
/// upstream: `MapSeries['getHostGeoModel']`
pub fn getHostGeoModel(this: &ComponentModel) -> Option<Rc<ComponentModel>> {
    if decideCoordSysUsageKind(this).0 == CoordinateSystemUsageKind::Box {
        // Always use an internal geo if specify as `COORD_SYS_USAGE_KIND_BOX`.
        // Notice that currently we do not support laying out a geo based on
        // another geo, but preserve the possibility.
        return None;
    }
    let opt = QueryReferringOpt { useDefault: false, enableAll: false, enableNone: false };
    this.getReferringComponents("geo", opt).models.into_iter().next()
}

/// upstream: `MapSeries['getMapType']`
pub fn getMapType(this: &ComponentModel) -> Str {
    let mapType = match getHostGeoModel(this) {
        Some(geoModel) => geoModel.option().get("map").to_js_string(),
        None => this.option().get("map").to_js_string(),
    };
    Str::new(&mapType)
}

/// Get model of region
///
/// upstream: `MapSeries['getRegionModel']`
pub fn getRegionModel(this: &ComponentModel, regionName: &str) -> Model {
    let data = this.getData();
    match data.indexOfName(regionName) {
        Some(dataIndex) => data.getItemModel(dataIndex),
        None => Model::child(Value::Undefined, this),
    }
}

/// Has exclusive geo, rahter than depends on a separate geo componet.
pub fn mapSeriesGroupHasOwnGeo(groupKey: &str) -> bool {
    groupKey.starts_with('i')
}

pub fn mapSeriesNeedsDrawMap(mapSeries: &Rc<SeriesModel>) -> bool {
    // Within a MAP_SERIES_GROUP, only `mainSeries` has `needsDrawMap: true`.
    // (Upstream fails for a series that has never been drawn because the legend has filtered it out.)
    let mainMapSeries = mapSeriesState(mapSeries).group().and_then(|group| getMainMapSeries(&group).cloned());
    mainMapSeries.is_some_and(|main| Rc::ptr_eq(&main, mapSeries)) && getHostGeoModel(mapSeries).is_none()
}

pub fn getMainMapSeries(mapSeriesGroup: &MapSeriesGroup) -> Option<&Rc<SeriesModel>> {
    // The first series after filtering in a MAP_SERIES_GROUP.
    mapSeriesGroup.f.first()
}

/// @tutorial [MAP_SERIES_GROUP]
///  - For map series that reference external geo components (typically via `geoIndex` or `geoId` in ec option),
///    a map series group is all map series that reference to the same geo component.
///  - For other map series,
///    a map series group is all map series that use the same `map` in ec option.
///
///  NOTICE: series filtering (typically by legend) matters:
///   If this method is executed before series filtering, all series are included,
///   otherwise, series filtered out are excluded.
///   When legend disables the original first series, the original second series takes the responsibility
///   to render map (via its `MapDraw`).
pub fn buildAllMapSeriesGroups(ecModel: &GlobalModel, beforeSeriesFiltering: bool) -> Vec<(String, MapSeriesGroup)> {
    let mut allMapSeriesGroups: Vec<(String, MapSeriesGroup)> = Vec::new();
    ecModel.eachRawSeriesByType(SERIES_TYPE_MAP, |seriesModel, _| {
        let key = match getHostGeoModel(seriesModel) {
            Some(hostGeoModel) => format!("o{}", hostGeoModel.id),
            None => format!("i{}", getMapType(seriesModel)),
        };
        let index = allMapSeriesGroups.iter().position(|(known, _)| *known == key).unwrap_or_else(|| {
            allMapSeriesGroups.push((key, MapSeriesGroup::default()));
            allMapSeriesGroups.len() - 1
        });
        let group = &mut allMapSeriesGroups[index].1;
        if !ecModel.isSeriesFiltered(seriesModel) && !beforeSeriesFiltering {
            group.f.push(seriesModel.clone());
        }
        group.r.push(seriesModel.clone());
    });
    allMapSeriesGroups
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.map".into(),
        dependencies: &["geo"],
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/series.map.json"),
        hooks: || Box::new(MapSeriesModel),
    });
}
