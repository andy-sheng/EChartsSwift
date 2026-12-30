// Ported from echarts/src/chart/candlestick/candlestickLayout.ts — keep in sync with upstream

use std::cell::Cell;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::graphic::helper::subPixelOptimize::subPixelOptimize;

use super::candlestick_series::SERIES_TYPE_CANDLESTICK;
use crate::chart::helper::axisSnippets::{
    createBandWidthBasedAxisContainShapeHandler, createMetricsNonOrdinalLinearPositiveMinGap, makeAxisStatKey,
};
use crate::chart::helper::createRenderPlanner::createRenderPlanner;
use crate::chart::helper::whiskerBoxCommon::getWhiskerBoxesLayout;
use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt, FromStat};
use crate::coord::axisStatistics::{requireAxisStatistics, AxisStatKeyedClient};
use crate::coord::scaleRawExtentInfo::registerAxisContainShapeHandler;
use crate::core::{StageHandler, StageHandlerProgressExecutor, TaskProgressParams};
use crate::data::SeriesData;
use crate::model::SeriesModel;
use crate::util::number::parsePercent;
use crate::util::vendor::float32;

pub fn candlestickLayout() -> StageHandler {
    StageHandler::series(Some(SERIES_TYPE_CANDLESTICK), |seriesModel, _, _, _| {
        let coordSys = seriesModel.coordinateSystem()?;
        let data = seriesModel.getData();
        let candleWidth = calculateCandleWidth(seriesModel, &data);
        let cDimIdx = if getWhiskerBoxesLayout(seriesModel) == "horizontal" { 0 } else { 1 };
        let vDimIdx = 1 - cDimIdx;
        let coordDims = ["x", "y"];
        let cDimI = data.mapDimension(coordDims[cDimIdx]).and_then(|dim| data.getDimensionIndex(dim));
        let vDimsI: Vec<Option<usize>> = data
            .mapDimensionsAll(coordDims[vDimIdx])
            .into_iter()
            .map(|dim| data.getDimensionIndex(dim))
            .collect();

        data.setLayout("candleWidth", candleWidth);
        // The value is experimented visually.
        data.setLayout("isSimpleBox", candleWidth <= 1.3);

        let (cDimI, true) = (cDimI?, vDimsI.len() >= 4) else {
            return None;
        };
        let openDimI = vDimsI[0]?;
        let closeDimI = vDimsI[1]?;
        let lowestDimI = vDimsI[2]?;
        let highestDimI = vDimsI[3]?;

        let isLarge = seriesModel.series.pipelineContext.get().large;
        let seriesModel = seriesModel.clone();

        let largeProgress = {
            let coordSys = coordSys.clone();
            move |params: &TaskProgressParams, data: &Rc<SeriesData>| {
                // Structure: [sign, x, yhigh, ylow, sign, x, yhigh, ylow, ...]
                let mut points: Vec<f64> = Vec::with_capacity(params.count * 4);
                let store = data.getStore();
                let hasDojiColor = seriesModel.get(["itemStyle", "borderColorDoji"]).truthy();

                while let Some(dataIndex) = params.next() {
                    let axisDimVal = store.get(cDimI, dataIndex);
                    let openVal = store.get(openDimI, dataIndex);
                    let closeVal = store.get(closeDimI, dataIndex);
                    let lowestVal = store.get(lowestDimI, dataIndex);
                    let highestVal = store.get(highestDimI, dataIndex);

                    if axisDimVal.is_nan() || lowestVal.is_nan() || highestVal.is_nan() {
                        points.extend([f64::NAN, 0.0, 0.0, 0.0]);
                        continue;
                    }

                    points.push(getSign(&store, dataIndex, openVal, closeVal, closeDimI, hasDojiColor) as f64);

                    let mut tmpIn = [Value::Undefined, Value::Undefined];
                    tmpIn[cDimIdx] = axisDimVal.into();

                    tmpIn[vDimIdx] = lowestVal.into();
                    let point = coordSys.dataToPoint(&tmpIn, false);
                    points.push(float32(point[0]));
                    points.push(float32(point[1]));
                    tmpIn[vDimIdx] = highestVal.into();
                    let point = coordSys.dataToPoint(&tmpIn, false);
                    points.push(float32(point[1]));
                }

                data.setLayout("largePoints", Value::Native(Rc::new(points)));
            }
        };

        let normalProgress = move |params: &TaskProgressParams, data: &Rc<SeriesData>| {
            let getPoint = |val: f64, axisDimVal: f64| -> [f64; 2] {
                let mut p = [Value::Undefined, Value::Undefined];
                p[cDimIdx] = axisDimVal.into();
                p[vDimIdx] = val.into();
                if axisDimVal.is_nan() || val.is_nan() {
                    [f64::NAN, f64::NAN]
                } else {
                    coordSys.dataToPoint(&p, false)
                }
            };

            let addBodyEnd = |ends: &mut Vec<Value>, point: [f64; 2], start: bool| {
                let mut point1 = point;
                let mut point2 = point;

                point1[cDimIdx] = subPixelOptimize(point1[cDimIdx] + candleWidth / 2.0, 1.0, false);
                point2[cDimIdx] = subPixelOptimize(point2[cDimIdx] - candleWidth / 2.0, 1.0, true);

                let as_value = |point: [f64; 2]| Value::from(vec![Value::Num(point[0]), Value::Num(point[1])]);
                if start {
                    ends.push(as_value(point1));
                    ends.push(as_value(point2));
                } else {
                    ends.push(as_value(point2));
                    ends.push(as_value(point1));
                }
            };

            let makeBrushRect = |lowestVal: f64, highestVal: f64, axisDimVal: f64| {
                let mut pmin = getPoint(lowestVal, axisDimVal);
                let mut pmax = getPoint(highestVal, axisDimVal);

                pmin[cDimIdx] -= candleWidth / 2.0;
                pmax[cDimIdx] -= candleWidth / 2.0;

                obj! {
                    x: pmin[0],
                    y: pmin[1],
                    width: if vDimIdx == 1 { candleWidth } else { pmax[0] - pmin[0] },
                    height: if vDimIdx == 1 { pmax[1] - pmin[1] } else { candleWidth }
                }
            };

            let subPixelOptimizePoint = |mut point: [f64; 2]| -> Value {
                point[cDimIdx] = subPixelOptimize(point[cDimIdx], 1.0, false);
                vec![Value::Num(point[0]), Value::Num(point[1])].into()
            };

            let store = data.getStore();
            while let Some(dataIndex) = params.next() {
                let axisDimVal = store.get(cDimI, dataIndex);
                let openVal = store.get(openDimI, dataIndex);
                let closeVal = store.get(closeDimI, dataIndex);
                let lowestVal = store.get(lowestDimI, dataIndex);
                let highestVal = store.get(highestDimI, dataIndex);

                let ocLow = mathMin(openVal, closeVal);
                let ocHigh = mathMax(openVal, closeVal);

                let ocLowPoint = getPoint(ocLow, axisDimVal);
                let ocHighPoint = getPoint(ocHigh, axisDimVal);
                let lowestPoint = getPoint(lowestVal, axisDimVal);
                let highestPoint = getPoint(highestVal, axisDimVal);

                let mut ends: Vec<Value> = Vec::new();
                addBodyEnd(&mut ends, ocHighPoint, false);
                addBodyEnd(&mut ends, ocLowPoint, true);

                ends.push(subPixelOptimizePoint(highestPoint));
                ends.push(subPixelOptimizePoint(ocHighPoint));
                ends.push(subPixelOptimizePoint(lowestPoint));
                ends.push(subPixelOptimizePoint(ocLowPoint));

                let itemModel = data.getItemModel(dataIndex);
                let hasDojiColor = itemModel.get(["itemStyle", "borderColorDoji"]).truthy();
                data.setItemLayout(
                    dataIndex,
                    obj! {
                        sign: getSign(&store, dataIndex, openVal, closeVal, closeDimI, hasDojiColor) as f64,
                        // open point.
                        initBaseline: if openVal > closeVal { ocHighPoint[vDimIdx] } else { ocLowPoint[vDimIdx] },
                        ends: Value::from(ends),
                        brushRect: makeBrushRect(lowestVal, highestVal, axisDimVal)
                    },
                );
            }
        };

        Some(if isLarge {
            StageHandlerProgressExecutor::progress(largeProgress)
        } else {
            StageHandlerProgressExecutor::progress(normalProgress)
        })
    })
    .plan(createRenderPlanner())
}

/// Get the sign of a single data.
///
/// @returns 0 for doji with hasDojiColor: true,
///          1 for positive,
///          -1 for negative.
fn getSign(
    store: &crate::data::DataStore, dataIndex: usize, openVal: f64, closeVal: f64, closeDimI: usize, hasDojiColor: bool,
) -> i32 {
    if openVal > closeVal {
        -1
    } else if openVal < closeVal {
        1
    } else if hasDojiColor {
        // When doji color is set, use it instead of color/color0.
        0
    } else if dataIndex > 0 {
        // If close === open, compare with close of last record
        if store.get(closeDimI, dataIndex - 1) <= closeVal {
            1
        } else {
            -1
        }
    } else {
        // No record of previous, set to be positive
        1
    }
}

fn calculateCandleWidth(seriesModel: &SeriesModel, _data: &SeriesData) -> f64 {
    let Some(baseAxis) = seriesModel.getBaseAxis() else { return f64::NAN };

    let axisStatKey = makeAxisStatKey(SERIES_TYPE_CANDLESTICK);
    let opt = CalculateBandWidthOpt { fromStat: Some(FromStat::Key(&axisStatKey)), min: Some(1.0) };
    let bandWidth = calcBandWidth(&baseAxis, opt).w;

    let barMaxWidth = parsePercent(&seriesModel.get("barMaxWidth").or(bandWidth), bandWidth, 0.0);
    let barMinWidth = parsePercent(&seriesModel.get("barMinWidth").or(1.0), bandWidth, 0.0);
    let barWidth = seriesModel.get("barWidth");

    if !barWidth.is_nullish() {
        parsePercent(&barWidth, bandWidth, 0.0)
    } else {
        // Put max outer to ensure bar visible in spite of overlap.
        mathMax(mathMin(bandWidth / 2.0, barMaxWidth), barMinWidth)
    }
}

pub fn registerCandlestickAxisHandlers() {
    thread_local!(static isRegistered: Cell<bool> = const { Cell::new(false) });
    if isRegistered.replace(true) {
        return;
    }
    let axisStatKey = makeAxisStatKey(SERIES_TYPE_CANDLESTICK);
    requireAxisStatistics(AxisStatKeyedClient {
        key: axisStatKey.clone(),
        seriesType: SERIES_TYPE_CANDLESTICK,
        baseAxis: true,
        coordSysType: None,
        getMetrics: createMetricsNonOrdinalLinearPositiveMinGap,
    });
    registerAxisContainShapeHandler(axisStatKey.clone(), createBandWidthBasedAxisContainShapeHandler(axisStatKey));
}
