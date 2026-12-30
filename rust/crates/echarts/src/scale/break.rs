// Ported from echarts/src/scale/break.ts — keep in sync with upstream
//! The facade of scale break.
//! Separate the impl to reduce code size.
//!
//! \[caution]
//!  Must not use `scale/breakImpl.rs` directly or indirectly.
//!  Must not implement anything in this file.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::OnceLock;

use jsvalue::{Object, Value};

use super::scaleMapper::Extent;
use super::{Scale, ScaleExtentKind, ScaleMapperDepth, ScaleTick};
use crate::util::time::TickTime;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GapParsed {
    /// Absolute value, it is the numeric gap value from option.
    TpAbs(f64),
    /// Percent, it is in 0~1.
    TpPrct(f64),
}

/// upstream: `ParsedAxisBreak` in `util/types.ts`
///
/// - Parsed from the breaks in axis model.
/// - Only unexpanded breaks are parsed.
#[derive(Debug, Clone)]
pub struct ParsedAxisBreak {
    // Keep breakOption.start/breakOption.end to identify the target break item in echarts action.
    pub breakOption: Value,
    // - Parsed start/end value. e.g. The user input start/end may be a data string
    //  '2021-12-12', and the parsed start/end are timestamp number.
    // - `vmin <= vmax` is ensured in parsing.
    pub vmin: f64,
    pub vmax: f64,
    // Parsed from `AxisBreakOption['gap']`. Need to save this intermediate value
    // because LogScale need to logarithmically transform to them.
    pub gapParsed: GapParsed,
    // Final calculated gap.
    pub gapReal: Cell<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualAxisBreakType {
    Vmin,
    Vmax,
}

/// upstream: `VisualAxisBreak` in `util/types.ts`
#[derive(Debug, Clone)]
pub struct VisualAxisBreak {
    pub type_: VisualAxisBreakType,
    pub parsedBreak: ParsedAxisBreak,
}

/// The mapper of a scale with breaks
pub trait BreakScaleMapper {
    fn breaks(&self) -> &[ParsedAxisBreak];

    fn calcNiceTickMultiple(&self, tickVal: f64, estimateNiceMultiple: &dyn Fn(f64, f64) -> f64) -> f64;

    fn getExtentUnsafe(&self, kind: ScaleExtentKind, depth: ScaleMapperDepth) -> Option<Extent>;
    fn setExtent2(&self, kind: ScaleExtentKind, start: f64, end: f64);
    fn normalize(&self, val: f64) -> f64;
    fn scale(&self, val: f64) -> f64;
    fn contain(&self, val: f64) -> bool;
    fn transformIn(&self, val: f64, depth: ScaleMapperDepth) -> f64;
    fn transformOut(&self, val: f64, depth: ScaleMapperDepth) -> f64;
}

/// Whether to remove any normal ticks that are too close to axis breaks.
/// For example:
///  - For splitLine, if remove the tick on extent, split line on the boundary of cartesian
///    will not be displayed, causing weird effect.
///  - For labels, scale extent boundary should be pruned if in break, otherwise duplicated
///    labels will displayed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ParamPruneByBreak {
    /// Remove any normal ticks that are too close to axis breaks.
    #[default]
    Auto,
    /// Do nothing pruning. (Upstream has it, too, and does not use it.)
    No,
    /// Prune but keep scale extent boundary.
    PreserveExtentBound,
}

/// The time of the ticks of a break, for a time axis
pub type GetTimeProps<'a> = &'a dyn Fn(&ParsedAxisBreak) -> TickTime;

/// upstream: `ParseAxisBreakOptionInwardTransformOut`
pub struct ParseAxisBreakOptionInwardTransformOut {
    pub original: Vec<ParsedAxisBreak>,
    pub transformed: Vec<ParsedAxisBreak>,
    /// The rows (index, from, to) that `lookup` gets
    pub lookup: Vec<(usize, f64, f64)>,
}

pub struct BreakScaleHelper {
    pub createBreakScaleMapper: fn(breakParsed: Vec<ParsedAxisBreak>) -> Rc<dyn BreakScaleMapper>,
    /// Whether the tick has to be removed. (Upstream removes the ticks itself: `pruneTicksByBreak`.)
    pub isPrunedByBreak: fn(
        pruneByBreak: ParamPruneByBreak, tick: f64, breaks: &[ParsedAxisBreak], interval: f64, scaleExtent: Extent,
    ) -> bool,
    pub addBreaksToTicks: fn(
        ticks: &mut Vec<ScaleTick>, breaks: &[ParsedAxisBreak], scaleExtent: Extent, getTimeProps: Option<GetTimeProps>,
    ),
    /// @param breakOptionList raw user input breaks, retrieved from axis model.
    pub parseAxisBreakOption:
        fn(breakOptionList: &Value, parse: &dyn Fn(&Value) -> f64, noNegative: bool) -> Vec<ParsedAxisBreak>,
    pub identifyAxisBreak: fn(brk: &Value, identifier: &Value) -> bool,
    pub serializeAxisBreakIdentifier: fn(identifier: &Value) -> String,
    /// @return the indices of the items of each pair
    pub retrieveAxisBreakPairs: fn(itemList: &[Option<Rc<VisualAxisBreak>>]) -> Vec<[usize; 2]>,
    pub getTicksBreakOutwardTransform: fn(
        transformOut: &dyn Fn(f64) -> f64, tick: &ScaleTick, outermostBreaks: &[ParsedAxisBreak],
    ) -> Option<(f64, Rc<VisualAxisBreak>)>,
    pub parseAxisBreakOptionInwardTransform: fn(
        breakOptionList: &Value, parse: &dyn Fn(&Value) -> f64, transformIn: &dyn Fn(f64) -> f64, noNegative: bool,
        lookupStartIdx: usize,
    ) -> ParseAxisBreakOptionInwardTransformOut,
    pub makeAxisLabelFormatterParamBreak:
        fn(extraParam: Option<Object>, vBreak: Option<&VisualAxisBreak>) -> Option<Object>,
}

static _impl: OnceLock<BreakScaleHelper> = OnceLock::new();

pub fn registerScaleBreakHelperImpl(helper: BreakScaleHelper) {
    let _ = _impl.set(helper);
}

pub fn getScaleBreakHelper() -> Option<&'static BreakScaleHelper> {
    _impl.get()
}

pub fn simplyParseBreakOption(parse: &dyn Fn(&Value) -> f64, breakOption: &Value) -> Vec<ParsedAxisBreak> {
    getScaleBreakHelper().map_or_else(Vec::new, |helper| (helper.parseAxisBreakOption)(breakOption, parse, false))
}

pub fn hasBreaks(scale: &Scale) -> bool {
    // (The breaks of a log scale are in its two stubs. As in upstream, it is not asked here.)
    scale.brk().is_some()
}
