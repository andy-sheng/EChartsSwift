// Ported from echarts/src/chart/pie/pieLayout.ts — keep in sync with upstream

use std::cell::Cell;
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::obj;
use zrender::core::normalizeArcAngles;

use super::SERIES_TYPE_PIE;
use crate::core::{Api, StageHandler};
use crate::model::SeriesModel;
use crate::util::graphic::rectToObject;
use crate::util::layout::getCircleLayout;
use crate::util::model::createSimpleOverallStageHandler;
use crate::util::number::linearMap;

const PI2: f64 = PI * 2.0;
const RADIAN: f64 = PI / 180.0;

/// The whole sector of a series, without data
#[derive(Debug, Clone, Copy, Default)]
pub struct SeriesLayoutData {
    pub startAngle: f64,
    pub endAngle: f64,
    pub clockwise: bool,
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub r0: f64,
}

pub fn getSeriesLayoutData(seriesModel: &SeriesModel) -> Rc<Cell<SeriesLayoutData>> {
    seriesModel.inner()
}

pub fn pieLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_PIE, |ecModel, api, _| {
        ecModel.eachSeriesByType(SERIES_TYPE_PIE, |seriesModel, _| pieLayout(seriesModel, api));
    })
}

fn pieLayout(seriesModel: &Rc<SeriesModel>, api: &Api) {
    let data = seriesModel.getData();
    let Some(valueDim) = data.mapDimension("value") else { return };

    let circleLayout = getCircleLayout(seriesModel, api);
    let [cx, cy, r, r0] = [circleLayout.cx, circleLayout.cy, circleLayout.r, circleLayout.r0];

    let startAngle = -seriesModel.get("startAngle").to_number() * RADIAN;
    let padAngle = seriesModel.get("padAngle").to_number() * RADIAN;

    let endAngle = match seriesModel.get("endAngle") {
        endAngle if endAngle.is("auto") => startAngle - PI2,
        endAngle => -endAngle.to_number() * RADIAN,
    };

    let minAngle = seriesModel.get("minAngle").to_number() * RADIAN;

    let minAndPadAngle = minAngle + padAngle;

    let mut values = Vec::new();
    data.each(std::slice::from_ref(&valueDim), |value, _| values.push(value[0]));
    let validDataCount = values.iter().filter(|value| !value.is_nan()).count() as f64;

    let sum = data.getSum(valueDim.clone());
    // Sum may be 0
    let mut unitRadian = PI / if sum == 0.0 || sum.is_nan() { validDataCount } else { sum } * 2.0;

    let clockwise = seriesModel.get("clockwise").truthy();

    let roseType = seriesModel.get("roseType");
    let stillShowZeroSum = seriesModel.get("stillShowZeroSum").truthy();

    // [0...max]
    let extent = [0.0, data.getDataExtent(valueDim)[1]];

    let dir = if clockwise { 1.0 } else { -1.0 };
    let halfPadAngle = dir * padAngle / 2.0;
    let (startAngle, endAngle) = normalizeArcAngles(startAngle, endAngle, !clockwise);

    getSeriesLayoutData(seriesModel).set(SeriesLayoutData { startAngle, endAngle, clockwise, cx, cy, r, r0 });

    let angleRange = (endAngle - startAngle).abs();

    // In the case some sector angle is smaller than minAngle
    let mut restAngle = angleRange;
    let mut valueSumLargerThanMinAngle = 0.0;

    let mut currentAngle = startAngle;

    // Requird by `pieLabelLayout`.
    data.setLayout("viewRect", rectToObject(&circleLayout.viewRect));
    data.setLayout("r", r);

    // `angle` and the display angles of each item
    let mut angles = vec![[f64::NAN; 3]; values.len()];

    for (value, layout) in values.iter().zip(&mut angles) {
        if value.is_nan() {
            continue;
        }

        // FIXME 兼容 2.0 但是 roseType 是 area 的时候才是这样？
        let mut angle = if roseType.is("area") {
            angleRange / validDataCount
        } else if sum == 0.0 && stillShowZeroSum {
            unitRadian
        } else {
            value * unitRadian
        };

        if angle < minAndPadAngle {
            angle = minAndPadAngle;
            restAngle -= minAndPadAngle;
        } else {
            valueSumLargerThanMinAngle += value;
        }

        let endAngle = currentAngle + dir * angle;

        // calculate display angle
        *layout = if padAngle > angle {
            let actualStartAngle = currentAngle + dir * angle / 2.0;
            [angle, actualStartAngle, actualStartAngle]
        } else {
            [angle, currentAngle + halfPadAngle, endAngle - halfPadAngle]
        };

        currentAngle = endAngle;
    }

    // Some sector is constrained by minAngle and padAngle
    // Rest sectors needs recalculate angle
    if restAngle < PI2 && validDataCount != 0.0 {
        let valid = values.iter().zip(&mut angles).enumerate().filter(|(_, (value, _))| !value.is_nan());
        // Average the angle if rest angle is not enough after all angles is
        // Constrained by minAngle and padAngle
        if restAngle <= 1e-3 {
            let angle = angleRange / validDataCount;
            for (idx, (_, layout)) in valid {
                let idx = idx as f64;
                *layout = if angle < padAngle {
                    let actualStartAngle = startAngle + dir * (idx + 1.0 / 2.0) * angle;
                    [angle, actualStartAngle, actualStartAngle]
                } else {
                    let actualStartAngle = startAngle + dir * idx * angle + halfPadAngle;
                    [angle, actualStartAngle, startAngle + dir * (idx + 1.0) * angle - halfPadAngle]
                };
            }
        } else {
            unitRadian = restAngle / valueSumLargerThanMinAngle;
            currentAngle = startAngle;
            for (_, (value, layout)) in valid {
                let angle = if layout[0] == minAndPadAngle { minAndPadAngle } else { value * unitRadian };

                let [actualStartAngle, actualEndAngle] = if angle < padAngle {
                    let actualStartAngle = currentAngle + dir * angle / 2.0;
                    [actualStartAngle, actualStartAngle]
                } else {
                    [currentAngle + halfPadAngle, currentAngle + dir * angle - halfPadAngle]
                };

                *layout = [layout[0], actualStartAngle, actualEndAngle];
                currentAngle += dir * angle;
            }
        }
    }

    for (idx, (value, [angle, startAngle, endAngle])) in values.into_iter().zip(angles).enumerate() {
        let r = if !roseType.truthy() {
            r
        } else if value.is_nan() {
            f64::NAN
        } else {
            linearMap(value, extent, [r0, r], false)
        };
        data.setItemLayout(
            idx,
            obj! {
                angle: angle,
                startAngle: startAngle,
                endAngle: endAngle,
                clockwise: clockwise,
                cx: cx,
                cy: cy,
                r0: r0,
                r: r
            },
        );
    }
}
