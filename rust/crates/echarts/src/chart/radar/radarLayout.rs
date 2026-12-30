// Ported from echarts/src/chart/radar/radarLayout.ts — keep in sync with upstream

use jsvalue::{Str, Value};

use super::SERIES_TYPE_RADAR;
use crate::coord::radar::{radarOf, Radar};
use crate::core::StageHandler;
use crate::model::GlobalModel;
use crate::util::model::createSimpleOverallStageHandler;

type Point = [f64; 2];

pub fn radarLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_RADAR, |ecModel, _, _| radarLayout(ecModel))
}

fn radarLayout(ecModel: &GlobalModel) {
    ecModel.eachSeriesByType(SERIES_TYPE_RADAR, |seriesModel, _| {
        let data = seriesModel.getData();
        let Some(coordSys) = radarOf(seriesModel) else { return };
        let mut points: Vec<Vec<Point>> = vec![Vec::new(); data.count()];

        let axes = coordSys.getIndicatorAxes();

        for (axisIndex, axis) in axes.iter().enumerate() {
            let Some(dim) = data.mapDimension(&axis.dim) else { continue };
            data.each(&[dim], |val, dataIndex| {
                let point = coordSys.valueToPoint(val[0], axisIndex);
                let points = &mut points[dataIndex];
                points.resize(axisIndex, getValueMissingPoint(&coordSys));
                points.push(if isValidPoint(&point) { point } else { getValueMissingPoint(&coordSys) });
            });
        }

        // Close polygon
        data.each::<Str>(&[], |_, idx| {
            // TODO
            // Is it appropriate to connect to the next data when some data is missing?
            // Or, should trade it like `connectNull` in line chart?
            let points = &mut points[idx];
            let firstPoint =
                points.iter().find(|point| isValidPoint(point)).copied().unwrap_or_else(|| getValueMissingPoint(&coordSys));

            // Copy the first actual point to the end of the array
            points.push(firstPoint);
            data.setItemLayout(idx, points.iter().map(|point| Value::from(&point[..])).collect::<Vec<_>>());
        });
    });
}

fn isValidPoint(point: &Point) -> bool {
    !point[0].is_nan() && !point[1].is_nan()
}

fn getValueMissingPoint(coordSys: &Radar) -> Point {
    // It is error-prone to input [NaN, NaN] into polygon, polygon.
    // (probably cause problem when refreshing or animating)
    [coordSys.cx(), coordSys.cy()]
}
