// Ported from echarts/src/chart/themeRiver/themeRiverLayout.ts — keep in sync with upstream

use jsvalue::{obj, Value};

use super::theme_river_series::getLayerSeries;
use super::SERIES_TYPE_THEME_RIVER;
use crate::coord::single::Single;
use crate::coord::{downcast, CoordinateSystem as _};
use crate::core::StageHandler;
use crate::data::SeriesData;
use crate::model::SeriesModel;
use crate::util::layout::LayoutOrient;
use crate::util::model::createSimpleOverallStageHandler;
use crate::util::number::parsePercent;

pub fn themeRiverLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_THEME_RIVER, |ecModel, _, _| {
        ecModel.eachSeriesByType(SERIES_TYPE_THEME_RIVER, |seriesModel, _| themeRiverLayout(seriesModel));
    })
}

fn themeRiverLayout(seriesModel: &SeriesModel) {
    let data = seriesModel.getData();

    // (Upstream throws an error if there is no such axis.)
    let Some(single) = seriesModel.coordinateSystem().and_then(downcast::<Single>) else { return };

    // use the axis boundingRect for view
    let rect = single.getRect();

    let axis = single.getAxis();

    let size = if axis.orient.get() == LayoutOrient::Horizontal { rect.height } else { rect.width };
    let boundaryGap = seriesModel.get("boundaryGap");
    let boundaryGap = [0, 1].map(|index| parsePercent(boundaryGap.at(index), size, 0.0));
    // Upstream writes the numbers into the option, so a gap in percent only counts for the first size.
    seriesModel.updateOption(|option| {
        if let Some(option) = option.get_mut("boundaryGap").and_then(Value::array_mut) {
            for (item, gap) in option.iter_mut().zip(boundaryGap) {
                *item = gap.into();
            }
        }
    });
    doThemeRiverLayout(&data, seriesModel, &single, size - boundaryGap[0] - boundaryGap[1]);

    data.setLayout(
        "layoutInfo",
        obj! {
            rect: obj! { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
            boundaryGap: &boundaryGap[..]
        },
    );
}

/// The layout information about themeriver
///
/// @param data  data in the series
/// @param seriesModel  the model object of themeRiver series
/// @param height  value used to compute every series height
fn doThemeRiverLayout(data: &SeriesData, seriesModel: &SeriesModel, coordSys: &Single, height: f64) {
    if data.count() == 0 {
        return;
    }
    // the data in each layer are organized into a series.
    let layerSeries = getLayerSeries(seriesModel);

    // the points in each layer.
    let timeDim = data.mapDimension("single").unwrap_or_default();
    let valueDim = data.mapDimension("value").unwrap_or_default();
    let toPoint = |idx: &usize| {
        let pt = coordSys.dataToPoint(&data.getValues(std::slice::from_ref(&timeDim), *idx), false);
        [pt[0], data.get(&valueDim, *idx)]
    };
    let layerPoints: Vec<Vec<[f64; 2]>> =
        layerSeries.iter().map(|singleLayer| singleLayer.indices.iter().map(toPoint).collect()).collect();

    let (baseLine, max) = computeBaseline(&layerPoints);
    let ky = height / max;

    // set layout information for each item.
    for (j, baseLine) in baseLine.iter().enumerate() {
        let mut baseY0 = baseLine * ky;
        for (i, layer) in layerSeries.iter().enumerate() {
            if i > 0 {
                baseY0 += valueAt(&layerPoints[i - 1], j) * ky;
            }
            // (Upstream throws an error if a layer has less points than the first one.)
            let (Some(index), Some(point)) = (layer.indices.get(j), layerPoints[i].get(j)) else { continue };
            data.setItemLayout(*index, obj! { layerIndex: i, x: point[0], y0: baseY0, y: point[1] * ky });
        }
    }
}

fn valueAt(points: &[[f64; 2]], index: usize) -> f64 {
    points.get(index).map_or(f64::NAN, |point| point[1])
}

/// Compute the baseLine of the rawdata
/// Inspired by Lee Byron's paper Stacked Graphs - Geometry & Aesthetics
///
/// @param  data  the points in each layer
/// @return `y0` and `max`
fn computeBaseline(data: &[Vec<[f64; 2]>]) -> (Vec<f64>, f64) {
    let pointNum = data[0].len();
    let mut sums = Vec::with_capacity(pointNum);
    let mut max = 0.0;

    for i in 0..pointNum {
        let mut temp = 0.0;
        for layer in data {
            temp += valueAt(layer, i);
        }
        if temp > max {
            max = temp;
        }
        sums.push(temp);
    }

    let y0: Vec<f64> = sums.iter().map(|sum| (max - sum) / 2.0).collect();

    max = 0.0;
    for (sum, y0) in sums.iter().zip(&y0) {
        let sum = sum + y0;
        if sum > max {
            max = sum;
        }
    }

    (y0, max)
}
