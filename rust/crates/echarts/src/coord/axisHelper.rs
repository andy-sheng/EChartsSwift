// Ported from echarts/src/coord/axisHelper.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Str, Value};

use super::Axis;
use crate::data::helper::dataStackHelper::getStackedDimension;
use crate::data::{OrdinalMeta, SeriesData};
use crate::component::timeline::timelineModel::getCategories;
use crate::model::{ComponentModel, Model};
use crate::scale::break_::{getScaleBreakHelper, simplyParseBreakOption};
use crate::scale::helper::{extentDiffers, isOrdinalScale};
use crate::scale::scaleMapper::{getScaleExtentForMappingUnsafe, Extent};
use crate::scale::{
    parseNumber, IntervalScale, IntervalScaleConfig, LogScale, OrdinalScale, Scale, ScaleKind, ScaleMapperDepth, ScaleTick,
    TimeScale, TimeScaleSetting,
};
use crate::util::model::{initExtentForUnion, isValidBoundsForExtent};
use crate::util::number::optionalNumber;
use crate::util::time::parseTimeAxisLabelFormatter;

pub fn determineAxisType(model: &Model) -> &'static str {
    // In ec option, `xxxAxis.type` may be undefined.
    match model.get("type").as_str() {
        Some("category") => "category",
        Some("time") => "time",
        Some("log") => "log",
        _ => "value",
    }
}

pub fn createScaleByModel(model: &ComponentModel, type_: &str, coordSysSupportAxisBreaks: bool) -> Scale {
    let breakOption = retrieveAxisBreaksOption(model, type_, coordSysSupportAxisBreaks);

    match type_ {
        "category" => {
            let ordinalMeta = model
                .getOrdinalMeta()
                .unwrap_or_else(|| Rc::new(OrdinalMeta::new(getCategories(model), false, false, None)));
            OrdinalScale::new(ordinalMeta, Some(initExtentForUnion())).into()
        }
        "time" => {
            let ecModel = model.ecModel();
            let locale = ecModel.getLocaleModel().option().clone();
            TimeScale::new(TimeScaleSetting { locale, useUTC: ecModel.get("useUTC").truthy(), breakOption }).into()
        }
        // See also #3749
        "log" => LogScale::new(optionalNumber(&model.get("logBase")), &breakOption).into(),
        _ => IntervalScale::new(simplyParseBreakOption(&parseNumber, &breakOption)).into(),
    }
}

/// Check if the axis cross a specific value.
pub fn getScaleValuePositionKind(scale: &Scale, value: f64, considerMappingExtent: bool) -> ScaleValuePositionKind {
    let [min, max] = if considerMappingExtent {
        getScaleExtentForMappingUnsafe(scale, ScaleMapperDepth::Outermost)
    } else {
        scale.getExtent()
    };
    if !isValidBoundsForExtent(min, max) {
        ScaleValuePositionKind::Outside
    } else if min == value || max == value {
        ScaleValuePositionKind::Edge
    } else if min < value && max > value {
        ScaleValuePositionKind::Inside
    } else {
        ScaleValuePositionKind::Outside
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleValuePositionKind {
    Inside,
    Edge,
    Outside,
}

pub fn discourageOnAxisZero(axis: &Axis) {
    axis.noOnMyZero.set(true);
}

/// `true`: Prevent orthoganal axes from positioning at the zero point of this axis.
pub fn isOnAxisZeroDiscouraged(axis: &Axis) -> bool {
    axis.noOnMyZero.get()
}

fn formatterResult(result: Value) -> Str {
    if result.is_nullish() { Str::default() } else { result.to_js_string().into() }
}

/// @return Label formatter function.
///         param: tick,
///         param: idx, the index in all ticks.
///                         If category axis, this param is not required.
///         return: label string.
pub fn makeLabelFormatter(axis: &Axis) -> Box<dyn Fn(&ScaleTick, usize) -> Str + '_> {
    let labelFormatter = axis.getLabelModel().get("formatter");

    if let Some(scale) = axis.scale.time().filter(|_| axis.type_ == "time") {
        let parsed = parseTimeAxisLabelFormatter(&labelFormatter);
        return Box::new(move |tick, idx| scale.getFormattedLabel(tick, idx, &parsed).into());
    }
    match labelFormatter {
        Value::Str(labelFormatter) => Box::new(move |tick, _| {
            // For category axis, get raw value; for numeric axis,
            // get formatted label like '1,333,444'.
            let label = axis.scale.getLabel(tick);
            labelFormatter.replacen("{value}", &label, 1).into()
        }),
        Value::Func(labelFormatter) if axis.type_ == "category" => Box::new(move |tick, _| {
            // The original intention of `idx` is "the index of the tick in all ticks".
            // But the previous implementation of category axis do not consider the
            // `axisLabel.interval`, which cause that, for example, the `interval` is
            // `1`, then the ticks "name5", "name7", "name9" are displayed, where the
            // corresponding `idx` are `0`, `2`, `4`, but not `0`, `1`, `2`. So we keep
            // the definition here for back compatibility.
            let idx = tick.value - axis.scale.getExtent()[0];
            // Using `null` just for backward compat.
            formatterResult((labelFormatter.0)(&[getAxisRawValue(axis, tick), idx.into(), Value::Null]))
        }),
        Value::Func(labelFormatter) => Box::new(move |tick, idx| {
            // Using `null` just for backward compat. It's been found that in the `test/axis-customTicks.html`,
            // there is a formatter `function (value, index, revers = true) { ... }`. Although the third param
            // `revers` is incorrect and always `null`, changing it might introduce a breaking change.
            let extra = getScaleBreakHelper()
                .and_then(|helper| (helper.makeAxisLabelFormatterParamBreak)(None, tick.break_.as_deref()))
                .map_or(Value::Null, Value::from);
            formatterResult((labelFormatter.0)(&[getAxisRawValue(axis, tick), idx.into(), extra]))
        }),
        _ => Box::new(move |tick, _| axis.scale.getLabel(tick)),
    }
}

pub fn getAxisRawValue(axis: &Axis, tick: &ScaleTick) -> Value {
    // In category axis with data zoom, tick is not the original
    // index of axis.data. So tick should not be exposed to user
    // in category axis.
    if isOrdinalScale(&axis.scale) { axis.scale.getLabel(tick).into() } else { tick.value.into() }
}

/// @param model axisLabelModel or axisTickModel
/// @return a number, 'auto' or a function
pub fn getOptionCategoryInterval(model: &Model) -> Value {
    model.get("interval").or("auto")
}

/// Set `categoryInterval` as 0 implicitly indicates that
/// show all labels regardless of overlap.
pub fn shouldShowAllLabels(axis: &Axis) -> bool {
    axis.type_ == "category" && getOptionCategoryInterval(&axis.getLabelModel()).as_f64() == Some(0.0)
}

pub fn getDataDimensionsOnAxis(data: &SeriesData, axisDim: &str) -> Vec<Str> {
    // Remove duplicated dat dimensions caused by `getStackedDimension`.
    let mut dataDims: Vec<Str> = Vec::new();
    // Currently `mapDimensionsAll` will contain stack result dimension ('__\0ecstackresult').
    // PENDING: is it reasonable? Do we need to remove the original dim from "coord dim" since
    // there has been stacked result dim?
    for dataDim in data.mapDimensionsAll(axisDim) {
        // For example, the extent of the original dimension
        // is [0.1, 0.5], the extent of the `stackResultDimension`
        // is [7, 9], the final extent should NOT include [0.1, 0.5],
        // because there is no graphic corresponding to [0.1, 0.5].
        // See the case in `test/area-stack.html` `main1`, where area line
        // stack needs `yAxis` not start from 0.
        let dim = getStackedDimension(data, &dataDim);
        if !dataDims.contains(&dim) {
            dataDims.push(dim);
        }
    }
    dataDims
}

pub fn isNameLocationCenter(nameLocation: &Value) -> bool {
    nameLocation.is("middle") || nameLocation.is("center")
}

pub fn shouldAxisShow(axisModel: &Model) -> bool {
    axisModel.getShallow("show").truthy()
}

/// @return nullish if there are no breaks, or if the axis does not support them
pub fn retrieveAxisBreaksOption(model: &Model, axisType: &str, coordSysSupportAxisBreaks: bool) -> Value {
    // Must install `component::axis::installBreak` first if using breaks option.
    if getScaleBreakHelper().is_none() || !coordSysSupportAxisBreaks || !isAxisTypeSupportAxisBreak(axisType) {
        return Value::Undefined;
    }
    model.getIgnoreParent("breaks")
}

fn isAxisTypeSupportAxisBreak(axisType: &str) -> bool {
    axisType != "category"
}

pub fn updateIntervalOrLogScaleForNiceOrAligned(
    scale: &Scale,
    fixMinMax: [bool; 2],
    oldIntervalExtent: Extent,
    newIntervalExtent: Extent,
    oldOutermostExtent: Extent,
    cfg: IntervalScaleConfig,
) {
    let Some(intervalStub) = scale.interval() else { return };
    intervalStub.setExtent(newIntervalExtent[0], newIntervalExtent[1]);

    if let ScaleKind::Log(logScale) = &scale.kind {
        // Sync intervalStub extent to the outermost extent (i.e., `powStub` for `LogScale`).
        let mut minPow = scale.transformOut(newIntervalExtent[0], ScaleMapperDepth::OutOfBreak);
        let mut maxPow = scale.transformOut(newIntervalExtent[1], ScaleMapperDepth::OutOfBreak);
        // Log transform is probably not inversible by rounding error, which causes min/max tick may be
        // displayed as `5.999999999999999` unexpectedly when min/max are required to be fixed (specified
        // by users or by dataZoom). Therefore we set `powStub` with respect to `oldOutermostExtent` if
        // interval extent is not changed. But `intervalStub` should not be inversely changed by this
        // handling, otherwise its monotonicity between `niceExtent` and `extent` may be broken and cause
        // unexpected ticks generation.
        let extentChanged = extentDiffers(oldIntervalExtent, newIntervalExtent);
        // NOTE: extent may still be changed even when min/max are required to be fixed,
        // e.g., by `intervalScaleEnsureValidExtent`.
        if fixMinMax[0] && !extentChanged[0] {
            minPow = oldOutermostExtent[0];
        }
        if fixMinMax[1] && !extentChanged[1] {
            maxPow = oldOutermostExtent[1];
        }
        logScale.powStub.setExtent(minPow, maxPow);
    }

    intervalStub.setConfig(cfg);
}

pub fn getTickValueOutermost(scale: &Scale, tick: &ScaleTick) -> f64 {
    scale.ordinal().map_or(tick.value, |scale| scale.getRawOrdinalNumber(tick.value))
}

pub fn isAxisOnBand(scale: &Scale, axisModel: &Model) -> bool {
    isOrdinalScale(scale) && axisModel.get("boundaryGap").truthy()
}
