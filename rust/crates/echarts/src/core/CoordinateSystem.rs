// Ported from echarts/src/core/CoordinateSystem.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Str, Value};
use zrender::core::platform;

use super::Api;
use crate::coord::{CoordinateSystem, CoordinateSystemMaster};
use crate::model::{ComponentModel, GlobalModel};
use crate::util::model::SINGLE_REFERRING;
use crate::util::types::DimensionType;

pub type CoordinateSystemCreate = fn(&Rc<GlobalModel>, &Api) -> Vec<Rc<dyn CoordinateSystemMaster>>;

#[derive(Clone, Copy)]
pub struct CoordinateSystemCreator {
    pub create: CoordinateSystemCreate,
    /// Some coordinate system do not have static dimensions (like parallel)
    pub dimensions: &'static [&'static str],
    /// The dimensions that have a type of their own, whatever the data is.
    ///
    /// upstream: the static method `getDimensionsInfo`
    pub dimensionTypes: &'static [(&'static str, DimensionType)],
}

/// FIXME:
/// `nonSeriesBoxCoordSysCreators` and `_nonSeriesBoxMasterList` are hardcoded implementations.
/// Regarding "coord sys layout based on another coord sys", currently we only experimentally support one level
/// dependency, such as, "grid(cartesian)s can be laid out based on matrix/calendar coord sys."
/// But a comprehensive implementation may need to support:
///  - Recursive dependencies. e.g., a matrix coord sys lays out based on another matrix coord sys.
///    That requires in the implementation `create` and `update` of coord sys are called by a dependency graph.
///    (@see enableTopologicalTravel in `util/component.ts`)
type CreatorMap = RefCell<Vec<(&'static str, CoordinateSystemCreator)>>;

thread_local! {
    static nonSeriesBoxCoordSysCreators: CreatorMap = const { RefCell::new(Vec::new()) };
    static normalCoordSysCreators: CreatorMap = const { RefCell::new(Vec::new()) };
}

#[derive(Default)]
pub struct CoordinateSystemManager {
    _normalMasterList: RefCell<Vec<Rc<dyn CoordinateSystemMaster>>>,
    _nonSeriesBoxMasterList: RefCell<Vec<Rc<dyn CoordinateSystemMaster>>>,
}

impl CoordinateSystemManager {
    /// Typically,
    ///  - in `create`, a coord sys lays out based on a given rect;
    ///  - in `update`, update the pixel and data extent of there axes (if any) based on processed `series.data`.
    ///
    /// After that, a coord sys can serve (typically by `dataToPoint`/`dataToLayout`/`pointToData`).
    /// If the coordinate system do not lay out based on `series.data`, `update` is not needed.
    pub fn create(&self, ecModel: &Rc<GlobalModel>, api: &Api) {
        let dealCreate = |creators: Vec<(&'static str, CoordinateSystemCreator)>| {
            creators.iter().flat_map(|(_, creator)| (creator.create)(ecModel, api)).collect()
        };
        self._nonSeriesBoxMasterList.replace(dealCreate(nonSeriesBoxCoordSysCreators.with_borrow(Clone::clone)));
        self._normalMasterList.replace(dealCreate(normalCoordSysCreators.with_borrow(Clone::clone)));
    }

    /// @see `create`
    pub fn update(&self, ecModel: &Rc<GlobalModel>, api: &Api) {
        self._normalMasterList.borrow().iter().for_each(|coordSys| coordSys.update(ecModel, api));
    }

    pub fn getCoordinateSystems(&self) -> Vec<Rc<dyn CoordinateSystemMaster>> {
        self._normalMasterList.borrow().iter().chain(&*self._nonSeriesBoxMasterList.borrow()).cloned().collect()
    }

    pub fn register(type_: &'static str, creator: CoordinateSystemCreator) {
        // FIXME: hardcode, @see nonSeriesBoxCoordSysCreators
        let creators =
            if matches!(type_, "matrix" | "calendar") { &nonSeriesBoxCoordSysCreators } else { &normalCoordSysCreators };
        creators.with_borrow_mut(|creators| {
            creators.retain(|(known, _)| *known != type_);
            creators.push((type_, creator));
        });
    }

    pub fn get(type_: &str) -> Option<CoordinateSystemCreator> {
        let find = |creators: &Vec<(&'static str, CoordinateSystemCreator)>| {
            creators.iter().find(|(known, _)| *known == type_).map(|(_, creator)| *creator)
        };
        normalCoordSysCreators.with_borrow(find).or_else(|| nonSeriesBoxCoordSysCreators.with_borrow(find))
    }
}

fn canBeNonSeriesBoxCoordSys(coordSysType: &str) -> bool {
    nonSeriesBoxCoordSysCreators.with_borrow(|creators| creators.iter().any(|(type_, _)| *type_ == coordSysType))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxCoordinateSystemCoordFrom {
    // By default fetch coord from `model.get('coord')`.
    PropCoord,
    // Some model/series, such as pie, is allowed to also get coord from `model.get('center')`,
    // if cannot get from `model.get('coord')`. But historically pie use `center` option, but
    // geo use `layoutCenter` option to specify layout center; they are not able to be unified.
    // Therefor it is not recommended.
    PropCoord2,
}

type BoxCoordinateSystemGetCoord2 = fn(&ComponentModel) -> Value;

thread_local! {
    static coordSysUseMap: RefCell<Vec<(&'static str, Option<BoxCoordinateSystemGetCoord2>)>> =
        const { RefCell::new(Vec::new()) };
}

/// @see_also `createBoxLayoutReference`
/// @see_also `injectCoordSysByOption`
///
/// @param fullType `SomeSeries.type` or `SomeComponent.type`
/// @param getCoord2 @see BoxCoordinateSystemCoordFrom . Be `false` by default.
pub fn registerLayOutOnCoordSysUsage(fullType: &'static str, getCoord2: Option<BoxCoordinateSystemGetCoord2>) {
    coordSysUseMap.with_borrow_mut(|map| map.push((fullType, getCoord2)));
}

pub fn getCoordForCoordSysUsageKindBox(model: &ComponentModel) -> (Value, BoxCoordinateSystemCoordFrom) {
    let coord = model.getShallowIgnoreParent("coord", true);
    if coord.is_nullish() {
        let getCoord2 = coordSysUseMap
            .with_borrow(|map| map.iter().find(|(type_, _)| *model.type_() == **type_).and_then(|(_, get)| *get));
        if let Some(getCoord2) = getCoord2 {
            return (getCoord2(model), BoxCoordinateSystemCoordFrom::PropCoord2);
        }
    }
    (coord, BoxCoordinateSystemCoordFrom::PropCoord)
}

/// - `Data`: each data item is laid out based on a coord sys.
/// - `Box`: the overall bounding rect or anchor point is calculated based on a coord sys.
///   e.g.,
///      grid rect (cartesian rect) is calculate based on matrix/calendar coord sys;
///      pie center is calculated based on calendar/cartesian;
///
/// The default value (if not declared in option `coordinateSystemUsage`):
///  For series, use `Data`, since this is the most common case and backward compatible.
///  For non-series components, use `Box`, since `Data` is not applicable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinateSystemUsageKind {
    None,
    Data,
    Box,
}

/// @return kind, coordSysType
pub fn decideCoordSysUsageKind(
    // Component or series
    model: &ComponentModel,
) -> (CoordinateSystemUsageKind, Value) {
    // For backward compat, still not use `true` in model.get.
    let coordSysType = model.getShallow("coordinateSystem");
    let coordSysUsageOption = model.getShallowIgnoreParent("coordinateSystemUsage", true);
    let mut kind = CoordinateSystemUsageKind::None;

    if coordSysType.truthy() {
        let isSeries = model.isSeries();
        let coordSysUsageOption = coordSysUsageOption.or(if isSeries { "data" } else { "box" });

        // "data" is not supported in non-series components.
        if coordSysUsageOption.is("data") && isSeries {
            kind = CoordinateSystemUsageKind::Data;
        }
        // Not each coordinateSystem can be used as "box" for non-series components.
        if coordSysUsageOption.is("box")
            && (isSeries || coordSysType.as_str().is_some_and(canBeNonSeriesBoxCoordSys))
        {
            kind = CoordinateSystemUsageKind::Box;
        }
    }

    (kind, coordSysType)
}

type CoordSysInjectionProvider<'a> = &'a dyn Fn(&str, &ComponentModel) -> Option<Rc<dyn CoordinateSystem>>;

pub struct InjectCoordSysOpt<'a> {
    // series or component
    pub targetModel: &'a ComponentModel,
    pub coordSysType: &'a str,
    pub coordSysProvider: CoordSysInjectionProvider<'a>,
    pub isDefaultDataCoordSys: bool,
    pub allowNotFound: bool,
}

/// These cases are considered:
///  (A) Most series can use only "COORD_SYS_USAGE_KIND_DATA", but "COORD_SYS_USAGE_KIND_BOX" is not applicable:
///    - e.g., series.heatmap, series.line, series.bar, series.scatter, ...
///  (B) Some series and most components can use only "COORD_SYS_USAGE_KIND_BOX", but "COORD_SYS_USAGE_KIND_DATA"
///    is not applicable:
///    - e.g., series.pie, series.funnel, ...
///    - e.g., grid, polar, geo, title, ...
///  (C) Several series can use both "COORD_SYS_USAGE_KIND_BOX" and "COORD_SYS_USAGE_KIND_DATA", even at the same time:
///    - e.g., series.graph, series.map
///      - If graph or map series use "COORD_SYS_USAGE_KIND_BOX", it creates a internal coord sys as
///        "COORD_SYS_USAGE_KIND_DATA" to lay out its data.
///      - Graph series can use matrix coord sys as either the "COORD_SYS_USAGE_KIND_DATA" (each item layout
///        on one cell) or "COORD_SYS_USAGE_KIND_BOX" (the entire series are layout within one cell).
///    - To achieve this effect,
///      `series.coordinateSystemUsage: 'box'` needs to be specified explicitly.
///
/// Check these echarts option settings:
///  - If `series: {type: 'bar'}`:
///      COORD_SYS_USAGE_KIND_DATA: "cartesian2d",
///      COORD_SYS_USAGE_KIND_BOX: "none".
///      (since `coordinateSystem: 'cartesian2d'` is the default option in bar.)
///  - If `grid: {coordinateSystem: 'matrix'}`
///      COORD_SYS_USAGE_KIND_DATA: "none",
///      COORD_SYS_USAGE_KIND_BOX: "matrix".
///  - If `series: {type: 'pie', coordinateSystem: 'matrix'}`:
///      COORD_SYS_USAGE_KIND_DATA: "none",
///      COORD_SYS_USAGE_KIND_BOX: "matrix".
///      (since `coordinateSystemUsage: 'box'` is the default option in pie.)
///  - If `series: {type: 'graph', coordinateSystem: 'matrix'}`:
///      COORD_SYS_USAGE_KIND_DATA: "matrix",
///      COORD_SYS_USAGE_KIND_BOX: "none"
///  - If `series: {type: 'graph', coordinateSystem: 'matrix', coordinateSystemUsage: 'box'}`:
///      COORD_SYS_USAGE_KIND_DATA: "an internal view",
///      COORD_SYS_USAGE_KIND_BOX: "the internal view is laid out on a matrix"
///  - If `series: {type: 'map'}`:
///      COORD_SYS_USAGE_KIND_DATA: "a internal geo",
///      COORD_SYS_USAGE_KIND_BOX: "none"
///  - If `series: {type: 'map', coordinateSystem: 'geo', geoIndex: 0}`:
///      COORD_SYS_USAGE_KIND_DATA: "a geo",
///      COORD_SYS_USAGE_KIND_BOX: "none"
///  - If `series: {type: 'map', coordinateSystem: 'matrix'}`:
///      not_applicable
///  - If `series: {type: 'map', coordinateSystem: 'matrix', coordinateSystemUsage: 'box'}`:
///      COORD_SYS_USAGE_KIND_DATA: "an internal geo",
///      COORD_SYS_USAGE_KIND_BOX: "the internal geo is laid out on a matrix"
///
/// Usage
/// For case (A) & (B),
///  call `injectCoordSysByOption({coordSysType: 'aaa', ...})` once for each series/components.
/// For case (C),
///  call `injectCoordSysByOption({coordSysType: 'aaa', ...})` once for each series/components,
///  and then call `injectCoordSysByOption({coordSysType: 'bbb', ..., isDefaultDataCoordSys: true})`
///  once for each series/components.
pub fn injectCoordSysByOption(opt: InjectCoordSysOpt) -> CoordinateSystemUsageKind {
    let InjectCoordSysOpt { targetModel, coordSysType, coordSysProvider, isDefaultDataCoordSys, allowNotFound } = opt;

    let (mut kind, declaredType) = decideCoordSysUsageKind(targetModel);
    let mut isDeclared = declaredType.is(coordSysType);

    if isDefaultDataCoordSys && kind != CoordinateSystemUsageKind::Data {
        // If both `COORD_SYS_USAGE_KIND_DATA` and `COORD_SYS_USAGE_KIND_BOX` declared in one model.
        // There is the only case in series-graph, and no other cases yet.
        kind = CoordinateSystemUsageKind::Data;
        isDeclared = true;
    }

    if kind == CoordinateSystemUsageKind::None || !isDeclared {
        return CoordinateSystemUsageKind::None;
    }

    let Some(coordSys) = coordSysProvider(coordSysType, targetModel) else {
        if !allowNotFound {
            let (type_, index) = (targetModel.type_(), targetModel.componentIndex);
            platform::log(&format!("{coordSysType} cannot be found for {type_} (index: {index})."));
        }
        return CoordinateSystemUsageKind::None;
    };

    if kind == CoordinateSystemUsageKind::Data {
        targetModel.series.coordinateSystem.replace(Some(coordSys));
    } else {
        targetModel.boxCoordinateSystem.replace(Some(coordSys));
    }

    kind
}

/// The coordinate system of the component that is called like it. The component has it as `inner`.
pub fn simpleCoordSysInjectionProvider(
    coordSysType: &str,
    injectTargetModel: &ComponentModel,
) -> Option<Rc<dyn CoordinateSystem>> {
    let coordSysModel = injectTargetModel.getReferringComponents(coordSysType, SINGLE_REFERRING).models.into_iter().next()?;
    let coordSys = coordSysModel.series.coordinateSystem.borrow().clone();
    coordSys
}

/// The dimensions of a registered coordinate system
pub fn getCoordinateSystemDimensions(type_: &str) -> Option<Vec<Str>> {
    CoordinateSystemManager::get(type_).map(|creator| creator.dimensions.iter().map(|dim| (*dim).into()).collect())
}
