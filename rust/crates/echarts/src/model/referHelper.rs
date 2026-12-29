// Ported from echarts/src/model/referHelper.ts — keep in sync with upstream
//! Helper for model references.
//! There are many manners to refer axis/coordSys.
//!
//! TODO: polar, parallel

// TODO
// merge relevant logic to this file?
// check: "modelHelper" of tooltip and "BrushTargetManager".

use std::rc::Rc;

use jsvalue::Str;

use super::{ComponentModel, SeriesModel};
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
    let dims = |dims: &[&'static str]| dims.iter().map(|dim| Str::from(*dim)).collect::<Vec<_>>();
    // TODO: refactor them to static member of each coord sys, rather than hard code here.
    let (coordSysDims, axisTypes): (_, &[&str]) = match &*coordSysName {
        "cartesian2d" => (dims(&["x", "y"]), &["xAxis", "yAxis"]),
        "singleAxis" => (dims(&["single"]), &["singleAxis"]),
        "geo" => (dims(&["lng", "lat"]), &[]),
        // TODO: the category axes of a matrix, see `getDimensionModel`
        "matrix" => (dims(&["x", "y"]), &[]),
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

fn isCategory(axisModel: &ComponentModel) -> bool {
    axisModel.get("type").is("category")
}
