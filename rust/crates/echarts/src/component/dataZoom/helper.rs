// Ported from echarts/src/component/dataZoom/helper.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Str, Value};

use crate::coord::CoordinateSystemMaster;
use crate::core::Api;
use crate::model::{ComponentModel, ComponentQuery, GlobalModel};
use crate::util::cycleCache::getCachePerECPrepare;

use super::dataZoomModel;
use super::AxisProxy;

// (`DataZoomPayloadBatchItem` is a plain `Object` with `dataZoomId`, `start`, `end`,
// `startValue`, `endValue` here.)

pub struct DataZoomReferCoordSysInfo {
    pub model: Rc<ComponentModel>,
    // Notice: if two dataZooms refer the same coordinate system model,
    // (1) The axis they referred may different
    // (2) The sequence the axisModels matters, may different in
    // different dataZooms.
    pub axisModels: RefCell<Vec<Rc<ComponentModel>>>,
}

pub const DATA_ZOOM_AXIS_DIMENSIONS: [&str; 5] = ["x", "y", "radius", "angle", "single"];

/// upstream: `ecModelCacheInner`, see `ensureAxisProxyMap`
#[derive(Default)]
struct EcModelCacheStore {
    /// Key: `axisModel.uid`
    axisProxyMap: RefCell<Vec<(Str, Rc<AxisProxy>)>>,
}

// Supported coords.
// FIXME: polar has been broken (but rarely used).
const SERIES_COORDS: [&str; 3] = ["cartesian2d", "polar", "singleAxis"];

pub fn isCoordSupported(seriesModel: &ComponentModel) -> bool {
    let coordType = seriesModel.get("coordinateSystem");
    coordType.as_str().is_some_and(|coordType| SERIES_COORDS.contains(&coordType))
}

pub fn getAxisMainType(axisDim: &str) -> String {
    debug_assert!(!axisDim.is_empty());
    format!("{axisDim}Axis")
}

pub fn getAxisIndexPropName(axisDim: &str) -> String {
    debug_assert!(!axisDim.is_empty());
    format!("{axisDim}AxisIndex")
}

pub fn getAxisIdPropName(axisDim: &str) -> String {
    debug_assert!(!axisDim.is_empty());
    format!("{axisDim}AxisId")
}

/// If two dataZoomModels has the same axis controlled, we say that they are 'linked'.
/// This function finds all linked dataZoomModels start from the given payload.
pub fn findEffectedDataZooms(ecModel: &GlobalModel, payload: &Value) -> Vec<Rc<ComponentModel>> {
    // Key: `DataZoomAxisDimension`
    let mut axisRecords: Vec<(Str, Vec<bool>)> = Vec::new();
    let mut effectedModels: Vec<Rc<ComponentModel>> = Vec::new();
    // Key: uid of dataZoomModel
    let mut effectedModelMap: Vec<Str> = Vec::new();

    fn markAxisControlled(axisRecords: &mut Vec<(Str, Vec<bool>)>, dataZoomModel: &Rc<ComponentModel>) {
        dataZoomModel::eachTargetAxis(dataZoomModel, |axisDim, axisIndex| {
            let pos = match axisRecords.iter().position(|(dim, _)| dim == axisDim) {
                Some(pos) => pos,
                None => {
                    axisRecords.push((axisDim.clone(), Vec::new()));
                    axisRecords.len() - 1
                }
            };
            let axisIdxArr = &mut axisRecords[pos].1;
            if axisIdxArr.len() <= axisIndex {
                axisIdxArr.resize(axisIndex + 1, false);
            }
            axisIdxArr[axisIndex] = true;
        });
    }

    fn addToEffected(
        effectedModelMap: &mut Vec<Str>,
        effectedModels: &mut Vec<Rc<ComponentModel>>,
        axisRecords: &mut Vec<(Str, Vec<bool>)>,
        dataZoom: &Rc<ComponentModel>,
    ) {
        effectedModelMap.push(dataZoom.uid.clone());
        effectedModels.push(dataZoom.clone());
        markAxisControlled(axisRecords, dataZoom);
    }

    fn isLinked(axisRecords: &[(Str, Vec<bool>)], dataZoomModel: &Rc<ComponentModel>) -> bool {
        let mut isLink = false;
        dataZoomModel::eachTargetAxis(dataZoomModel, |axisDim, axisIndex| {
            let axisIdxArr = axisRecords.iter().find(|(dim, _)| dim == axisDim).map(|(_, arr)| arr);
            if axisIdxArr.is_some_and(|arr| arr.get(axisIndex).copied().unwrap_or(false)) {
                isLink = true;
            }
        });
        isLink
    }

    // Find the dataZooms specified by payload.
    for dataZoomModel in ecModel.queryComponents(&ComponentQuery {
        mainType: "dataZoom".into(),
        subType: None,
        index: payload.get("dataZoomIndex").clone(),
        id: payload.get("dataZoomId").clone(),
        name: payload.get("dataZoomName").clone(),
    }) {
        if !effectedModelMap.contains(&dataZoomModel.uid) {
            addToEffected(&mut effectedModelMap, &mut effectedModels, &mut axisRecords, &dataZoomModel);
        }
    }

    // Start from the given dataZoomModels, travel the graph to find
    // all of the linked dataZoom models.
    loop {
        let mut foundNewLink = false;
        ecModel.eachComponent("dataZoom", |dataZoomModel, _| {
            if !effectedModelMap.contains(&dataZoomModel.uid) && isLinked(&axisRecords, dataZoomModel) {
                addToEffected(&mut effectedModelMap, &mut effectedModels, &mut axisRecords, dataZoomModel);
                foundNewLink = true;
            }
        });
        if !foundNewLink {
            break;
        }
    }

    effectedModels
}

pub struct CollectedCoordSysInfo {
    pub infoList: Vec<Rc<DataZoomReferCoordSysInfo>>,
    /// Key: coordSysModel.uid
    pub infoMap: Vec<(Str, Rc<DataZoomReferCoordSysInfo>)>,
}

/// Find the first target coordinate system.
/// Available after model built.
///
/// @return Like {
///                  grid: [
///                      {model: coord0, axisModels: [axis1, axis3], coordIndex: 1},
///                      {model: coord1, axisModels: [axis0, axis2], coordIndex: 0},
///                      ...
///                  ],  // cartesians must not be null/undefined.
///                  polar: [
///                      {model: coord0, axisModels: [axis4], coordIndex: 0},
///                      ...
///                  ],  // polars must not be null/undefined.
///                  singleAxis: [
///                      {model: coord0, axisModels: [], coordIndex: 0}
///                  ]
///              }
pub fn collectReferCoordSysModelInfo(dataZoomModel: &Rc<ComponentModel>) -> CollectedCoordSysInfo {
    let ecModel = dataZoomModel.ecModel();
    let mut coordSysInfoWrap = CollectedCoordSysInfo { infoList: Vec::new(), infoMap: Vec::new() };

    dataZoomModel::eachTargetAxis(dataZoomModel, |axisDim, axisIndex| {
        let Some(axisModel) = ecModel.getComponent(&getAxisMainType(axisDim), Some(axisIndex)) else {
            return;
        };
        let Some(coordSysModel) = axisModel.getCoordSysModel() else {
            return;
        };

        let coordSysUid = &coordSysModel.uid;
        let coordSysInfo = match coordSysInfoWrap.infoMap.iter().find(|(uid, _)| uid == coordSysUid) {
            Some((_, coordSysInfo)) => coordSysInfo.clone(),
            None => {
                let coordSysInfo = Rc::new(DataZoomReferCoordSysInfo {
                    model: coordSysModel.clone(),
                    axisModels: RefCell::new(Vec::new()),
                });
                coordSysInfoWrap.infoList.push(coordSysInfo.clone());
                coordSysInfoWrap.infoMap.push((coordSysUid.clone(), coordSysInfo.clone()));
                coordSysInfo
            }
        };

        coordSysInfo.axisModels.borrow_mut().push(axisModel);
    });

    coordSysInfoWrap
}

/// upstream: `coordSysModel.coordinateSystem`, of a grid, a polar or a single axis
pub fn coordSysOfModel(api: &Api, coordSysModel: &Rc<ComponentModel>) -> Option<Rc<dyn CoordinateSystemMaster>> {
    api.getCoordinateSystems()
        .into_iter()
        .find(|coordSys| coordSys.model().is_some_and(|model| Rc::ptr_eq(&model, coordSysModel)))
}

/// upstream: `ensureAxisProxyMap`
// Consider some axes may be deleted, and dataZoom options may be changed at and only at each run of
// "ec prepare", we save axis proxies to a cache that is auto-cleared for each run of "ec prepare".
fn ensureAxisProxyMap(ecModel: &GlobalModel) -> Rc<EcModelCacheStore> {
    getCachePerECPrepare::<EcModelCacheStore>(ecModel)
}

pub fn getAxisProxyFromModel(axisModel: Option<&Rc<ComponentModel>>) -> Option<Rc<AxisProxy>> {
    let axisModel = axisModel?;
    let store = ensureAxisProxyMap(&axisModel.ecModel());
    let map = store.axisProxyMap.borrow();
    map.iter().find(|(uid, _)| *uid == axisModel.uid).map(|(_, axisProxy)| axisProxy.clone())
}

pub fn setAxisProxyToModel(axisModel: &Rc<ComponentModel>, axisProxy: Rc<AxisProxy>) {
    let store = ensureAxisProxyMap(&axisModel.ecModel());
    let mut map = store.axisProxyMap.borrow_mut();
    match map.iter_mut().find(|(uid, _)| *uid == axisModel.uid) {
        Some((_, existing)) => *existing = axisProxy,
        None => map.push((axisModel.uid.clone(), axisProxy)),
    }
}

/// NOTICE: If `axis_a` aligns to `axis_b`, but they are not controlled by
/// the same `dataZoom`, do not consider `axis_b` as `alignTo` and
/// then do not input it into `AxisProxy#reset`.
pub fn getAlignTo(dataZoomModel: &Rc<ComponentModel>, axisProxy: &AxisProxy) -> Option<Rc<AxisProxy>> {
    let alignToAxis = axisProxy.getAxisModel()?.axis()?.__alignTo.borrow().clone();
    let alignToAxis = alignToAxis?;
    let alignToModel = alignToAxis.model();
    if dataZoomModel::getAxisProxy(dataZoomModel, &alignToAxis.dim, alignToModel.componentIndex).is_some() {
        getAxisProxyFromModel(Some(&alignToModel))
    } else {
        None
    }
}
