// Ported from echarts/src/chart/boxplot/boxplotLayout.ts — keep in sync with upstream

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};

use super::boxplot_series::SERIES_TYPE_BOXPLOT;
use crate::chart::helper::axisSnippets::{
    createBandWidthBasedAxisContainShapeHandler, createMetricsNonOrdinalLinearPositiveMinGap, makeAxisStatKey,
};
use crate::chart::helper::whiskerBoxCommon::getWhiskerBoxesLayout;
use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt, FromStat};
use crate::coord::axisStatistics::{
    countSeriesOnAxisOnKey, eachAxisOnKey, eachSeriesOnAxisOnKey, requireAxisStatistics, AxisStatKeyedClient,
};
use crate::coord::scaleRawExtentInfo::registerAxisContainShapeHandler;
use crate::coord::Axis;
use crate::core::StageHandler;
use crate::model::{GlobalModel, SeriesModel};
use crate::util::number::parsePercent;

/// upstream: `createSimpleOverallStageHandler(SERIES_TYPE_BOXPLOT, boxplotLayout)`
/// (the `seriesType` of an overall stage handler only narrows the dirty check)
pub fn boxplotLayoutStageHandler() -> StageHandler {
    StageHandler::overall(|ecModel, _, _| boxplotLayout(ecModel))
}

fn boxplotLayout(ecModel: &Rc<GlobalModel>) {
    let axisStatKey = makeAxisStatKey(SERIES_TYPE_BOXPLOT);
    eachAxisOnKey(ecModel, &axisStatKey, |axis| {
        let seriesCount = countSeriesOnAxisOnKey(axis, &axisStatKey);
        if seriesCount == 0 {
            return;
        }
        let baseResult = calculateBase(axis, seriesCount);
        eachSeriesOnAxisOnKey(axis, &axisStatKey, |seriesModel| {
            let seriesIndex = seriesModel.seriesIndex();
            layoutSingleSeries(
                seriesModel,
                baseResult.boxOffsetList[&seriesIndex],
                baseResult.boxWidthList[&seriesIndex],
            );
        });
    });
}

struct BaseCalculationResult {
    boxOffsetList: HashMap<usize, f64>,
    boxWidthList: HashMap<usize, f64>,
}

/// Calculate offset and box width for each series.
fn calculateBase(baseAxis: &Rc<Axis>, seriesCount: usize) -> BaseCalculationResult {
    let mut boxWidthList: HashMap<usize, f64> = HashMap::new();
    let mut boxOffsetList: HashMap<usize, f64> = HashMap::new();
    let mut boundList: HashMap<usize, [f64; 2]> = HashMap::new();

    let axisStatKey = makeAxisStatKey(SERIES_TYPE_BOXPLOT);
    let bandWidth =
        calcBandWidth(baseAxis, CalculateBandWidthOpt { fromStat: Some(FromStat::Key(&axisStatKey)), min: Some(1.0) })
            .w;

    eachSeriesOnAxisOnKey(baseAxis, &axisStatKey, |seriesModel| {
        let boxWidthBound = seriesModel.get("boxWidth");
        let (bound0, bound1) = match boxWidthBound.as_array() {
            Some(bounds) => (bounds.first().cloned().unwrap_or_default(), bounds.get(1).cloned().unwrap_or_default()),
            None => (boxWidthBound.clone(), boxWidthBound.clone()),
        };
        let orZero = |bound: f64| if bound.is_nan() { 0.0 } else { bound };
        boundList.insert(
            seriesModel.seriesIndex(),
            [orZero(parsePercent(&bound0, bandWidth, 0.0)), orZero(parsePercent(&bound1, bandWidth, 0.0))],
        );
    });

    let availableWidth = bandWidth * 0.8 - 2.0;
    let boxGap = availableWidth / seriesCount as f64 * 0.3;
    let boxWidth = (availableWidth - boxGap * (seriesCount as f64 - 1.0)) / seriesCount as f64;
    let mut base = boxWidth / 2.0 - availableWidth / 2.0;

    eachSeriesOnAxisOnKey(baseAxis, &axisStatKey, |seriesModel| {
        let seriesIndex = seriesModel.seriesIndex();
        boxOffsetList.insert(seriesIndex, base);
        base += boxGap + boxWidth;

        let bound = boundList[&seriesIndex];
        boxWidthList.insert(seriesIndex, mathMin(mathMax(boxWidth, bound[0]), bound[1]));
    });

    BaseCalculationResult { boxOffsetList, boxWidthList }
}

/// Calculate points location for each series.
fn layoutSingleSeries(seriesModel: &Rc<SeriesModel>, offset: f64, boxWidth: f64) {
    let Some(coordSys) = seriesModel.coordinateSystem() else { return };
    let data = seriesModel.getData();
    let halfWidth = boxWidth / 2.0;
    let cDimIdx = if getWhiskerBoxesLayout(seriesModel) == "horizontal" { 0 } else { 1 };
    let vDimIdx = 1 - cDimIdx;
    let coordDims = ["x", "y"];
    let cDim = data.mapDimension(coordDims[cDimIdx]);
    let vDims = data.mapDimensionsAll(coordDims[vDimIdx]);

    let (Some(cDim), true) = (cDim, vDims.len() >= 5) else {
        return;
    };

    let getPoint = |axisDimVal: f64, dim: &str, dataIndex: usize| -> [f64; 2] {
        let val = data.get(dim, dataIndex);
        let mut p = [Value::Undefined, Value::Undefined];
        p[cDimIdx] = axisDimVal.into();
        p[vDimIdx] = val.into();
        if axisDimVal.is_nan() || val.is_nan() {
            [f64::NAN, f64::NAN]
        } else {
            let mut point = coordSys.dataToPoint(&p, false);
            point[cDimIdx] += offset;
            point
        }
    };

    let addBodyEnd = |ends: &mut Vec<[f64; 2]>, point: [f64; 2], start: bool| {
        let mut point1 = point;
        let mut point2 = point;
        point1[cDimIdx] += halfWidth;
        point2[cDimIdx] -= halfWidth;
        if start {
            ends.push(point1);
            ends.push(point2);
        } else {
            ends.push(point2);
            ends.push(point1);
        }
    };

    let layEndLine = |ends: &mut Vec<[f64; 2]>, endCenter: [f64; 2]| {
        let mut from = endCenter;
        let mut to = endCenter;
        from[cDimIdx] -= halfWidth;
        to[cDimIdx] += halfWidth;
        ends.push(from);
        ends.push(to);
    };

    for dataIndex in 0..data.count() {
        let axisDimVal = data.get(&cDim, dataIndex);

        let median = getPoint(axisDimVal, &vDims[2], dataIndex);
        let end1 = getPoint(axisDimVal, &vDims[0], dataIndex);
        let end2 = getPoint(axisDimVal, &vDims[1], dataIndex);
        let end4 = getPoint(axisDimVal, &vDims[3], dataIndex);
        let end5 = getPoint(axisDimVal, &vDims[4], dataIndex);

        let mut ends: Vec<[f64; 2]> = Vec::new();
        addBodyEnd(&mut ends, end2, false);
        addBodyEnd(&mut ends, end4, true);

        ends.push(end1);
        ends.push(end2);
        ends.push(end5);
        ends.push(end4);
        layEndLine(&mut ends, end1);
        layEndLine(&mut ends, end5);
        layEndLine(&mut ends, median);

        let ends: Vec<Value> =
            ends.into_iter().map(|point| Value::from(vec![Value::Num(point[0]), Value::Num(point[1])])).collect();
        data.setItemLayout(
            dataIndex,
            obj! {
                initBaseline: median[vDimIdx],
                ends: Value::from(ends)
            },
        );
    }
}

pub fn registerBoxplotAxisHandlers() {
    thread_local!(static isRegistered: Cell<bool> = const { Cell::new(false) });
    if isRegistered.replace(true) {
        return;
    }
    let axisStatKey = makeAxisStatKey(SERIES_TYPE_BOXPLOT);
    requireAxisStatistics(AxisStatKeyedClient {
        key: axisStatKey.clone(),
        seriesType: SERIES_TYPE_BOXPLOT,
        baseAxis: true,
        coordSysType: None,
        getMetrics: createMetricsNonOrdinalLinearPositiveMinGap,
    });
    registerAxisContainShapeHandler(axisStatKey.clone(), createBandWidthBasedAxisContainShapeHandler(axisStatKey));
}
