// Ported from echarts/src/scale/Scale.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{Str, Value};

use super::break_::{BreakScaleMapper, ParamPruneByBreak, VisualAxisBreak};
use super::helper::ordinalScaleCreateTicks;
use super::minorTicks::getMinorTicks;
use super::scaleMapper::Extent;
use super::{interval, IntervalScale, LogScale, OrdinalScale, ScaleExtentKind, ScaleMapperDepth, TimeScale};
use crate::coord::scaleRawExtentInfo::ScaleRawExtentInfo;
use crate::data::helper::dataValueHelper::DataSanitizationFilter;
use crate::util::model::isValidBoundsForExtent;
use crate::util::time::TickTime;

#[derive(Debug, Clone, Copy, Default)]
pub struct ScaleGetTicksOpt {
    // Whether expand the ticks to nice extent.
    pub expandToNicedExtent: bool,
    pub pruneByBreak: ParamPruneByBreak,
    pub breakTicks: BreakTicks,
}

/// NOTE: The returned break ticks do not outside axis extent. And if a break only intersects
/// with axis extent at start or end, it is not count as a tick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BreakTicks {
    /// insert the breaks as items into the tick array.
    #[default]
    Insert,
    /// return break ticks only without any normal ticks.
    OnlyBreak,
    /// return only normal ticks without any break ticks. Useful when creating split
    /// line / split area, where break area is rendered using zigzag line.
    None,
}

#[derive(Debug, Clone, Default)]
pub struct ScaleTick {
    pub value: f64,
    pub time: Option<TickTime>,
    /// Whether the tick is an end of the extent that is not on the interval (of a category axis)
    pub offInterval: bool,
    /// Whether the tick is an end of the extent of a time axis
    pub notNice: bool,
    /// upstream: `break`
    pub break_: Option<Rc<VisualAxisBreak>>,
}

impl ScaleTick {
    pub fn new(value: f64) -> ScaleTick {
        ScaleTick { value, ..ScaleTick::default() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleType {
    Interval,
    Time,
    Log,
    Ordinal,
}

pub enum ScaleKind {
    Interval(IntervalScale),
    Time(TimeScale),
    Log(LogScale),
    Ordinal(OrdinalScale),
}

/// @see scaleMapper for the hierarchy structure.
pub struct Scale {
    pub kind: ScaleKind,

    _isBlank: Cell<bool>,

    // Inject
    pub rawExtentInfo: RefCell<Option<Rc<ScaleRawExtentInfo>>>,

    /// The values that `getTicks` returns instead of its own ticks.
    ///
    /// upstream: `scale.getTicks = function …` in `SliderTimelineView.ts`
    pub customTicks: RefCell<Option<Vec<f64>>>,
}

impl From<IntervalScale> for Scale {
    fn from(scale: IntervalScale) -> Self {
        Scale::new(ScaleKind::Interval(scale))
    }
}
impl From<TimeScale> for Scale {
    fn from(scale: TimeScale) -> Self {
        Scale::new(ScaleKind::Time(scale))
    }
}
impl From<LogScale> for Scale {
    fn from(scale: LogScale) -> Self {
        Scale::new(ScaleKind::Log(scale))
    }
}
impl From<OrdinalScale> for Scale {
    fn from(scale: OrdinalScale) -> Self {
        Scale::new(ScaleKind::Ordinal(scale))
    }
}

impl Scale {
    fn new(kind: ScaleKind) -> Scale {
        Scale { kind, _isBlank: Cell::new(false), rawExtentInfo: RefCell::new(None), customTicks: RefCell::default() }
    }

    pub fn type_(&self) -> ScaleType {
        match &self.kind {
            ScaleKind::Interval(_) => ScaleType::Interval,
            ScaleKind::Time(_) => ScaleType::Time,
            ScaleKind::Log(_) => ScaleType::Log,
            ScaleKind::Ordinal(_) => ScaleType::Ordinal,
        }
    }

    pub fn typeName(&self) -> &'static str {
        match self.type_() {
            ScaleType::Interval => "interval",
            ScaleType::Time => "time",
            ScaleType::Log => "log",
            ScaleType::Ordinal => "ordinal",
        }
    }

    pub fn ordinal(&self) -> Option<&OrdinalScale> {
        if let ScaleKind::Ordinal(scale) = &self.kind { Some(scale) } else { None }
    }

    pub fn time(&self) -> Option<&TimeScale> {
        if let ScaleKind::Time(scale) = &self.kind { Some(scale) } else { None }
    }

    pub fn log(&self) -> Option<&LogScale> {
        if let ScaleKind::Log(scale) = &self.kind { Some(scale) } else { None }
    }

    /// The scale itself, or the scale of the logarithms
    pub fn interval(&self) -> Option<&IntervalScale> {
        match &self.kind {
            ScaleKind::Interval(scale) => Some(scale),
            ScaleKind::Log(scale) => Some(&scale.intervalStub),
            _ => None,
        }
    }

    /// Parse input `val` (typicall from ec option or API) to its corresponding
    /// numeric representation.
    ///
    /// NOTICE:
    ///  - The implementation must have no side-effect.
    ///  - `NaN` represents invalid data.
    ///  - Regarding `extent`:
    ///    - In `OrdinalScale`, the extent and `ordinalMeta` has been finally determined
    ///      before the constructor being called, and parse can reply on them
    ///    - In other scales, the extent is not finally determined, and `parse` must not
    ///      rely on them, otherwise, the result would be wrong if it is used earlier
    ///      (like in `dataZoom`).
    pub fn parse(&self, val: &Value) -> f64 {
        match &self.kind {
            ScaleKind::Interval(_) | ScaleKind::Log(_) => interval::parse(val),
            ScaleKind::Time(_) => TimeScale::parse(val),
            ScaleKind::Ordinal(scale) => scale.parse(val),
        }
    }

    /// When axis extent depends on data and no data exists,
    /// axis ticks should not be drawn, which is named 'blank'.
    pub fn isBlank(&self) -> bool {
        self._isBlank.get()
    }

    /// When axis extent depends on data and no data exists,
    /// axis ticks should not be drawn, which is named 'blank'.
    pub fn setBlank(&self, isBlank: bool) {
        self._isBlank.set(isBlank);
    }

    /// @return label of the tick.
    pub fn getLabel(&self, tick: &ScaleTick) -> Str {
        self.getLabelWithPrecision(tick, &Value::Undefined)
    }

    /// @return label of the tick. Only the interval-like scales use the precision,
    /// like the optional `opt.precision` of upstream `getLabel`.
    pub fn getLabelWithPrecision(&self, tick: &ScaleTick, precision: &Value) -> Str {
        match &self.kind {
            ScaleKind::Interval(scale) => scale.getLabel(tick.value, precision).into(),
            ScaleKind::Log(scale) => scale.intervalStub.getLabel(tick.value, precision).into(),
            ScaleKind::Time(scale) => scale.getLabel(tick).into(),
            ScaleKind::Ordinal(_) if self.isBlank() => Str::default(),
            ScaleKind::Ordinal(scale) => scale.getLabel(tick),
        }
    }

    /// Create ticks. The result can be modified by the caller.
    pub fn getTicks(&self, opt: ScaleGetTicksOpt) -> Vec<ScaleTick> {
        if let Some(customTicks) = &*self.customTicks.borrow() {
            return customTicks.iter().copied().map(ScaleTick::new).collect();
        }
        match &self.kind {
            ScaleKind::Interval(scale) => scale.getTicks(opt),
            ScaleKind::Log(scale) => scale.getTicks(opt),
            ScaleKind::Time(scale) => scale.getTicks(opt),
            // PENDING: currently this method is not used.
            // `makeCategoryTicks` is effectively used.
            ScaleKind::Ordinal(scale) => {
                let mut ticks = Vec::new();
                ordinalScaleCreateTicks(scale, 0.0, |tick, _| ticks.push(tick));
                ticks
            }
        }
    }

    /// Create minor ticks. The result can be modified by the caller.
    pub fn getMinorTicks(&self, splitNumber: f64) -> Vec<Vec<f64>> {
        let (mapper, scaleInterval) = match &self.kind {
            // Not support.
            ScaleKind::Ordinal(_) => return Vec::new(),
            ScaleKind::Interval(scale) => (&scale.mapper, scale.getConfig().interval),
            ScaleKind::Time(scale) => (&scale.mapper, scale.interval()),
            // NOTE: minor ticks are in the log scale value to visually hint users "logarithm".
            ScaleKind::Log(scale) => (&scale.powStub.mapper, scale.intervalStub.getConfig().interval),
        };
        getMinorTicks(self, splitNumber, mapper.breaks(), scaleInterval)
    }

    /// CAUTION: Do not visit it directly - use helper methods in `scale/break.rs` instead.
    /// There is none in a log scale, whose stubs have the breaks.
    pub(super) fn brk(&self) -> Option<&Rc<dyn BreakScaleMapper>> {
        match &self.kind {
            ScaleKind::Interval(scale) => scale.mapper.brk(),
            ScaleKind::Time(scale) => scale.mapper.brk(),
            ScaleKind::Log(_) | ScaleKind::Ordinal(_) => None,
        }
    }

    // ------------------------------------------------------------------ ScaleMapper

    /// Enable a fast path in large data traversal - the call of `transformIn`/`transformOut`
    /// can be omitted, and this is the most case.
    ///
    /// (Upstream returns `false` with breaks, too, although they transform the values.)
    pub fn needTransform(&self) -> bool {
        matches!(self.kind, ScaleKind::Log(_))
    }

    /// Normalize a value to linear [0, 1], return 0.5 if extent span is 0.
    /// The typical logic is:
    ///  `transformIn_self` -> `transformIn_inner` -> ... to the innermost space,
    ///  then do linear normalization based on innermost extent.
    pub fn normalize(&self, val: f64) -> f64 {
        match &self.kind {
            ScaleKind::Interval(scale) => scale.mapper.normalize(val),
            ScaleKind::Time(scale) => scale.mapper.normalize(val),
            ScaleKind::Log(scale) => scale.normalize(val),
            ScaleKind::Ordinal(scale) => scale.normalize(val),
        }
    }

    /// Scale a normalized value to extent. It's the inverse of `normalize`.
    pub fn scale(&self, val: f64) -> f64 {
        match &self.kind {
            ScaleKind::Interval(scale) => scale.mapper.scale(val),
            ScaleKind::Time(scale) => scale.mapper.scale(val),
            ScaleKind::Log(scale) => scale.scale(val),
            ScaleKind::Ordinal(scale) => scale.scale(val),
        }
    }

    /// - This method must be available since the instance is constructed.
    /// - This method has nothing to do with extent - transforming out of extent is supported.
    ///
    /// This method transforms a value forward into a inner space.
    /// The typical logic is:
    ///  `transformIn_self` -> `transformIn_inner` -> ... to the innermost space.
    /// In most cases axis ticks are laid out in linear space, and some features
    /// (such as LogScale, axis breaks) transform values from their own spaces into linear space.
    pub fn transformIn(&self, val: f64, depth: ScaleMapperDepth) -> f64 {
        match &self.kind {
            ScaleKind::Interval(scale) => scale.mapper.transformIn(val, depth),
            ScaleKind::Time(scale) => scale.mapper.transformIn(val, depth),
            ScaleKind::Log(scale) => scale.transformIn(val, depth),
            ScaleKind::Ordinal(scale) => scale.getTickNumber(val),
        }
    }

    /// The inverse method of `transformIn`.
    pub fn transformOut(&self, val: f64, depth: ScaleMapperDepth) -> f64 {
        match &self.kind {
            ScaleKind::Interval(scale) => scale.mapper.transformOut(val, depth),
            ScaleKind::Time(scale) => scale.mapper.transformOut(val, depth),
            ScaleKind::Log(scale) => scale.transformOut(val, depth),
            ScaleKind::Ordinal(scale) => scale.getRawOrdinalNumber(val),
        }
    }

    /// Whether the extent contains the given value.
    pub fn contain(&self, val: f64) -> bool {
        match &self.kind {
            ScaleKind::Interval(scale) => scale.mapper.contain(val),
            ScaleKind::Time(scale) => scale.mapper.contain(val),
            ScaleKind::Log(scale) => scale.powStub.mapper.contain(val),
            ScaleKind::Ordinal(scale) => scale.contain(val),
        }
    }

    /// In EC_FULL_UPDATE_CYCLE, scale extent is finally determined at `coordSys#update` stage.
    ///
    /// An extent is always in an increase order.
    ///
    /// @see scaleMapper for the full processing flow.
    pub fn getExtent(&self) -> Extent {
        self.effectiveExtent(ScaleMapperDepth::Outermost)
    }

    pub(super) fn effectiveExtent(&self, depth: ScaleMapperDepth) -> Extent {
        self.getExtentUnsafe(ScaleExtentKind::Effective, depth).expect("the effective extent always exists")
    }

    pub fn getExtentUnsafe(&self, kind: ScaleExtentKind, depth: ScaleMapperDepth) -> Option<Extent> {
        match &self.kind {
            ScaleKind::Interval(scale) => scale.mapper.getExtentUnsafe(kind, depth),
            ScaleKind::Time(scale) => scale.mapper.getExtentUnsafe(kind, depth),
            ScaleKind::Log(scale) if depth == ScaleMapperDepth::Outermost => {
                scale.powStub.mapper.getExtentUnsafe(kind, depth)
            }
            ScaleKind::Log(scale) => scale.intervalStub.mapper.getExtentUnsafe(kind, depth),
            ScaleKind::Ordinal(scale) => scale.mapper.getExtentUnsafe(kind),
        }
    }

    /// The caller must ensure `start <= end` and both are finite number!
    ///
    /// `setExtent` is identical to `setExtent2(SCALE_EXTENT_KIND_EFFECTIVE)`.
    pub fn setExtent(&self, start: f64, end: f64) {
        self.setExtent2(ScaleExtentKind::Effective, start, end);
    }

    pub fn setExtent2(&self, kind: ScaleExtentKind, start: f64, end: f64) {
        match &self.kind {
            ScaleKind::Interval(scale) => scale.mapper.setExtent2(kind, start, end),
            ScaleKind::Time(scale) => scale.mapper.setExtent2(kind, start, end),
            ScaleKind::Log(scale) => scale.setExtent2(kind, start, end),
            // NOTICE: OrdinalScale extent should always originates from
            // `[0, ordinalMeta.categories.length - 1]`, regardless of min/max of `series.data`.
            // But settings like `xxxAxis.min/max` can still modify the extent.
            // It is handled by constructor of `ScaleRawExtentInfo`.
            ScaleKind::Ordinal(scale) => scale.mapper.setExtent2(kind, start, end),
        }
    }

    /// Filter for sanitization.
    pub fn getFilter(&self) -> Option<DataSanitizationFilter> {
        self.log().map(|_| DataSanitizationFilter { g: 0.0, ..DataSanitizationFilter::default() })
    }

    /// NOTICE:
    ///  - Should not sanitize invalid values (e.g., NaN, Infinity, null, undefined),
    ///    since it probably has special meaning, and always properly handled in every Scale.
    ///  - Should not depend on the current `extent`, since it can be used before `extent` determined.
    ///
    /// Sanitize a value if possible. For example, for LogScale, the negative part will be clampped.
    /// This provides some permissiveness to ec option like `xxxAxis.min/max`.
    pub fn sanitize(&self, value: f64, dataExtent: Extent) -> f64 {
        // Conservative - if dataExtent is invalid, do not sanitize.
        if self.log().is_some()
            && isValidBoundsForExtent(dataExtent[0], dataExtent[1])
            && value.is_finite()
            && value <= 0.0
        {
            // `DataStore` has ensured that `dataExtent` is valid for LogScale.
            return dataExtent[0];
        }
        value
    }

    pub fn getDefaultStartValue(&self) -> f64 {
        if self.log().is_some() { 1.0 } else { 0.0 }
    }
}
