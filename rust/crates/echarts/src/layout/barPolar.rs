// Ported from echarts/src/layout/barPolar.ts — keep in sync with upstream

use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};

use super::barCommon::{getStartValue, requireAxisStatisticsForBaseBar, SERIES_TYPE_BAR};
use super::barGrid::getSeriesStackId;
use crate::chart::helper::axisSnippets::{createBandWidthBasedAxisContainShapeHandler, makeAxisStatKey2};
use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt, FromStat};
use crate::coord::axisStatistics::{eachAxisOnKey, eachSeriesOnAxisOnKey};
use crate::coord::polar::{Polar, COORD_SYS_TYPE_POLAR};
use crate::coord::scaleRawExtentInfo::registerAxisContainShapeHandler;
use crate::coord::{downcast, Axis, CoordinateSystem};
use crate::core::StageHandler;
use crate::data::helper::dataStackHelper::isDimensionStacked;
use crate::model::SeriesModel;
use crate::util::model::{createSimpleOverallStageHandler, sortForIn};
use crate::util::number::parsePercent;

struct StackInfo {
    width: f64,
    maxWidth: f64,
}

#[derive(Clone, Copy)]
struct BarWidthAndOffset {
    width: f64,
    offset: f64,
}

type StackId = Str;

type BarWidthAndOffsetOnAxis = Vec<(StackId, BarWidthAndOffset)>;

/// The coords of the last bar, by the stack, the value on the base axis (its bits) and whether they are positive
type LastStackCoords = HashMap<(StackId, u64, bool), f64>;

pub fn barLayoutPolarStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_BAR, |ecModel, _, _| {
        // upstream: `barLayoutPolar`
        let axisStatKey = makeAxisStatKey2(SERIES_TYPE_BAR, COORD_SYS_TYPE_POLAR);

        eachAxisOnKey(ecModel, &axisStatKey, |axis| {
            let barWidthAndOffset = calcRadialBar(axis, SERIES_TYPE_BAR);

            let mut lastStackCoords = LastStackCoords::new();
            eachSeriesOnAxisOnKey(axis, &axisStatKey, |seriesModel| {
                layoutPerAxisPerSeries(axis, seriesModel, &barWidthAndOffset, &mut lastStackCoords);
            });
        });
    })
}

fn layoutPerAxisPerSeries(
    baseAxis: &Rc<Axis>, seriesModel: &Rc<SeriesModel>, barWidthAndOffset: &BarWidthAndOffsetOnAxis,
    lastStackCoords: &mut LastStackCoords,
) {
    let data = seriesModel.getData();
    let stackId = getSeriesStackId(seriesModel);
    let Some((_, columnLayoutInfo)) = barWidthAndOffset.iter().find(|(id, _)| *id == stackId) else { return };
    let columnOffset = columnLayoutInfo.offset;
    let columnWidth = columnLayoutInfo.width;
    let Some(polar) = seriesModel.coordinateSystem().and_then(downcast::<Polar>) else { return };
    let Some(valueAxis) = polar.getOtherAxis(baseAxis) else { return };

    let cx = polar.cx.get();
    let cy = polar.cy.get();

    let barMinHeight = seriesModel.get("barMinHeight").or_falsy(0.0).to_number();
    let barMinAngle = seriesModel.get("barMinAngle").or_falsy(0.0).to_number();

    let (Some(valueDim), Some(baseDim)) = (data.mapDimension(&valueAxis.dim), data.mapDimension(&baseAxis.dim)) else {
        return;
    };
    let stacked = isDimensionStacked(&data, &valueDim);
    let clampLayout = baseAxis.dim != "radius" || !seriesModel.getIgnoreParent("roundCap").truthy();

    let valueAxisStart = valueAxis.dataToCoord(getStartValue(&valueAxis), false);

    for idx in 0..data.count() {
        let value = data.get(&valueDim, idx);
        let baseValue = data.get(&baseDim, idx);

        let lastStackKey = (stackId.clone(), baseValue.to_bits(), value >= 0.0);

        // Because of the barMinHeight, we can not use the value in
        // stackResultDimension directly.
        // FIXME: follow the same logic in `barGrid.ts`:
        //  Use stackResultDimension, and lastStackCoords is not needed.
        // Should also consider #4243
        let baseCoord =
            if stacked { *lastStackCoords.entry(lastStackKey.clone()).or_insert(valueAxisStart) } else { valueAxisStart };

        let r0;
        let r;
        let startAngle;
        let endAngle;

        if valueAxis.dim == "radius" {
            // radial sector
            let mut radiusSpan = valueAxis.dataToCoord(value, false) - valueAxisStart;
            let angle = baseAxis.dataToCoord(baseValue, false);

            if radiusSpan.abs() < barMinHeight {
                radiusSpan = (if radiusSpan < 0.0 { -1.0 } else { 1.0 }) * barMinHeight;
            }

            r0 = baseCoord;
            r = baseCoord + radiusSpan;
            startAngle = angle - columnOffset;
            endAngle = startAngle - columnWidth;

            if stacked {
                lastStackCoords.insert(lastStackKey, r);
            }
        } else {
            // tangential sector
            let mut angleSpan = valueAxis.dataToCoord(value, clampLayout) - valueAxisStart;
            let radius = baseAxis.dataToCoord(baseValue, false);

            if angleSpan.abs() < barMinAngle {
                angleSpan = (if angleSpan < 0.0 { -1.0 } else { 1.0 }) * barMinAngle;
            }

            r0 = radius + columnOffset;
            r = r0 + columnWidth;
            startAngle = baseCoord;
            endAngle = baseCoord + angleSpan;

            // if the previous stack is at the end of the ring,
            // add a round to differentiate it from origin
            // let extent = angleAxis.getExtent();
            // let stackCoord = angle;
            // if (stackCoord === extent[0] && value > 0) {
            //     stackCoord = extent[1];
            // }
            // else if (stackCoord === extent[1] && value < 0) {
            //     stackCoord = extent[0];
            // }
            if stacked {
                lastStackCoords.insert(lastStackKey, endAngle);
            }
        }

        data.setItemLayout(
            idx,
            obj! {
                cx: cx,
                cy: cy,
                r0: r0,
                r: r,
                // Consider that positive angle is anti-clockwise,
                // while positive radian of sector is clockwise
                startAngle: -startAngle * PI / 180.0,
                endAngle: -endAngle * PI / 180.0,

                // Keep the same logic with bar in catesion: use end value to
                // control direction. Notice that if clockwise is true (by
                // default), the sector will always draw clockwisely, no matter
                // whether endAngle is greater or less than startAngle.
                clockwise: startAngle >= endAngle
            },
        );
    }
}

/// Calculate bar width and offset for radial bar charts
fn calcRadialBar(axis: &Axis, seriesType: &str) -> BarWidthAndOffsetOnAxis {
    let axisStatKey = makeAxisStatKey2(seriesType, COORD_SYS_TYPE_POLAR);

    let bandWidth =
        calcBandWidth(axis, CalculateBandWidthOpt { fromStat: Some(FromStat::Key(&axisStatKey)), min: Some(1.0) }).w;

    let mut remainedWidth = bandWidth;
    let mut autoWidthCount = 0.0;
    let mut categoryGapOption: Value = "20%".into();
    let mut gapOption: Value = "30%".into();
    let mut stacks: Vec<(StackId, StackInfo)> = Vec::new();
    let isTruthy = |value: f64| value != 0.0 && !value.is_nan();

    eachSeriesOnAxisOnKey(axis, &axisStatKey, |seriesModel| {
        let stackId = getSeriesStackId(seriesModel);

        let index = stacks.iter().position(|(id, _)| *id == stackId).unwrap_or_else(|| {
            autoWidthCount += 1.0;
            stacks.push((stackId, StackInfo { width: 0.0, maxWidth: 0.0 }));
            stacks.len() - 1
        });
        let stack = &mut stacks[index].1;

        let mut barWidth = parsePercent(&seriesModel.get("barWidth"), bandWidth, 0.0);
        let barMaxWidth = parsePercent(&seriesModel.get("barMaxWidth"), bandWidth, 0.0);
        let barGapOption = seriesModel.get("barGap");
        let barCategoryGapOption = seriesModel.get("barCategoryGap");

        if isTruthy(barWidth) && !isTruthy(stack.width) {
            barWidth = mathMin(remainedWidth, barWidth);
            stack.width = barWidth;
            remainedWidth -= barWidth;
        }

        if isTruthy(barMaxWidth) {
            stack.maxWidth = barMaxWidth;
        }
        // For historical design, use the last series declared that.
        if !barGapOption.is_nullish() {
            gapOption = barGapOption;
        }
        if !barCategoryGapOption.is_nullish() {
            categoryGapOption = barCategoryGapOption;
        }
    });

    sortForIn(&mut stacks, |(stackId, _)| stackId);

    let categoryGap = parsePercent(&categoryGapOption, bandWidth, 0.0);
    let barGapPercent = parsePercent(&gapOption, 1.0, 0.0);

    let mut autoWidth = (remainedWidth - categoryGap) / (autoWidthCount + (autoWidthCount - 1.0) * barGapPercent);
    autoWidth = mathMax(autoWidth, 0.0);

    // Find if any auto calculated bar exceeded maxBarWidth
    for (_, column) in &mut stacks {
        let mut maxWidth = column.maxWidth;
        if isTruthy(maxWidth) && maxWidth < autoWidth {
            maxWidth = mathMin(maxWidth, remainedWidth);
            if isTruthy(column.width) {
                maxWidth = mathMin(maxWidth, column.width);
            }
            remainedWidth -= maxWidth;
            column.width = maxWidth;
            autoWidthCount -= 1.0;
        }
    }

    // Recalculate width again
    autoWidth = (remainedWidth - categoryGap) / (autoWidthCount + (autoWidthCount - 1.0) * barGapPercent);
    autoWidth = mathMax(autoWidth, 0.0);

    let mut widthSum = 0.0;
    for (_, column) in &mut stacks {
        if !isTruthy(column.width) {
            column.width = autoWidth;
        }
        widthSum += column.width * (1.0 + barGapPercent);
    }
    if let Some((_, lastColumn)) = stacks.last() {
        widthSum -= lastColumn.width * barGapPercent;
    }

    let mut offset = -widthSum / 2.0;
    stacks
        .into_iter()
        .map(|(stackId, column)| {
            let result = BarWidthAndOffset { offset, width: column.width };

            offset += column.width * (1.0 + barGapPercent);
            (stackId, result)
        })
        .collect()
}

/// @param seriesType Currently only 'bar' is supported.
pub fn registerBarPolarAxisHandlers(seriesType: &'static str) {
    // (upstream: `callOnlyOnce`. `extension::install` does that here.)
    let axisStatKey = makeAxisStatKey2(seriesType, COORD_SYS_TYPE_POLAR);
    requireAxisStatisticsForBaseBar(axisStatKey.clone(), seriesType, COORD_SYS_TYPE_POLAR);
    registerAxisContainShapeHandler(axisStatKey.clone(), createBandWidthBasedAxisContainShapeHandler(axisStatKey));
}
