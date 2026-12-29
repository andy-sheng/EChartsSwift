// Ported from echarts/src/coord/axisTickLabelBuilder.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{Str, Value};
use zrender::contain::text as textContain;

use super::axisHelper::{getOptionCategoryInterval, makeLabelFormatter};
use super::Axis;
use crate::model::Model;
use crate::scale::helper::ordinalScaleCreateTicks;
use crate::scale::{Scale, ScaleGetTicksOpt, ScaleTick};

#[derive(Debug, Clone)]
pub struct AxisLabelInfoDetermined {
    pub formattedLabel: Str,
    pub rawLabel: Str,
    pub tick: ScaleTick,
}

type AxisCache<TVal> = RefCell<Vec<(Value, TVal)>>;

/// (Upstream also keeps `labelCategoryInterval`, which is not used.)
type AxisCategoryLabelsCreated = Rc<Vec<AxisLabelInfoDetermined>>;

/// upstream: `AxisModelInnerStore`
#[derive(Default)]
struct AxisModelInnerStore {
    last: Cell<Option<LastAutoInterval>>,
}

#[derive(Clone, Copy)]
struct LastAutoInterval {
    lastAutoInterval: f64,
    lastTickCount: f64,
    axisExtent: [f64; 2],
}

/// Large category data calculation is performance sensitive, and ticks and label probably will
/// be fetched multiple times (e.g. shared by splitLine and axisTick). So we cache the result.
/// axis is created each time during a ec process, so we do not need to clear cache.
#[derive(Default)]
pub(super) struct AxisInnerStore {
    axisTick: AxisCache<Rc<Vec<ScaleTick>>>,
    axisLabel: AxisCache<AxisCategoryLabelsCreated>,
    autoInterval: Cell<Option<f64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisTickLabelComputingKind {
    Estimate,
    Determine,
}

pub struct AxisLabelsComputingContext {
    // PENDING: ugly impl, refactor for better code structure?
    //
    // - If `noPxChangeTryDetermine` is not empty, it indicates that the result is not reusable
    //  when axis pixel extent or axis origin point changed.
    //  Generally the result is reusable if the result values are calculated with no dependency
    //  on pixel info, such as `axis.dataToCoord` or `axis.extent`.
    // - If ensuring no px changed, calling `noPxChangeTryDetermine` to attempt to convert the
    //  "estimate" result to "determine" result.
    //  If return any falsy, cannot make that conversion and need recompute.
    pub noPxChangeTryDetermine: RefCell<Vec<Box<dyn Fn() -> bool>>>,
    pub kind: AxisTickLabelComputingKind,
}

impl AxisLabelsComputingContext {
    /// upstream: `createAxisLabelsComputingContext`
    pub fn new(kind: AxisTickLabelComputingKind) -> AxisLabelsComputingContext {
        AxisLabelsComputingContext { noPxChangeTryDetermine: RefCell::default(), kind }
    }

    /// `determine` gets the axis. The context does not keep it alive, as the axis may own the context.
    fn onNoPxChange(&self, axis: &Rc<Axis>, determine: impl Fn(&Axis) -> bool + 'static) {
        let axis = Rc::downgrade(axis);
        let determine = move || axis.upgrade().is_some_and(|axis| determine(&axis));
        self.noPxChangeTryDetermine.borrow_mut().push(Box::new(determine));
    }
}

/// `customValues` of a model
fn customValues(model: &Model) -> Option<Value> {
    Some(model.get("customValues")).filter(Value::truthy)
}

/// CAUTION: Do not modify the result.
pub(super) fn createAxisLabels(axis: &Rc<Axis>, ctx: &AxisLabelsComputingContext) -> Rc<Vec<AxisLabelInfoDetermined>> {
    if let Some(custom) = customValues(&axis.getLabelModel()) {
        return makeLabels(axis, parseTickLabelCustomValues(&custom, &axis.scale));
    }
    // Only ordinal scale support tick interval
    if axis.type_ == "category" { makeCategoryLabels(axis, ctx) } else { makeRealNumberLabels(axis) }
}

/// CAUTION: Do not modify the result.
///
/// @param tickModel For example, can be axisTick, splitLine, splitArea.
/// @param opt only `breakTicks` and `pruneByBreak`
pub(super) fn createAxisTicks(axis: &Rc<Axis>, tickModel: &Model, opt: ScaleGetTicksOpt) -> Rc<Vec<ScaleTick>> {
    if let Some(custom) = customValues(&axis.getTickModel()) {
        return Rc::new(parseTickLabelCustomValues(&custom, &axis.scale));
    }
    // Only ordinal scale support tick interval
    if axis.type_ == "category" {
        makeCategoryTicks(axis, tickModel)
    } else {
        Rc::new(axis.scale.getTicks(opt))
    }
}

fn parseTickLabelCustomValues(customValues: &Value, scale: &Scale) -> Vec<ScaleTick> {
    let extent = scale.getExtent();
    // (`zrUtil.each` also visits the characters of a string and the members of an object.)
    let values: Vec<Value> = match customValues {
        Value::Str(text) => text.chars().map(|char| char.to_string().into()).collect(),
        Value::Object(members) => members.iter().map(|(_, val)| val.clone()).collect(),
        _ => customValues.as_array().unwrap_or_default().to_vec(),
    };
    let values = values.iter().map(|val| scale.parse(val));
    let mut tickNumbers: Vec<f64> = values.filter(|val| *val >= extent[0] && *val <= extent[1]).collect();
    tickNumbers.sort_by(f64::total_cmp);
    tickNumbers.dedup();
    tickNumbers.into_iter().map(ScaleTick::new).collect()
}

fn makeCategoryLabels(axis: &Rc<Axis>, ctx: &AxisLabelsComputingContext) -> Rc<Vec<AxisLabelInfoDetermined>> {
    let labelModel = axis.getLabelModel();
    let result = makeCategoryLabelsActually(axis, &labelModel, ctx);

    if !labelModel.get("show").truthy() || axis.scale.isBlank() { Rc::default() } else { result }
}

fn makeCategoryLabelsActually(
    axis: &Rc<Axis>,
    labelModel: &Model,
    ctx: &AxisLabelsComputingContext,
) -> AxisCategoryLabelsCreated {
    let optionLabelInterval = getOptionCategoryInterval(labelModel);
    let isEstimate = ctx.kind == AxisTickLabelComputingKind::Estimate;

    // In AxisTickLabelComputingKind.estimate, the result likely varies during a single
    // pass of ec main process,due to the change of axisExtent, and will not be shared with
    // splitLine. Therefore no cache is used.
    if !isEstimate {
        // PENDING: check necessary?
        if let Some(result) = axisCacheGet(&axis.tickLabelCache.axisLabel, &optionLabelInterval) {
            return result;
        }
    }

    let labels = if optionLabelInterval.is("auto") {
        makeLabelsByCategoryInterval(axis, &makeAutoCategoryInterval(axis, ctx).into())
    } else {
        makeLabelsByCategoryInterval(axis, &optionLabelInterval)
    };

    let result = Rc::new(labels);
    if !isEstimate {
        axisCacheSet(&axis.tickLabelCache.axisLabel, optionLabelInterval, result.clone());
    } else {
        let result = result.clone();
        ctx.onNoPxChange(axis, move |axis| {
            axisCacheSet(&axis.tickLabelCache.axisLabel, optionLabelInterval.clone(), result.clone());
            true
        });
    }
    result
}

fn makeCategoryTicks(axis: &Rc<Axis>, tickModel: &Model) -> Rc<Vec<ScaleTick>> {
    let optionTickInterval = getOptionCategoryInterval(tickModel);
    if let Some(result) = axisCacheGet(&axis.tickLabelCache.axisTick, &optionTickInterval) {
        return result;
    }

    // (Upstream wants to return no ticks here if `tickModel` is not shown or the scale is blank, "Optimize for the
    // case that large category data and no label displayed", but then overwrites that result.)

    let ticks = if optionTickInterval.is("auto") {
        // Always use label interval by default despite label show. Consider this
        // scenario, Use multiple grid with the xAxis sync, and only one xAxis shows
        // labels. `splitLine` and `axisTick` should be consistent in this case.
        let ctx = AxisLabelsComputingContext::new(AxisTickLabelComputingKind::Determine);
        let labelsResult = makeCategoryLabelsActually(axis, &axis.getLabelModel(), &ctx);
        labelsResult.iter().map(|labelItem| labelItem.tick.clone()).collect()
    } else {
        makeTicksByCategoryInterval(axis, &optionTickInterval)
    };
    let ticks = Rc::new(ticks);

    // Cache to avoid calling interval function repeatedly.
    axisCacheSet(&axis.tickLabelCache.axisTick, optionTickInterval, ticks.clone());
    ticks
}

fn makeRealNumberLabels(axis: &Axis) -> Rc<Vec<AxisLabelInfoDetermined>> {
    makeLabels(axis, axis.scale.getTicks(ScaleGetTicksOpt::default()))
}

fn makeLabels(axis: &Axis, ticks: Vec<ScaleTick>) -> Rc<Vec<AxisLabelInfoDetermined>> {
    let labelFormatter = makeLabelFormatter(axis);
    let makeLabel = |(idx, tick): (usize, ScaleTick)| AxisLabelInfoDetermined {
        formattedLabel: labelFormatter(&tick, idx),
        rawLabel: axis.scale.getLabel(&tick),
        tick,
    };
    Rc::new(ticks.into_iter().enumerate().map(makeLabel).collect())
}

/// PENDING: refactor to JS Map? Because key can be a function or more complicated object, and
/// cache size always is small, and currently no JS Map object key polyfill, we use a simple
/// array cache instead of plain object hash.
fn axisCacheGet<TVal: Clone>(cache: &AxisCache<TVal>, key: &Value) -> Option<TVal> {
    cache.borrow().iter().find(|(known, _)| known.strict_eq(key)).map(|(_, value)| value.clone())
}

fn axisCacheSet<TVal>(cache: &AxisCache<TVal>, key: Value, value: TVal) {
    cache.borrow_mut().push((key, value));
}

fn makeAutoCategoryInterval(axis: &Rc<Axis>, ctx: &AxisLabelsComputingContext) -> f64 {
    let autoInterval = &axis.tickLabelCache.autoInterval;
    if ctx.kind == AxisTickLabelComputingKind::Estimate {
        // Currently axisTick is not involved in estimate kind, and the result likely varies during a
        // single pass of ec main process, due to the change of axisExtent. Therefore no cache is used.
        let result = axis.calculateCategoryInterval(ctx);
        ctx.onNoPxChange(axis, move |axis| {
            axis.tickLabelCache.autoInterval.set(Some(result));
            true
        });
        return result;
    }
    // Both tick and label uses this result, cacah it to avoid recompute.
    autoInterval.get().unwrap_or_else(|| {
        let result = axis.calculateCategoryInterval(ctx);
        autoInterval.set(Some(result));
        result
    })
}

/// Calculate interval for category axis ticks and labels.
/// Use a strategy to try to avoid overlapping.
/// To get precise result, at least one of `getRotate` and `isHorizontal`
/// should be implemented in axis.
pub(super) fn calculateCategoryInterval(axis: &Rc<Axis>, ctx: &AxisLabelsComputingContext) -> f64 {
    let Some(ordinalScale) = axis.scale.ordinal() else { return 0.0 };

    // upstream: `fetchAutoCategoryIntervalCalculationParams`
    let labelModel = axis.getLabelModel();
    let axisRotate = axis.getRotate();
    let labelRotate = labelModel.get("rotate").or_falsy(0.0).to_number();
    let font = labelModel.getFont();

    let labelFormatter = makeLabelFormatter(axis);
    let rotation = (axisRotate - labelRotate) / 180.0 * PI;

    let ordinalExtent = axis.scale.getExtent();
    // Providing this method is for optimization:
    // avoid generating a long array by `getTicks`
    // in large category data case.
    let tickCount = ordinalScale.count();

    if ordinalExtent[1] - ordinalExtent[0] < 1.0 {
        return 0.0;
    }

    let mut step = 1.0;
    // Simple optimization. Arbitrary value.
    let maxCount = 40.0;
    if tickCount > maxCount {
        step = (tickCount / maxCount).floor().max(1.0);
    }
    let mut tickValue = ordinalExtent[0];
    let unitSpan = axis.dataToCoord(tickValue + 1.0, false) - axis.dataToCoord(tickValue, false);
    let unitW = (unitSpan * rotation.cos()).abs();
    let unitH = (unitSpan * rotation.sin()).abs();

    let mut maxW: f64 = 0.0;
    let mut maxH: f64 = 0.0;

    // Caution: Performance sensitive for large category data.
    // Consider dataZoom, we should make appropriate step to avoid O(n) loop.
    while tickValue <= ordinalExtent[1] {
        // Not precise, do not consider align and vertical align
        // and each distance from axis line yet.
        let label = labelFormatter(&ScaleTick::new(tickValue), 0);
        let rect = textContain::getBoundingRect(&label, &font, Some("center"), Some("top"));
        // Magic number
        let width = rect.width * 1.3;
        let height = rect.height * 1.3;

        // Min size, void long loop.
        maxW = maxW.max(width).max(7.0);
        maxH = maxH.max(height).max(7.0);
        tickValue += step;
    }

    // 0/0 is NaN, 1/0 is Infinity.
    let orInfinity = |d: f64| if d.is_nan() { f64::INFINITY } else { d };
    let dw = orInfinity(maxW / unitW);
    let dh = orInfinity(maxH / unitH);
    let interval = dw.min(dh).floor().max(0.0);

    if ctx.kind == AxisTickLabelComputingKind::Estimate {
        // In estimate kind, the inteval likely varies, thus do not erase the cache.
        ctx.onNoPxChange(axis, move |axis| calculateCategoryIntervalDealCache(axis, interval, tickCount).is_none());
        return interval;
    }

    calculateCategoryIntervalDealCache(axis, interval, tickCount).unwrap_or(interval)
}

// Return the lastInterval if need to use it, otherwise return NullUndefined and save cache.
fn calculateCategoryIntervalDealCache(axis: &Axis, interval: f64, tickCount: f64) -> Option<f64> {
    let cache = axis.model().inner::<AxisModelInnerStore>();
    let axisExtent = axis.getExtent();
    // Use cache to keep interval stable while moving zoom window,
    // otherwise the calculated interval might jitter when the zoom
    // window size is close to the interval-changing size.
    // For example, if all of the axis labels are `a, b, c, d, e, f, g`.
    // The jitter will cause that sometimes the displayed labels are
    // `a, d, g` (interval: 2) sometimes `a, c, e`(interval: 1).
    let reusable = cache.last.get().filter(|last| {
        (last.lastAutoInterval - interval).abs() <= 1.0
            && (last.lastTickCount - tickCount).abs() <= 1.0
            // Always choose the bigger one, otherwise the critical
            // point is not the same when zooming in or zooming out.
            && last.lastAutoInterval > interval
            // If the axis change is caused by chart resize, the cache should not
            // be used. Otherwise some hidden labels might not be shown again.
            && last.axisExtent == axisExtent
    });
    if reusable.is_none() {
        // Only update cache if cache not used, otherwise the
        // changing of interval is too insensitive.
        cache.last.set(Some(LastAutoInterval { lastAutoInterval: interval, lastTickCount: tickCount, axisExtent }));
    }
    reusable.map(|last| last.lastAutoInterval)
}

fn makeLabelsByCategoryInterval(axis: &Axis, categoryInterval: &Value) -> Vec<AxisLabelInfoDetermined> {
    let labelFormatter = makeLabelFormatter(axis);
    let ticks = makeTicksByCategoryInterval(axis, categoryInterval).into_iter();
    let makeLabel = |tick: ScaleTick| AxisLabelInfoDetermined {
        formattedLabel: labelFormatter(&tick, 0),
        rawLabel: axis.scale.getLabel(&tick),
        tick,
    };
    ticks.map(makeLabel).collect()
}

/// upstream: `makeTicksLabelsByCategoryIntervalNumOrCb`
///
/// @param categoryInterval a number or a function
fn makeTicksByCategoryInterval(axis: &Axis, categoryInterval: &Value) -> Vec<ScaleTick> {
    let Some(ordinalScale) = axis.scale.ordinal() else { return Vec::new() };
    let mut result = Vec::new();
    let callback = categoryInterval.as_func();
    let interval = if callback.is_some() { 0.0 } else { categoryInterval.to_number() };

    ordinalScaleCreateTicks(ordinalScale, interval, |mut tickObj, isExtentBoundary| {
        if let Some(callback) = callback {
            // When interval is function, a falsy return means ignore the tick.
            // It is time consuming for large category data.
            let isOnInterval = (callback.0)(&[tickObj.value.into(), axis.scale.getLabel(&tickObj).into()]).truthy();
            tickObj.offInterval = !isOnInterval;
            // axis extent min max labels should be always included and the display strategy
            // is adopted uniformly later in `AxisBuilder`.
            if !isOnInterval && !isExtentBoundary {
                return;
            }
        }
        result.push(tickObj);
    });

    result
}
