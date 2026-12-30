// Ported from echarts/src/chart/line/lineAnimationDiff.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;
use zrender::graphic::shape::FlatPoints;

use super::helper::{getStackedOnPoint, prepareDataCoordInfo};
use crate::coord::CoordinateSystem;
use crate::data::{DiffOp, SeriesData};
use crate::util::vendor::float32;

pub struct LineAnimationDiff {
    pub current: FlatPoints,
    pub next: FlatPoints,

    pub stackedOnCurrent: FlatPoints,
    pub stackedOnNext: FlatPoints,

    /// For each point, whether it has existed before, and if so its index in the new data. upstream: `status`
    pub updated: Vec<Option<usize>>,
}

/// One of the points that the line consists of during the animation
struct DiffPoint {
    current: [f64; 2],
    next: [f64; 2],
    // Points for stacking base line
    stackedOnCurrent: [f64; 2],
    stackedOnNext: [f64; 2],
    updated: Option<usize>,
    rawIndex: usize,
}

/// The point with an index. Undefined numbers become NaN.
fn pointAt(points: &[f64], idx: usize) -> [f64; 2] {
    [idx * 2, idx * 2 + 1].map(|i| points.get(i).copied().unwrap_or(f64::NAN))
}

#[allow(clippy::too_many_arguments)]
pub fn lineAnimationDiff(
    oldData: &SeriesData, newData: &SeriesData, oldStackedOnPoints: &[f64], newStackedOnPoints: &[f64],
    oldCoordSys: &dyn CoordinateSystem, oldValueOrigin: &Value,
) -> LineAnimationDiff {
    let newDataOldCoordInfo = prepareDataCoordInfo(oldCoordSys, newData, oldValueOrigin);

    let pointsOf = |data: &SeriesData| data.getLayout("points").native::<Vec<f64>>().unwrap_or_default();
    let oldPoints = pointsOf(oldData);
    let newPoints = pointsOf(newData);

    let mut points = Vec::new();
    for diffItem in newData.diff(Some(oldData)).execute() {
        // FIXME, animation is not so perfect when dataZoom window moves fast
        // Which is in case remvoing or add more than one data in the tail or head
        points.push(match diffItem {
            DiffOp::Update(newIdx, oldIdx) => {
                let next = pointAt(&newPoints, newIdx);
                let current = pointAt(&oldPoints, oldIdx);
                // If previous data is NaN, use next point directly
                let isNaN = current[0].is_nan() || current[1].is_nan();
                DiffPoint {
                    current: if isNaN { next } else { current },
                    next,
                    stackedOnCurrent: pointAt(oldStackedOnPoints, oldIdx),
                    stackedOnNext: pointAt(newStackedOnPoints, newIdx),
                    updated: Some(newIdx),
                    rawIndex: newData.getRawIndex(newIdx),
                }
            }
            DiffOp::Add(newIdx) => {
                let Some(newDataOldCoordInfo) = &newDataOldCoordInfo else { continue };
                let oldPt: Vec<Value> = (newDataOldCoordInfo.dataDimsForPoint.iter().take(2))
                    .map(|dim| dim.as_ref().map_or(f64::NAN, |dim| newData.get(dim, newIdx)).into())
                    .collect();
                DiffPoint {
                    current: oldCoordSys.dataToPoint(&oldPt, false),
                    next: pointAt(&newPoints, newIdx),
                    stackedOnCurrent: getStackedOnPoint(newDataOldCoordInfo, oldCoordSys, newData, newIdx),
                    stackedOnNext: pointAt(newStackedOnPoints, newIdx),
                    updated: None,
                    rawIndex: newData.getRawIndex(newIdx),
                }
            }
            _ => continue,
        });
    }

    // Diff result may be crossed if all items are changed
    // Sort by data index
    points.sort_by_key(|point| point.rawIndex);

    let list = |of: fn(&DiffPoint) -> [f64; 2]| -> FlatPoints {
        Rc::new(points.iter().flat_map(|point| of(point).map(float32)).collect())
    };
    LineAnimationDiff {
        current: list(|point| point.current),
        next: list(|point| point.next),

        stackedOnCurrent: list(|point| point.stackedOnCurrent),
        stackedOnNext: list(|point| point.stackedOnNext),

        updated: points.iter().map(|point| point.updated).collect(),
    }
}
