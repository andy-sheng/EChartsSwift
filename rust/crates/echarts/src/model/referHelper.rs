// Ported from echarts/src/model/referHelper.ts — keep in sync with upstream
//! Helper for model references.
//! There are many manners to refer axis/coordSys.

// TODO
// merge relevant logic to this file?
// check: "modelHelper" of tooltip and "BrushTargetManager".

use std::rc::Rc;

use jsvalue::Str;

use super::{ComponentModel, SeriesModel};
use crate::coord::matrix::getDimensionModel;
use crate::coord::parallel::{
    getDimensions, getParallelAxisIndex, COMPONENT_TYPE_PARALLEL, COORD_SYS_TYPE_PARALLEL,
};
use crate::coord::polar::{findAxisModel, COMPONENT_TYPE_POLAR, COORD_SYS_TYPE_POLAR, POLAR_DIMENSIONS};
use crate::util::model::SINGLE_REFERRING;

/// For example:
/// ```text
/// {
///     coordSysName: 'cartesian2d',
///     coordSysDims: ['x', 'y', ...],
///     axisMap: HashMap({
///         x: xAxisModel,
///         y: yAxisModel
///     }),
///     categoryAxisMap: HashMap({
///         x: xAxisModel,
///         y: undefined
///     }),
///     // The index of the first category axis in `coordSysDims`.
///     // `null/undefined` means no category axis exists.
///     firstCategoryDimIndex: 1,
///     // To replace user specified encode.
/// }
/// ```
#[derive(Default)]
pub struct SeriesModelCoordSysInfo {
    pub coordSysName: Str,
    pub coordSysDims: Vec<Str>,
    axisMap: Vec<(Str, Rc<ComponentModel>)>,
}

impl SeriesModelCoordSysInfo {
    pub fn axis(&self, dim: &str) -> Option<&Rc<ComponentModel>> {
        self.axisMap.iter().find(|(name, _)| **name == *dim).map(|(_, axis)| axis)
    }

    pub fn categoryAxis(&self, dim: &str) -> Option<&Rc<ComponentModel>> {
        self.axis(dim).filter(|axis| isCategory(axis))
    }

    pub fn firstCategoryDimIndex(&self) -> Option<usize> {
        self.coordSysDims.iter().position(|dim| self.categoryAxis(dim).is_some())
    }
}

pub fn getCoordSysInfoBySeries(seriesModel: &SeriesModel) -> Option<SeriesModelCoordSysInfo> {
    let coordSysName = Str::new(seriesModel.get("coordinateSystem").as_str()?);
    if coordSysName == *COORD_SYS_TYPE_PARALLEL {
        return parallel(seriesModel, coordSysName);
    }
    if coordSysName == *COORD_SYS_TYPE_POLAR {
        return polar(seriesModel, coordSysName);
    }
    let dims = |dims: &[&'static str]| dims.iter().map(|dim| Str::from(*dim)).collect::<Vec<_>>();
    if coordSysName == *"matrix" {
        return matrix(seriesModel, coordSysName);
    }
    // TODO: refactor them to static member of each coord sys, rather than hard code here.
    let (coordSysDims, axisTypes): (_, &[&str]) = match &*coordSysName {
        "cartesian2d" => (dims(&["x", "y"]), &["xAxis", "yAxis"]),
        "singleAxis" => (dims(&["single"]), &["singleAxis"]),
        "geo" => (dims(&["lng", "lat"]), &[]),
        _ => return None,
    };
    let axisMap = coordSysDims.iter().zip(axisTypes).filter_map(|(dim, axisType)| {
        // (Upstream throws an error if there is no such axis.)
        let axis = seriesModel.getReferringComponents(axisType, SINGLE_REFERRING).models.into_iter().next()?;
        Some((dim.clone(), axis))
    });
    let axisMap = axisMap.collect();
    Some(SeriesModelCoordSysInfo { coordSysName, coordSysDims, axisMap })
}

/// upstream: `fetchers.parallel`
fn parallel(seriesModel: &SeriesModel, coordSysName: Str) -> Option<SeriesModelCoordSysInfo> {
    let ecModel = seriesModel.ecModel();
    // (Upstream throws an error if there is no such component.)
    let parallelIndex = seriesModel.get("parallelIndex").as_f64().map(|index| index as usize);
    let parallelModel = ecModel.getComponent(COMPONENT_TYPE_PARALLEL, parallelIndex)?;
    let coordSysDims = getDimensions(&parallelModel);

    let axisMap = coordSysDims.iter().zip(getParallelAxisIndex(&parallelModel)).filter_map(|(axisDim, axisIndex)| {
        Some((axisDim.clone(), ecModel.getComponent("parallelAxis", Some(axisIndex))?))
    });
    let axisMap = axisMap.collect();
    Some(SeriesModelCoordSysInfo { coordSysName, coordSysDims, axisMap })
}

/// upstream: `fetchers.matrix`
fn matrix(seriesModel: &SeriesModel, coordSysName: Str) -> Option<SeriesModelCoordSysInfo> {
    // (Upstream throws an error if there is no such component.)
    let matrixModel = seriesModel.getReferringComponents("matrix", SINGLE_REFERRING).models.into_iter().next()?;

    let coordSysDims: Vec<Str> = vec!["x".into(), "y".into()];
    let axisMap = coordSysDims.iter().enumerate().map(|(dimIdx, dim)| (dim.clone(), getDimensionModel(&matrixModel, dimIdx)));
    let axisMap = axisMap.collect();
    Some(SeriesModelCoordSysInfo { coordSysName, coordSysDims, axisMap })
}

/// upstream: `fetchers.polar`
fn polar(seriesModel: &SeriesModel, coordSysName: Str) -> Option<SeriesModelCoordSysInfo> {
    // (Upstream throws an error if there is no such component.)
    let polarModel =
        seriesModel.getReferringComponents(COMPONENT_TYPE_POLAR, SINGLE_REFERRING).models.into_iter().next()?;
    let coordSysDims = POLAR_DIMENSIONS.map(Str::from).to_vec();
    let axisMap = coordSysDims
        .iter()
        .zip(["radiusAxis", "angleAxis"])
        .filter_map(|(dim, axisType)| Some((dim.clone(), findAxisModel(&polarModel, axisType)?)))
        .collect();
    Some(SeriesModelCoordSysInfo { coordSysName, coordSysDims, axisMap })
}

fn isCategory(axisModel: &ComponentModel) -> bool {
    axisModel.get("type").is("category")
}
