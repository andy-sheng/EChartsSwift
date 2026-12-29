// Ported from echarts/src/layout/barGrid.ts — keep in sync with upstream

use std::cell::Cell;
use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};

use super::barCommon::{
    getStartValue, requireAxisStatisticsForBaseBar, SERIES_TYPE_BAR, SERIES_TYPE_PICTORIAL_BAR,
};
use crate::chart::helper::axisSnippets::{createBandWidthBasedAxisContainShapeHandler, makeAxisStatKey2};
use crate::chart::helper::createRenderPlanner::createRenderPlanner;
use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt, FromStat};
use crate::coord::axisStatistics::{eachAxisOnKey, eachSeriesOnAxisOnKey};
use crate::coord::cartesian::{Cartesian2D, COORD_SYS_TYPE_CARTESIAN_2D};
use crate::coord::scaleRawExtentInfo::registerAxisContainShapeHandler;
use crate::coord::{downcast, Axis, CoordinateSystem};
use crate::core::{StageHandler, StageHandlerProgressExecutor};
use crate::data::helper::dataStackHelper::isDimensionStacked;
use crate::model::SeriesModel;
use crate::scale::helper::isOrdinalScale;
use crate::util::number::parsePercent;
use crate::util::vendor::float32;

const STACK_PREFIX: &str = "__ec_stack_";

type StackId = Str;

pub fn getSeriesStackId(seriesModel: &SeriesModel) -> StackId {
    match seriesModel.get("stack") {
        stack if stack.truthy() => stack.to_js_string().into(),
        _ => format!("{STACK_PREFIX}{}", seriesModel.seriesIndex()).into(),
    }
}

#[derive(Clone)]
struct BarGridLayoutAxisSeriesInfo {
    barWidth: f64,
    barMaxWidth: f64,
    barMinWidth: f64,
    barGap: Value,
    defaultBarGap: Value,
    barCategoryGap: Value,
    stackId: StackId,
}

/// `options`: an object with
/// `count`, `barWidth`, `barMaxWidth`, `barMinWidth`, `barGap`, `barCategoryGap`.
pub struct BarGridLayoutOption<'a> {
    pub axis: &'a Axis,
    pub options: &'a Value,
}

/// The layout of a bar group (may come from different series but on the same value on the base axis).
/// The bars with the same `StackId` are stacked; otherwise they are placed side by side, following
/// series declaration order.
type BarWidthAndOffsetOnAxis = Vec<(StackId, BarGridLayoutResultItem)>;

#[derive(Debug, Clone, Copy)]
pub struct BarGridLayoutResultItem {
    pub bandWidth: f64,
    /// An offset with respect to `dataToPoint`
    pub offset: f64,
    pub width: f64,
}

impl BarGridLayoutResultItem {
    pub fn offsetCenter(&self) -> f64 {
        self.offset + self.width / 2.0
    }
}

/// Return `None` if not 'category' axis.
///
/// PENDING: The layout on non-'category' axis relies on `bandWidth`, which is calculated
/// based on the `linearPositiveMinGap` of series data. This strategy is somewhat heuristic
/// and will not be public to custom series until required in future. Additionally, more ec
/// options may be introduced for that, because it requires `requireAxisStatistics` to be
/// called on custom series that requires this feature.
pub fn computeBarLayoutForCustomSeries(opt: BarGridLayoutOption) -> Option<Vec<BarGridLayoutResultItem>> {
    if !isOrdinalScale(&opt.axis.scale) {
        return None;
    }

    let bandWidth = calcBandWidth(opt.axis, CalculateBandWidthOpt::default()).w;

    // The sizes are only numbers here. (Others behave like an absent one.)
    let size = |key: &str| opt.options.get(key).as_f64().unwrap_or(f64::NAN);
    let count = opt.options.get("count").to_number();
    let params: Vec<_> = (0..if count > 0.0 { count.ceil() as usize } else { 0 })
        .map(|i| BarGridLayoutAxisSeriesInfo {
            barWidth: size("barWidth"),
            barMaxWidth: size("barMaxWidth"),
            barMinWidth: size("barMinWidth"),
            barGap: opt.options.get("barGap").clone(),
            defaultBarGap: opt.options.get("defaultBarGap").clone(),
            barCategoryGap: opt.options.get("barCategoryGap").clone(),
            stackId: format!("{STACK_PREFIX}{i}").into(),
        })
        .collect();
    Some(calcBarWidthAndOffset(bandWidth, &params).into_iter().map(|(_, item)| item).collect())
}

/// NOTICE: This layout is based on axis pixel extent and scale extent.
///  It may be used on estimation, where axis pixel extent and scale extent
///  are approximately set. But the result should not be cached since the
///  axis pixel extent and scale extent may be changed finally.
fn makeColumnLayoutOnAxisReal(baseAxis: &Axis, axisStatKey: &str) -> BarWidthAndOffsetOnAxis {
    let bandWidth =
        calcBandWidth(baseAxis, CalculateBandWidthOpt { fromStat: Some(FromStat::Key(axisStatKey)), min: Some(1.0) }).w;
    let mut seriesInfoOnAxis = Vec::new();

    eachSeriesOnAxisOnKey(baseAxis, axisStatKey, |seriesModel| {
        let size = |option: Value| parsePercent(&option, bandWidth, 0.0);
        seriesInfoOnAxis.push(BarGridLayoutAxisSeriesInfo {
            barWidth: size(seriesModel.get("barWidth")),
            barMaxWidth: size(seriesModel.get("barMaxWidth")),
            // barMinWidth by default is 0.5 / 1 in cartesian. Because in value axis,
            // the auto-calculated bar width might be less than 0.5 / 1.
            barMinWidth: size(
                seriesModel.get("barMinWidth").or_falsy(if isInLargeMode(seriesModel) { 0.5 } else { 1.0 }),
            ),
            barGap: seriesModel.get("barGap"),
            barCategoryGap: seriesModel.get("barCategoryGap"),
            defaultBarGap: seriesModel.get("defaultBarGap"),
            stackId: getSeriesStackId(seriesModel),
        });
    });

    calcBarWidthAndOffset(bandWidth, &seriesInfoOnAxis)
}

fn isTruthy(value: f64) -> bool {
    value != 0.0 && !value.is_nan()
}

/// CAUTION: When multiple series are laid out on one axis, relevant ec options effect all series.
/// But for historical reason, these options are configured on each series option, which may
/// introduce confliction. The legacy implementation uses some options (e.g., `defaultBarGap`)
/// from the first declared series, and other options (e.g., `barGap`, `barCategoryGap`) from the last declared
/// series. Nevertheless, We remain this design to avoid breaking change.
fn calcBarWidthAndOffset(bandWidth: f64, seriesInfoOnAxis: &[BarGridLayoutAxisSeriesInfo]) -> BarWidthAndOffsetOnAxis {
    #[derive(Default)]
    struct StackInfo {
        stackId: StackId,
        width: f64,
        maxWidth: f64,
        minWidth: f64,
    }

    let mut remainedWidth = bandWidth;
    let mut autoWidthCount = 0.0;
    let mut barCategoryGapOption = Value::Undefined;
    let mut barGapOption = Value::Undefined;
    let mut stacks: Vec<StackInfo> = Vec::new();

    for (idx, seriesInfo) in seriesInfoOnAxis.iter().enumerate() {
        if idx == 0 {
            barGapOption = seriesInfo.defaultBarGap.clone().or_falsy(0.0);
        }
        let stackId = &seriesInfo.stackId;

        let at = stacks.iter().position(|stack| stack.stackId == *stackId).unwrap_or_else(|| {
            autoWidthCount += 1.0;
            stacks.push(StackInfo { stackId: stackId.clone(), ..StackInfo::default() });
            stacks.len() - 1
        });
        let stackItem = &mut stacks[at];

        let mut barWidth = seriesInfo.barWidth;
        if isTruthy(barWidth) && !isTruthy(stackItem.width) {
            // See #6312, do not restrict width.
            stackItem.width = barWidth;
            barWidth = mathMin(remainedWidth, barWidth);
            remainedWidth -= barWidth;
        }

        if isTruthy(seriesInfo.barMaxWidth) {
            stackItem.maxWidth = seriesInfo.barMaxWidth;
        }
        if isTruthy(seriesInfo.barMinWidth) {
            stackItem.minWidth = seriesInfo.barMinWidth;
        }
        if !seriesInfo.barGap.is_nullish() {
            barGapOption = seriesInfo.barGap.clone();
        }
        if !seriesInfo.barCategoryGap.is_nullish() {
            barCategoryGapOption = seriesInfo.barCategoryGap.clone();
        }
    }

    if barCategoryGapOption.is_nullish() {
        // More columns in one group
        // the spaces between group is smaller. Or the column will be too thin.
        barCategoryGapOption = format!("{}%", mathMax(35.0 - stacks.len() as f64 * 4.0, 15.0)).into();
    }

    let barCategoryGapNum = parsePercent(&barCategoryGapOption, bandWidth, 0.0);
    let barGapPercent = parsePercent(&barGapOption, 1.0, 0.0);

    let calcAutoWidth = |remainedWidth: f64, autoWidthCount: f64| {
        let autoWidth = (remainedWidth - barCategoryGapNum) / (autoWidthCount + (autoWidthCount - 1.0) * barGapPercent);
        mathMax(autoWidth, 0.0)
    };
    let mut autoWidth = calcAutoWidth(remainedWidth, autoWidthCount);

    // Find if any auto calculated bar exceeded maxBarWidth
    for column in &mut stacks {
        let maxWidth = column.maxWidth;
        let minWidth = column.minWidth;

        if !isTruthy(column.width) {
            let mut finalWidth = autoWidth;
            if isTruthy(maxWidth) && maxWidth < finalWidth {
                finalWidth = mathMin(maxWidth, remainedWidth);
            }
            // `minWidth` has higher priority. `minWidth` decide that whether the
            // bar is able to be visible. So `minWidth` should not be restricted
            // by `maxWidth` or `remainedWidth` (which is from `bandWidth`). In
            // the extreme cases for `value` axis, bars are allowed to overlap
            // with each other if `minWidth` specified.
            if isTruthy(minWidth) && minWidth > finalWidth {
                finalWidth = minWidth;
            }
            if finalWidth != autoWidth {
                column.width = finalWidth;
                remainedWidth -= finalWidth + barGapPercent * finalWidth;
                autoWidthCount -= 1.0;
            }
        } else {
            // `barMinWidth/barMaxWidth` has higher priority than `barWidth`, as
            // CSS does. Because barWidth can be a percent value, where
            // `barMaxWidth` can be used to restrict the final width.
            let mut finalWidth = column.width;
            if isTruthy(maxWidth) {
                finalWidth = mathMin(finalWidth, maxWidth);
            }
            // `minWidth` has higher priority, as described above
            if isTruthy(minWidth) {
                finalWidth = mathMax(finalWidth, minWidth);
            }
            column.width = finalWidth;
            remainedWidth -= finalWidth + barGapPercent * finalWidth;
            autoWidthCount -= 1.0;
        }
    }

    // Recalculate width again
    autoWidth = calcAutoWidth(remainedWidth, autoWidthCount);

    let mut widthSum = 0.0;
    for column in &mut stacks {
        if !isTruthy(column.width) {
            column.width = autoWidth;
        }
        widthSum += column.width * (1.0 + barGapPercent);
    }
    if let Some(lastColumn) = stacks.last() {
        widthSum -= lastColumn.width * barGapPercent;
    }

    let mut offset = -widthSum / 2.0;
    let result = stacks.into_iter().map(|column| {
        let item = BarGridLayoutResultItem { bandWidth, offset, width: column.width };
        offset += column.width * (1.0 + barGapPercent);
        (column.stackId, item)
    });
    result.collect()
}

pub fn createCrossSeriesLayoutHandler(seriesType: &'static str) -> StageHandler {
    StageHandler::overall(move |ecModel, _, _| {
        let axisStatKey = makeAxisStatKey2(seriesType, COORD_SYS_TYPE_CARTESIAN_2D);
        eachAxisOnKey(ecModel, &axisStatKey, |axis| {
            let columnMap = makeColumnLayoutOnAxisReal(axis, &axisStatKey);

            eachSeriesOnAxisOnKey(axis, &axisStatKey, |seriesModel| {
                let stackId = getSeriesStackId(seriesModel);
                let Some((_, columnLayoutInfo)) = columnMap.iter().find(|(id, _)| *id == stackId) else { return };
                let data = seriesModel.getData();
                data.setLayout("bandWidth", columnLayoutInfo.bandWidth);
                data.setLayout("offset", columnLayoutInfo.offset);
                data.setLayout("size", columnLayoutInfo.width);
            });
        });
    })
}

/// TODO: Do not support stack in large mode yet.
pub fn createProgressiveLayout(seriesType: &'static str) -> StageHandler {
    StageHandler::series(Some(seriesType), |seriesModel, _, _, _| {
        let cartesian = seriesModel.coordinateSystem().and_then(downcast::<Cartesian2D>)?;

        let data = seriesModel.getData();

        let baseAxis = cartesian.getBaseAxis()?;
        let valueAxis = cartesian.getOtherAxis(&baseAxis)?;
        let dimensionIndex = |dim: Option<&Str>| dim.and_then(|dim| data.getDimensionIndex(dim));
        let valueDim = data.mapDimension(&valueAxis.dim);
        let valueDimIdx = dimensionIndex(valueDim.as_ref());
        let baseDimIdx = dimensionIndex(data.mapDimension(&baseAxis.dim).as_ref());
        let drawBackground = seriesModel.getShallowIgnoreParent("showBackground", true).truthy();
        let stackResultDim = data.getCalculationInfo().stackResultDimension.clone();
        let stacked = valueDim.is_some_and(|valueDim| isDimensionStacked(&data, &valueDim))
            && data.getCalculationInfo().stackedOnSeries.is_some();
        let isValueAxisH = valueAxis.isHorizontal();

        let valueAxisStart = valueAxis.toGlobalCoord(valueAxis.dataToCoord(getStartValue(&valueAxis), false));

        let isLarge = isInLargeMode(seriesModel);
        let barMinHeight = seriesModel.get("barMinHeight").or_falsy(0.0).to_number();

        let stackedDimIdx = dimensionIndex(stackResultDim.as_ref());

        // Layout info.
        let columnWidth = data.getLayout("size").to_number();
        let columnOffset = data.getLayout("offset").to_number();

        Some(StageHandlerProgressExecutor::progress(move |params, data| {
            let store = data.getStore();
            let count = params.count;
            let mut largePoints = Vec::with_capacity(if isLarge { count * 3 } else { 0 });
            let mut largeBackgroundPoints = Vec::with_capacity(if isLarge && drawBackground { count * 3 } else { 0 });
            let mut largeDataIndices = vec![0.0; if isLarge { count } else { 0 }];
            let coordLayout = cartesian.grid().map(|grid| grid.getRect()).unwrap_or_default();
            let bgSize = if isValueAxisH { coordLayout.width } else { coordLayout.height };

            let get = |dimIdx: Option<usize>, dataIndex| dimIdx.map_or(f64::NAN, |dimIdx| store.get(dimIdx, dataIndex));

            while let Some(dataIndex) = params.next() {
                let value = get(if stacked { stackedDimIdx } else { valueDimIdx }, dataIndex);
                let baseValue = get(baseDimIdx, dataIndex);
                let mut baseCoord = valueAxisStart;

                let x;
                let y;
                let mut width;
                let mut height;

                if isValueAxisH {
                    let coord = cartesian.pointOf(value, baseValue, false);
                    if stacked {
                        // Because of the barMinHeight, we can not use the value in
                        // stackResultDimension directly.
                        let stackStartValue = value - get(valueDimIdx, dataIndex);
                        baseCoord = cartesian.pointOf(stackStartValue, baseValue, false)[0];
                    }
                    x = baseCoord;
                    y = coord[1] + columnOffset;
                    width = coord[0] - baseCoord;
                    height = columnWidth;

                    if width.abs() < barMinHeight {
                        width = if width < 0.0 { -barMinHeight } else { barMinHeight };
                    }
                } else {
                    let coord = cartesian.pointOf(baseValue, value, false);
                    if stacked {
                        let stackStartValue = value - get(valueDimIdx, dataIndex);
                        baseCoord = cartesian.pointOf(baseValue, stackStartValue, false)[1];
                    }
                    x = coord[0] + columnOffset;
                    y = baseCoord;
                    width = columnWidth;
                    height = coord[1] - baseCoord;

                    if height.abs() < barMinHeight {
                        // Include zero to has a positive bar
                        height = if height <= 0.0 { -barMinHeight } else { barMinHeight };
                    }
                }

                if !isLarge {
                    data.setItemLayout(dataIndex, obj! { x: x, y: y, width: width, height: height });
                } else {
                    largePoints.extend([x, y, if isValueAxisH { width } else { height }].map(float32));

                    if drawBackground {
                        let bg = [if isValueAxisH { coordLayout.x } else { x }, if isValueAxisH { y } else { coordLayout.y }, bgSize];
                        largeBackgroundPoints.extend(bg.map(float32));
                    }

                    // (What is beyond the end of a typed array is lost, so only the first step has the right indices.)
                    if let Some(index) = largeDataIndices.get_mut(dataIndex) {
                        *index = dataIndex as f64;
                    }
                }
            }

            if isLarge {
                data.setLayout("largePoints", Value::Native(Rc::new(largePoints)));
                data.setLayout("largeDataIndices", Value::Native(Rc::new(largeDataIndices)));
                let background = if drawBackground { Value::Native(Rc::new(largeBackgroundPoints)) } else { Value::Undefined };
                data.setLayout("largeBackgroundPoints", background);
                data.setLayout("valueAxisHorizontal", isValueAxisH);
            }
        }))
    })
    .plan(createRenderPlanner())
}

fn isInLargeMode(seriesModel: &SeriesModel) -> bool {
    seriesModel.series.pipelineContext.get().large
}

thread_local! {
    static isRegistered: Cell<bool> = const { Cell::new(false) };
}

pub fn registerBarGridAxisHandlers() {
    if isRegistered.replace(true) {
        return;
    }

    for seriesType in [SERIES_TYPE_BAR, SERIES_TYPE_PICTORIAL_BAR] {
        let axisStatKey = makeAxisStatKey2(seriesType, COORD_SYS_TYPE_CARTESIAN_2D);
        requireAxisStatisticsForBaseBar(axisStatKey.clone(), seriesType, COORD_SYS_TYPE_CARTESIAN_2D);
        // See also #6728, #4862, `test/bar-overflow-time-plot.html` `test/bar-overflow-plot2.html`
        // NOTE:
        //  Series shapes may overflow `bandWidth` when ec option is set like:
        //    - `barWidth` > 100%.
        //    - `barWidth` is set as absolute pixel values and `dataZoom` is used, since `bandWidth` is
        //      calculated on data space rather than pixel space.
        //  We originally used `calcShapeOverflowSupplement` to cover this case, but it still can not
        //  resolve pixel `barWidth` case perfectly. A thorough solution may introduce considerable complex,
        //  but may not necessary, since users can avoid it by proper ec option settings.
        //  Therefore, we use simply `createBandWidthBasedAxisContainShapeHandler` to calculate "containShape"
        //  only based on `bandWidth`.
        registerAxisContainShapeHandler(axisStatKey.clone(), createBandWidthBasedAxisContainShapeHandler(axisStatKey));
    }
}
