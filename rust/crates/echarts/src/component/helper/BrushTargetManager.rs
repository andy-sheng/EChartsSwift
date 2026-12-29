// Ported from echarts/src/component/helper/BrushTargetManager.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::BoundingRect;

use super::brushController::{BrushAreaRange, BrushDimensionMinMax, BrushPanelConfig, BrushType};
use super::brushHelper;
use crate::coord::cartesian::{gridOfAxisModel, gridOfModel};
use crate::coord::geo::geoOf;
use crate::coord::view::{viewCoordSysCopyBoundingRect, viewCoordSysCopyOverallMatrix};
use crate::coord::CoordinateSystem;
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::model::{initExtentForUnion, parseFinder as modelUtilParseFinder, ParseFinderOpt, ParsedModelFinder};

// FIXME
// how to genarialize to more coordinate systems.
const INCLUDE_FINDER_MAIN_TYPES: [&str; 9] =
    ["grid", "xAxis", "yAxis", "geo", "graph", "polar", "radiusAxis", "angleAxis", "bmap"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrushTargetBuilderKey {
    Grid,
    Geo,
}

/// There can be multiple axes in a single targetInfo. Consider the case
/// of `grid` component, a targetInfo represents a grid which contains one or more
/// cartesian and one or more axes. And consider the case of parallel system,
/// which has multiple axes in a coordinate system.
pub struct BrushTargetInfo {
    pub panelId: Str,
    /// `gridModel` or `geoModel`
    pub coordSysModel: Rc<ComponentModel>,
    // Use the first one as the representitive coordSys.
    // A representitive cartesian in grid (first cartesian by default).
    pub coordSys: Option<Rc<dyn CoordinateSystem>>,
    // All cartesians.
    pub coordSyses: Vec<Rc<dyn CoordinateSystem>>,
    pub key: BrushTargetBuilderKey,
    // Of a grid
    pub xAxisDeclared: bool,
    pub yAxisDeclared: bool,
}

impl BrushTargetInfo {
    /// upstream: `panelRectBuilders`
    fn getPanelRect(&self) -> BoundingRect {
        match self.key {
            // grid is not Transformable.
            BrushTargetBuilderKey::Grid => gridOfModel(&self.coordSysModel).map(|grid| grid.getRect()),
            BrushTargetBuilderKey::Geo => geoOf(&self.coordSysModel).map(|geo| {
                let mut rect = viewCoordSysCopyBoundingRect(&geo.view);
                rect.applyTransform(Some(&viewCoordSysCopyOverallMatrix(&geo.view)));
                rect
            }),
        }
        .unwrap_or_default()
    }
}

/// The result of `findTargetInfo`
pub enum FoundTargetInfo<'a> {
    /// a coord found
    Target(&'a BrushTargetInfo),
    /// upstream: `true`
    Global,
}

pub struct BrushTargetManager {
    _targetInfoList: Vec<BrushTargetInfo>,
}

impl BrushTargetManager {
    /// @param finder contains Index/Id/Name of xAxis/yAxis/geo/grid
    ///        Each can be {number|Array.<number>}. like: {xAxisIndex: [3, 4]}
    /// @param include include coordinate system types.
    pub fn new(finder: &Value, ecModel: &GlobalModel, include: Option<&[BrushTargetBuilderKey]>) -> BrushTargetManager {
        let foundCpts = parseFinder(ecModel, finder);
        let mut targetInfoList = Vec::new();

        for (type_, builder) in [
            (BrushTargetBuilderKey::Grid, buildGrid as fn(&ParsedModelFinder, &mut Vec<BrushTargetInfo>)),
            (BrushTargetBuilderKey::Geo, buildGeo),
        ] {
            if include.is_none_or(|include| include.contains(&type_)) {
                builder(&foundCpts, &mut targetInfoList);
            }
        }

        BrushTargetManager { _targetInfoList: targetInfoList }
    }

    pub fn setOutputRanges(&self, areas: &mut [Object], ecModel: &GlobalModel) {
        self.matchOutputRanges(areas, ecModel, |area, coordRange, coordSys| {
            let mut coordRanges = area.at("coordRanges").clone().or(Vec::<Value>::new());
            if let Some(coordRanges) = coordRanges.array_mut() {
                coordRanges.push(coordRange.clone().into());
            }
            area.set("coordRanges", coordRanges);
            // area.coordRange is the first of area.coordRanges
            if !area.at("coordRange").truthy() {
                let coordRange = Value::from(coordRange.clone());
                area.set("coordRange", coordRange.clone());
                // In 'category' axis, coord to pixel is not reversible, so we can not
                // rebuild range by coordRange accrately, which may bring trouble when
                // brushing only one item. So we use __rangeOffset to rebuilding range
                // by coordRange. And this it only used in brush component so it is no
                // need to be adapted to coordRanges.
                if let Some(brushType) = BrushType::parse(area.at("brushType")) {
                    let result = coordConvert(brushType, false, coordSys, &coordRange, false);
                    let range = BrushAreaRange::parse(area.at("range"));
                    let offset = diffProcessor(brushType, &result.values, &range, [1.0, 1.0]);
                    area.set(
                        "__rangeOffset",
                        obj! { offset: offset, xyMinMax: BrushAreaRange::List(result.xyMinMax.to_vec()) },
                    );
                }
            }
        });
    }

    /// `cb`: (area, coordRange, coordSys)
    pub fn matchOutputRanges(
        &self, areas: &mut [Object], ecModel: &GlobalModel,
        mut cb: impl FnMut(&mut Object, &BrushAreaRange, &Rc<dyn CoordinateSystem>),
    ) {
        for area in areas {
            let Some(brushType) = BrushType::parse(area.at("brushType")) else { continue };

            if let FoundTargetInfo::Target(targetInfo) = self.findTargetInfo(area, ecModel) {
                for coordSys in &targetInfo.coordSyses {
                    let result = coordConvert(brushType, true, coordSys, area.at("range"), true);
                    cb(area, &result.values, coordSys);
                }
            }
        }
    }

    /// the `areas` is `BrushModel.areas`.
    /// Called in layout stage.
    /// convert `area.coordRange` to global range and set panelId to `area.range`.
    pub fn setInputRanges(&self, areas: &mut [Object], ecModel: &GlobalModel) {
        for area in areas {
            let targetInfo = self.findTargetInfo(area, ecModel);

            if !area.at("range").truthy() {
                area.set("range", Vec::<Value>::new());
            }

            // convert coordRange to global range and set panelId.
            let FoundTargetInfo::Target(targetInfo) = targetInfo else {
                debug_assert!(area.at("range").is_array(), "range must be specified in global brush.");
                continue;
            };
            area.set("panelId", targetInfo.panelId.clone());
            // (coordRange must be specified when coord index specified. Upstream throws without it.)
            let (Some(brushType), Some(coordSys), true) =
                (BrushType::parse(area.at("brushType")), &targetInfo.coordSys, area.at("coordRange").truthy())
            else {
                continue;
            };
            // (1) area.range should always be calculate from coordRange but does
            // not keep its original value, for the sake of the dataZoom scenario,
            // where area.coordRange remains unchanged but area.range may be changed.
            // (2) Only support converting one coordRange to pixel range in brush
            // component. So do not consider `coordRanges`.
            // (3) About __rangeOffset, see comment above.
            let result = coordConvert(brushType, false, coordSys, area.at("coordRange"), false);
            let rangeOffset = area.at("__rangeOffset");
            let range = if rangeOffset.truthy() {
                diffProcessor(
                    brushType,
                    &result.values,
                    &BrushAreaRange::parse(rangeOffset.get("offset")),
                    getScales(&result.xyMinMax, &BrushAreaRange::parse(rangeOffset.get("xyMinMax")).rect()),
                )
            } else {
                result.values
            };
            area.set("range", range);
        }
    }

    pub fn makePanelOpts(
        &self, api: &Api, getDefaultBrushType: Option<&dyn Fn(&BrushTargetInfo) -> BrushType>,
    ) -> Vec<BrushPanelConfig> {
        let panelOpt = |targetInfo: &BrushTargetInfo| {
            let rect = targetInfo.getPanelRect();
            BrushPanelConfig {
                panelId: targetInfo.panelId.clone(),
                defaultBrushType: getDefaultBrushType.map(|getDefaultBrushType| getDefaultBrushType(targetInfo)),
                clipPath: Rc::new(brushHelper::makeRectPanelClipPath(&rect)),
                isTargetByCursor: Rc::new(brushHelper::makeRectIsTargetByCursor(&rect, api, &targetInfo.coordSysModel)),
                getLinearBrushOtherExtent: Some(Rc::new(brushHelper::makeLinearBrushOtherExtent(&rect, None))),
            }
        };
        self._targetInfoList.iter().map(panelOpt).collect()
    }

    pub fn controlSeries(&self, area: &Object, seriesModel: &SeriesModel, ecModel: &GlobalModel) -> bool {
        // Check whether area is bound in coord, and series do not belong to that coord.
        // If do not do this check, some brush (like lineX) will controll all axes.
        match self.findTargetInfo(area, ecModel) {
            FoundTargetInfo::Global => true,
            FoundTargetInfo::Target(targetInfo) => seriesModel.coordinateSystem().is_some_and(|coordSys| {
                targetInfo.coordSyses.iter().any(|known| std::ptr::addr_eq(Rc::as_ptr(known), Rc::as_ptr(&coordSys)))
            }),
        }
    }

    /// If return Object, a coord found.
    /// If return true, global found.
    /// Otherwise nothing found.
    pub fn findTargetInfo(&self, area: &Object, ecModel: &GlobalModel) -> FoundTargetInfo<'_> {
        let targetInfoList = &self._targetInfoList;
        let foundCpts = parseFinder(ecModel, &area.clone().into());

        let areaPanelId = area.at("panelId");
        for targetInfo in targetInfoList {
            let found = if areaPanelId.truthy() {
                areaPanelId.is(&targetInfo.panelId)
            } else {
                matchTargetInfo(&foundCpts, targetInfo)
            };
            if found {
                return FoundTargetInfo::Target(targetInfo);
            }
        }

        FoundTargetInfo::Global
    }
}

fn formatMinMax(mut minMax: BrushDimensionMinMax) -> BrushDimensionMinMax {
    if minMax[0] > minMax[1] {
        minMax.reverse();
    }
    minMax
}

fn parseFinder(ecModel: &GlobalModel, finder: &Value) -> ParsedModelFinder {
    let opt = ParseFinderOpt { includeMainTypes: Some(&INCLUDE_FINDER_MAIN_TYPES), ..Default::default() };
    modelUtilParseFinder(ecModel, finder, opt)
}

// ------------------------------------------------------------------ upstream: `targetInfoBuilders`

fn buildGrid(foundCpts: &ParsedModelFinder, targetInfoList: &mut Vec<BrushTargetInfo>) {
    let xAxisModels = foundCpts.models("xAxis");
    let yAxisModels = foundCpts.models("yAxis");
    let gridModels = foundCpts.models("grid");

    /// A grid with `xAxesHas` and `yAxesHas` of upstream
    type GridModelMap = Vec<(Rc<ComponentModel>, [bool; 2])>;
    // Remove duplicated.
    let mut gridModelMap: GridModelMap = Vec::new();
    fn has(gridModelMap: &mut GridModelMap, gridModel: Rc<ComponentModel>, axesHas: [bool; 2]) {
        match gridModelMap.iter_mut().find(|(known, _)| known.id == gridModel.id) {
            Some((_, known)) => *known = [known[0] || axesHas[0], known[1] || axesHas[1]],
            None => gridModelMap.push((gridModel, axesHas)),
        }
    }

    for axisModel in xAxisModels {
        if let Some(gridModel) = axisModel.getCoordSysModel() {
            has(&mut gridModelMap, gridModel, [true, false]);
        }
    }
    for axisModel in yAxisModels {
        if let Some(gridModel) = axisModel.getCoordSysModel() {
            has(&mut gridModelMap, gridModel, [false, true]);
        }
    }
    for gridModel in gridModels {
        has(&mut gridModelMap, gridModel.clone(), [true, true]);
    }

    let includes = |models: &[Rc<ComponentModel>], model: Rc<ComponentModel>| models.iter().any(|m| Rc::ptr_eq(m, &model));
    for (gridModel, [xAxisDeclared, yAxisDeclared]) in gridModelMap {
        let Some(grid) = gridOfModel(&gridModel) else { continue };
        let mut cartesians: Vec<Rc<dyn CoordinateSystem>> = Vec::new();

        for cartesian in grid.getCartesians() {
            if includes(xAxisModels, cartesian.xAxis().model()) || includes(yAxisModels, cartesian.yAxis().model()) {
                cartesians.push(cartesian.clone());
            }
        }
        targetInfoList.push(BrushTargetInfo {
            panelId: format!("grid--{}", gridModel.id).into(),
            coordSysModel: gridModel,
            // Use the first one as the representitive coordSys.
            coordSys: cartesians.first().cloned(),
            coordSyses: cartesians,
            key: BrushTargetBuilderKey::Grid,
            xAxisDeclared,
            yAxisDeclared,
        });
    }
}

fn buildGeo(foundCpts: &ParsedModelFinder, targetInfoList: &mut Vec<BrushTargetInfo>) {
    for geoModel in foundCpts.models("geo") {
        let coordSys = geoModel.coordinateSystem();
        targetInfoList.push(BrushTargetInfo {
            panelId: format!("geo--{}", geoModel.id).into(),
            coordSysModel: geoModel.clone(),
            coordSyses: coordSys.clone().into_iter().collect(),
            coordSys,
            key: BrushTargetBuilderKey::Geo,
            xAxisDeclared: false,
            yAxisDeclared: false,
        });
    }
}

/// upstream: `targetInfoMatchers`
fn matchTargetInfo(foundCpts: &ParsedModelFinder, targetInfo: &BrushTargetInfo) -> bool {
    let model = match targetInfo.key {
        // grid
        BrushTargetBuilderKey::Grid => {
            let gridOfAxis = |mainType: &str| {
                let axisModel = foundCpts.model(mainType)?;
                // (upstream reads `axis.grid.model`)
                gridOfAxisModel(axisModel)?;
                axisModel.getCoordSysModel()
            };
            foundCpts.model("grid").cloned().or_else(|| gridOfAxis("xAxis")).or_else(|| gridOfAxis("yAxis"))
        }

        // geo
        BrushTargetBuilderKey::Geo => foundCpts.model("geo").cloned(),
    };
    model.is_some_and(|model| Rc::ptr_eq(&model, &targetInfo.coordSysModel))
}

struct ConvertedCoord {
    values: BrushAreaRange,
    xyMinMax: [BrushDimensionMinMax; 2],
}

/// `to`: whether to convert a range to a range in the coordinates (`1` in upstream), or back.
/// The items of a range in the coordinates can be anything that the axis understands, like the name of a category.
fn coordConvert(
    brushType: BrushType, to: bool, coordSys: &Rc<dyn CoordinateSystem>, rangeOrCoordRange: &Value, clamp: bool,
) -> ConvertedCoord {
    let convert = |x: &Value, y: &Value| -> [f64; 2] {
        if to {
            let data = coordSys.pointToData([x.to_number(), y.to_number()], clamp);
            [data.first().copied().unwrap_or(f64::NAN), data.get(1).copied().unwrap_or(f64::NAN)]
        } else {
            coordSys.dataToPoint(&[x.clone(), y.clone()], clamp)
        }
    };

    match brushType {
        BrushType::LineX => axisConvert(0, to, coordSys, rangeOrCoordRange),

        BrushType::LineY => axisConvert(1, to, coordSys, rangeOrCoordRange),

        BrushType::Rect => {
            let [x, y] = [rangeOrCoordRange.at(0), rangeOrCoordRange.at(1)];
            let xminymin = convert(x.at(0), y.at(0));
            let xmaxymax = convert(x.at(1), y.at(1));
            let values = [formatMinMax([xminymin[0], xmaxymax[0]]), formatMinMax([xminymin[1], xmaxymax[1]])];
            ConvertedCoord { values: BrushAreaRange::List(values.to_vec()), xyMinMax: values }
        }

        BrushType::Polygon => {
            let mut xyMinMax = [initExtentForUnion(), initExtentForUnion()];
            let convertItem = |item: &Value| {
                let p = convert(item.at(0), item.at(1));
                xyMinMax[0][0] = mathMin(xyMinMax[0][0], p[0]);
                xyMinMax[1][0] = mathMin(xyMinMax[1][0], p[1]);
                xyMinMax[0][1] = mathMax(xyMinMax[0][1], p[0]);
                xyMinMax[1][1] = mathMax(xyMinMax[1][1], p[1]);
                p
            };
            let values = rangeOrCoordRange.as_array().unwrap_or(&[]).iter().map(convertItem).collect();
            ConvertedCoord { values: BrushAreaRange::List(values), xyMinMax }
        }
    }
}

fn axisConvert(
    axisNameIndex: usize, to: bool, coordSys: &Rc<dyn CoordinateSystem>, rangeOrCoordRange: &Value,
) -> ConvertedCoord {
    debug_assert!(coordSys.type_() == "cartesian2d", "lineX/lineY brush is available only in cartesian2d.");

    let axis = coordSys.getAxis(["x", "y"][axisNameIndex]);
    let values = formatMinMax([0, 1].map(|i| match &axis {
        Some(axis) if to => axis.coordToData(axis.toLocalCoord(rangeOrCoordRange.at(i).to_number()), true),
        Some(axis) => axis.toGlobalCoord(axis.dataToCoord(rangeOrCoordRange.at(i).clone(), false)),
        None => f64::NAN,
    }));
    let mut xyMinMax = [[f64::NAN; 2]; 2];
    xyMinMax[axisNameIndex] = values;

    ConvertedCoord { values: BrushAreaRange::MinMax(values), xyMinMax }
}

fn diffProcessor(brushType: BrushType, values: &BrushAreaRange, refer: &BrushAreaRange, scales: [f64; 2]) -> BrushAreaRange {
    match brushType {
        BrushType::LineX => axisDiffProcessor(0, values, refer, scales),

        BrushType::LineY => axisDiffProcessor(1, values, refer, scales),

        BrushType::Rect => {
            let (values, refer) = (values.rect(), refer.rect());
            BrushAreaRange::List(vec![
                [values[0][0] - scales[0] * refer[0][0], values[0][1] - scales[0] * refer[0][1]],
                [values[1][0] - scales[1] * refer[1][0], values[1][1] - scales[1] * refer[1][1]],
            ])
        }

        BrushType::Polygon => {
            let diff = |(item, refer): (&[f64; 2], &[f64; 2])| [item[0] - scales[0] * refer[0], item[1] - scales[1] * refer[1]];
            BrushAreaRange::List(values.list().iter().zip(refer.list()).map(diff).collect())
        }
    }
}

fn axisDiffProcessor(axisNameIndex: usize, values: &BrushAreaRange, refer: &BrushAreaRange, scales: [f64; 2]) -> BrushAreaRange {
    let (values, refer) = (values.minMax(), refer.minMax());
    BrushAreaRange::MinMax([values[0] - scales[axisNameIndex] * refer[0], values[1] - scales[axisNameIndex] * refer[1]])
}

// We have to process scale caused by dataZoom manually,
// although it might be not accurate.
// Return [0~1, 0~1]
fn getScales(xyMinMaxCurr: &[BrushDimensionMinMax; 2], xyMinMaxOrigin: &[BrushDimensionMinMax; 2]) -> [f64; 2] {
    let sizeCurr = getSize(xyMinMaxCurr);
    let sizeOrigin = getSize(xyMinMaxOrigin);
    let scale = |i: usize| {
        let scale = sizeCurr[i] / sizeOrigin[i];
        if scale.is_nan() { 1.0 } else { scale }
    };
    [scale(0), scale(1)]
}

fn getSize(xyMinMax: &[BrushDimensionMinMax; 2]) -> [f64; 2] {
    [xyMinMax[0][1] - xyMinMax[0][0], xyMinMax[1][1] - xyMinMax[1][0]]
}
