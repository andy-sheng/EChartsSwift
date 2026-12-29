// Ported from echarts/src/scale/breakImpl.ts — keep in sync with upstream
//!
//! \[caution]
//!  Must not export anything except `installScaleBreakHelper`

use std::cell::Cell;
use std::rc::Rc;

use jsvalue::{obj, parse_float, Object, Value};
use zrender::core::jsMath::{compare, max as mathMax, min as mathMin, sort};

use super::break_::*;
use super::scaleMapper::{Extent, LinearScaleMapper};
use super::{ScaleExtentKind, ScaleMapperDepth, ScaleTick};
use crate::util::log::log;
use crate::util::model::isValidBoundsForExtent;

struct BreakScaleMapperImpl {
    // [CAVEAT]: Should set only by the constructor!
    breaks: Vec<ParsedAxisBreak>,

    // Only used to save the original extent to avoid rounding error.
    _outOfBrk: LinearScaleMapper,

    // Linear space, the elapsed result.
    _linear: LinearScaleMapper,
}

impl BreakScaleMapper for BreakScaleMapperImpl {
    fn breaks(&self) -> &[ParsedAxisBreak] {
        &self.breaks
    }

    /// When iteratively generating ticks by nice interval, currently the `interval`, which is
    /// calculated by break-elapsed extent span, is probably very small comparing to the original
    /// extent, leading to a large number of iteration and tick generation, even over `safeLimit`.
    /// Thus stepping over breaks is necessary in that loop.
    ///
    /// "Nice" should be ensured on ticks when step over the breaks. Thus this method returns
    /// a integer multiple of the "nice tick interval".
    ///
    /// This method does little work; it is just for unifying and restricting the behavior.
    fn calcNiceTickMultiple(&self, tickVal: f64, estimateNiceMultiple: &dyn Fn(f64, f64) -> f64) -> f64 {
        let brk = self.breaks.iter().find(|brk| brk.vmin < tickVal && tickVal < brk.vmax);
        brk.map_or(0.0, |brk| estimateNiceMultiple(tickVal, brk.vmax))
    }

    fn getExtentUnsafe(&self, kind: ScaleExtentKind, depth: ScaleMapperDepth) -> Option<Extent> {
        match depth {
            ScaleMapperDepth::Outermost | ScaleMapperDepth::OutOfBreak => self._outOfBrk.getExtentUnsafe(kind),
            ScaleMapperDepth::Innermost => self._linear.getExtentUnsafe(kind),
        }
    }

    fn setExtent2(&self, kind: ScaleExtentKind, start: f64, end: f64) {
        if isValidBoundsForExtent(start, end) {
            if kind == ScaleExtentKind::Effective {
                updateAxisBreakGapReal(&self.breaks, [start, end]);
            }
            self._outOfBrk.setExtent2(kind, start, end);
            let transformIn = |val: f64| self.transformIn(val, ScaleMapperDepth::Innermost);
            self._linear.setExtent2(kind, transformIn(start), transformIn(end));
        }
    }

    fn normalize(&self, val: f64) -> f64 {
        self._linear.normalize(self.transformIn(val, ScaleMapperDepth::Innermost))
    }

    fn scale(&self, val: f64) -> f64 {
        self.transformOut(self._linear.scale(val), ScaleMapperDepth::Innermost)
    }

    fn contain(&self, val: f64) -> bool {
        self._outOfBrk.contain(val)
    }

    /// a.k.a., "elapse"
    /// Suppose:
    /// ```text
    ///    AXIS_BREAK_LAST_BREAK_END_BASE: 0
    ///    AXIS_BREAK_ELAPSED_BASE: 0
    ///    breaks: [
    ///        {start: -400, end: -300, gap: 27},
    ///        {start: -100, end: 100, gap: 10},
    ///        {start: 200, end: 400, gap: 300},
    ///    ]
    /// The mapping will be:
    ///        |        |
    ///    400 +   ->   +  237
    ///     |  |        |   |  (gap: 300)
    ///    200 +   ->   + -63
    ///        |        |
    ///    100 +   ->   + -163
    ///     |  |        |   |  (gap: 10)
    ///   -100 +   ->   + -173
    ///        |        |
    ///   -300 +   ->   + -373
    ///     |  |        |   |  (gap: 27)
    ///   -400 +   ->   + -400
    ///        |        |
    ///   origianl     elapsed
    /// ```
    /// Note:
    ///   `transformIn` and `transformOut` has nothing to do with "scale extent" - out of extent is supported.
    fn transformIn(&self, val: f64, depth: ScaleMapperDepth) -> f64 {
        if depth == ScaleMapperDepth::OutOfBreak {
            return val;
        }

        // If the value is in the break, return the normalized value in the break
        let mut elapsedVal = AXIS_BREAK_ELAPSED_BASE;
        let mut lastBreakEnd = AXIS_BREAK_LAST_BREAK_END_BASE;
        for brk in &self.breaks {
            if val <= brk.vmax {
                return elapsedVal
                    + if val > brk.vmin {
                        brk.vmin - lastBreakEnd + (val - brk.vmin) / (brk.vmax - brk.vmin) * brk.gapReal.get()
                    } else {
                        val - lastBreakEnd
                    };
            }
            elapsedVal += brk.vmin - lastBreakEnd + brk.gapReal.get();
            lastBreakEnd = brk.vmax;
        }
        elapsedVal + (val - lastBreakEnd)
    }

    /// @see transformIn
    /// a.k.a., "unelapse"
    fn transformOut(&self, elapsedVal: f64, depth: ScaleMapperDepth) -> f64 {
        if depth == ScaleMapperDepth::OutOfBreak {
            return elapsedVal;
        }

        let mut lastElapsedEnd = AXIS_BREAK_ELAPSED_BASE;
        let mut lastBreakEnd = AXIS_BREAK_LAST_BREAK_END_BASE;
        for brk in &self.breaks {
            let elapsedStart = lastElapsedEnd + brk.vmin - lastBreakEnd;
            let elapsedEnd = elapsedStart + brk.gapReal.get();
            if elapsedVal <= elapsedEnd {
                return if elapsedVal > elapsedStart {
                    brk.vmin + (elapsedVal - elapsedStart) / (elapsedEnd - elapsedStart) * (brk.vmax - brk.vmin)
                } else {
                    lastBreakEnd + elapsedVal - lastElapsedEnd
                };
            }
            lastElapsedEnd = elapsedEnd;
            lastBreakEnd = brk.vmax;
        }
        lastBreakEnd + elapsedVal - lastElapsedEnd
    }
}

fn createBreakScaleMapper(breakParsed: Vec<ParsedAxisBreak>) -> Rc<dyn BreakScaleMapper> {
    Rc::new(BreakScaleMapperImpl {
        breaks: breakParsed,
        _outOfBrk: LinearScaleMapper::new(None),
        _linear: LinearScaleMapper::new(None),
    })
}

// Both can start with any finite value, and are not necessarily equal. But they need to
// be the same in `axisBreakElapse` and `axisBreakUnelapse` respectively.
const AXIS_BREAK_ELAPSED_BASE: f64 = 0.0;
const AXIS_BREAK_LAST_BREAK_END_BASE: f64 = 0.0;

/// `gapReal` in brkMapper.breaks will be calculated.
fn updateAxisBreakGapReal(breaks: &[ParsedAxisBreak], scaleExtent: Extent) {
    // Considered the effect:
    //  - Use dataZoom to move some of the breaks outside the extent.
    //  - Some scenarios that `series.clip: false`.
    //
    // How to calculate `prctBrksGapRealSum`:
    //  Based on the formula:
    //      xxx.span = brk.vmax - brk.vmin
    //      xxx.tpPrct.val / xxx.tpAbs.val means ParsedAxisBreak['gapParsed']['val']
    //      .S/.E means a break that is semi in scaleExtent[0] or scaleExtent[1]
    //      valP = (
    //          + (fullyInExtBrksSum.tpAbs.gapReal - fullyInExtBrksSum.tpAbs.span)
    //          + (semiInExtBrk.S.tpAbs.gapReal - semiInExtBrk.S.tpAbs.span) * semiInExtBrk.S.tpAbs.inExtFrac
    //          + (semiInExtBrk.E.tpAbs.gapReal - semiInExtBrk.E.tpAbs.span) * semiInExtBrk.E.tpAbs.inExtFrac
    //      )
    //      valQ = (
    //          - fullyInExtBrksSum.tpPrct.span
    //          - semiInExtBrk.S.tpPrct.span * semiInExtBrk.S.tpPrct.inExtFrac
    //          - semiInExtBrk.E.tpPrct.span * semiInExtBrk.E.tpPrct.inExtFrac
    //      )
    //      gapPrctSum = sum(xxx.tpPrct.val)
    //      gapPrctSum = prctBrksGapRealSum / (
    //          + (scaleExtent[1] - scaleExtent[0]) + valP + valQ
    //          + fullyInExtBrksSum.tpPrct.gapReal
    //          + semiInExtBrk.S.tpPrct.gapReal * semiInExtBrk.S.tpPrct.inExtFrac
    //          + semiInExtBrk.E.tpPrct.gapReal * semiInExtBrk.E.tpPrct.inExtFrac
    //      )
    //  Assume:
    //      xxx.tpPrct.gapReal = xxx.tpPrct.val / gapPrctSum * prctBrksGapRealSum
    //         (NOTE: This is not accurate when semi-in-extent break exist because its
    //         proportion is not linear, but this assumption approximately works.)
    //  Derived as follows:
    //      prctBrksGapRealSum = gapPrctSum * ( (scaleExtent[1] - scaleExtent[0]) + valP + valQ )
    //          / (1
    //              - fullyInExtBrksSum.tpPrct.val
    //              - semiInExtBrk.S.tpPrct.val * semiInExtBrk.S.tpPrct.inExtFrac
    //              - semiInExtBrk.E.tpPrct.val * semiInExtBrk.E.tpPrct.inExtFrac
    //          )

    #[derive(Clone, Copy, Default)]
    struct Sum {
        span: f64,
        val: f64,
    }
    /// (There is none if `inExtFrac` is 0. All terms are 0 then, as in upstream without `has`.)
    #[derive(Clone, Copy, Default)]
    struct SemiInExt {
        span: f64,
        inExtFrac: f64,
        val: f64,
    }
    // `[tpAbs, tpPrct]`
    let typeIndexAndVal = |gapParsed: GapParsed| match gapParsed {
        GapParsed::TpAbs(val) => (0, val),
        GapParsed::TpPrct(val) => (1, val),
    };
    let mut gapPrctSum = 0.0;
    let mut fullyInExtBrksSum = [Sum::default(); 2];
    // `[S, E]`
    let mut semiInExtBrk = [[SemiInExt::default(); 2]; 2];

    for brk in breaks {
        let (type_, val) = typeIndexAndVal(brk.gapParsed);
        if type_ == 1 {
            gapPrctSum += val;
        }

        if let Some(clampedBrk) = clampBreakByExtent(brk, scaleExtent) {
            let vminClamped = clampedBrk.vmin != brk.vmin;
            let vmaxClamped = clampedBrk.vmax != brk.vmax;
            let clampedSpan = clampedBrk.vmax - clampedBrk.vmin;

            if vminClamped && vmaxClamped {
                // Do nothing, which simply makes the result `gapReal` cover the entire scaleExtent.
                // This transform is not consistent with the other cases but practically works.
            } else if vminClamped || vmaxClamped {
                let sOrE = if vminClamped { 0 } else { 1 };
                semiInExtBrk[sOrE][type_] =
                    SemiInExt { span: clampedSpan, inExtFrac: clampedSpan / (brk.vmax - brk.vmin), val };
            } else {
                fullyInExtBrksSum[type_].span += clampedSpan;
                fullyInExtBrksSum[type_].val += val;
            }
        }
    }

    let [absSum, prctSum] = fullyInExtBrksSum;
    let [[absS, prctS], [absE, prctE]] = semiInExtBrk;
    let prctBrksGapRealSum = gapPrctSum
        * ((scaleExtent[1] - scaleExtent[0])
            + (absSum.val - absSum.span)
            + (absS.val - absS.span) * absS.inExtFrac
            + (absE.val - absE.span) * absE.inExtFrac
            - prctSum.span
            - prctS.span * prctS.inExtFrac
            - prctE.span * prctE.inExtFrac)
        / (1.0 - prctSum.val - prctS.val * prctS.inExtFrac - prctE.val * prctE.inExtFrac);

    for brk in breaks {
        brk.gapReal.set(match brk.gapParsed {
            // prctBrksGapRealSum is supposed to be non-negative but add a safe guard
            GapParsed::TpPrct(val) if gapPrctSum != 0.0 => mathMax(prctBrksGapRealSum, 0.0) * val / gapPrctSum,
            GapParsed::TpPrct(_) => 0.0,
            GapParsed::TpAbs(val) => val,
        });
    }
}

fn isPrunedByBreak(
    pruneByBreak: ParamPruneByBreak, val: f64, breaks: &[ParsedAxisBreak], interval: f64, scaleExtent: Extent,
) -> bool {
    if pruneByBreak == ParamPruneByBreak::No {
        return false;
    }
    // break.vmin/vmax that out of extent must not impact the visible of
    // normal ticks and labels.
    breaks.iter().filter_map(|brk| clampBreakByExtent(brk, scaleExtent)).any(|clampedBrk| {
        // Remove some normal ticks to avoid zigzag shapes overlapping with split lines
        // and to avoid break labels overlapping with normal tick labels (thouth it can
        // also be avoided by `axisLabel.hideOverlap`).
        // It's OK to O(n^2) since the number of `ticks` are small.
        //
        // 1. Ensure there is no ticks inside `break.vmin` and `break.vmax`.
        // 2. Use an empirically gap value here. Theoritically `zigzagAmplitude` is
        //  supposed to be involved to provide better precision but it will brings
        //  more complexity. The empirically gap value is conservative because break
        //  labels and normal tick lables are prone to overlapping.
        let gap = interval * 3.0 / 4.0;
        val > clampedBrk.vmin - gap
            && val < clampedBrk.vmax + gap
            && (pruneByBreak != ParamPruneByBreak::PreserveExtentBound
                || (val != scaleExtent[0] && val != scaleExtent[1]))
    })
}

fn addBreaksToTicks(
    // The input ticks should be in accending order.
    ticks: &mut Vec<ScaleTick>,
    breaks: &[ParsedAxisBreak],
    scaleExtent: Extent,
    // Keep the break ends at the same level to avoid an awkward appearance.
    getTimeProps: Option<GetTimeProps>,
) {
    for clampedBrk in breaks.iter().filter_map(|brk| clampBreakByExtent(brk, scaleExtent)) {
        // - When neight `break.vmin` nor `break.vmax` is in scale extent,
        //  break label should not be displayed and we do not add them to the result.
        // - When only one of `break.vmin` and `break.vmax` is inside the extent and the
        //  other is outsite, we comply with the extent and display only part of the breaks area,
        //  because the extent might be determined by user settings (such as `axis.min/max`)
        //
        // When gap is 0, start tick overlap with end tick, but we still count both of them. Break
        // area shape can address that overlapping. `axisLabel` need draw both start and end separately,
        // otherwise it brings complexity to the logic of label overlapping resolving (e.g., when label
        // rotated), and introduces inconsistency to users in `axisLabel.formatter` between gap is 0 or not.
        for (type_, value) in
            [(VisualAxisBreakType::Vmin, clampedBrk.vmin), (VisualAxisBreakType::Vmax, clampedBrk.vmax)]
        {
            ticks.push(ScaleTick {
                break_: Some(Rc::new(VisualAxisBreak { type_, parsedBreak: clampedBrk.clone() })),
                time: getTimeProps.map(|getTimeProps| getTimeProps(&clampedBrk)),
                ..ScaleTick::new(value)
            });
        }
    }
    if !breaks.is_empty() {
        ticks.sort_by(|a, b| compare(a.value, b.value));
    }
}

/// If break and extent does not intersect, return `None`.
/// If the intersection is only a point at scaleExtent[0] or scaleExtent[1], return `None`.
fn clampBreakByExtent(brk: &ParsedAxisBreak, scaleExtent: Extent) -> Option<ParsedAxisBreak> {
    let vmin = mathMax(brk.vmin, scaleExtent[0]);
    let vmax = mathMin(brk.vmax, scaleExtent[1]);
    let intersects = vmin < vmax || (vmin == vmax && vmin > scaleExtent[0] && vmin < scaleExtent[1]);
    intersects.then(|| ParsedAxisBreak { vmin, vmax, ..brk.clone() })
}

fn parseAxisBreakOption(
    // raw user input breaks, retrieved from axis model.
    breakOptionList: &Value,
    parse: &dyn Fn(&Value) -> f64,
    noNegative: bool,
) -> Vec<ParsedAxisBreak> {
    let mut parsedBreaks: Vec<ParsedAxisBreak> = Vec::new();

    for brkOption in breakOptionList.as_array().unwrap_or_default() {
        // The input axis breaks start/end should not be empty.
        if brkOption.get("start").is_nullish() || brkOption.get("end").is_nullish() {
            continue;
        }
        if brkOption.get("isExpanded").truthy() {
            continue;
        }

        let mut vmin = parse(brkOption.get("start"));
        let mut vmax = parse(brkOption.get("end"));
        let mut gapParsed = GapParsed::TpAbs(0.0);

        // Upstream goes on with NaN, and with it the whole axis. Here it is left out like a break without a start or an end.
        if vmin.is_nan() || vmax.is_nan() {
            log("The input axis breaks start/end can not be parsed.");
            continue;
        }

        let gap = brkOption.get("gap");
        if !gap.is_nullish() {
            let percent = gap.as_str().map(str::trim).filter(|gap| gap.ends_with('%'));
            gapParsed = if let Some(percent) = percent {
                let normalizedPercent = parse_float(percent) / 100.0;
                // Percent gap must be >= 0 and < 1. Avoid division error.
                let isValid = (0.0..1.0 - 1e-5).contains(&normalizedPercent);
                GapParsed::TpPrct(if isValid { normalizedPercent } else { 0.0 })
            } else {
                // Axis breaks gap must positive finite
                let absolute = parse(gap);
                GapParsed::TpAbs(if absolute.is_finite() && absolute >= 0.0 { absolute } else { 0.0 })
            };
        }
        if vmin == vmax {
            gapParsed = GapParsed::TpAbs(0.0);
        }

        if noNegative {
            // Axis break.vmin and break.vmax must not be negative.
            for value in [&mut vmin, &mut vmax] {
                if *value < 0.0 {
                    *value = 0.0;
                }
            }
        }

        // Ascending numerical order is the prerequisite of the calculation in Scale#normalize.
        // User are allowed to input desending vmin/vmax for simplifying the usage.
        if vmin > vmax {
            std::mem::swap(&mut vmin, &mut vmax);
        }

        // (The same for a break that starts at -Infinity, or at 0 on a log axis)
        if vmin.is_infinite() || noNegative && vmin <= 0.0 {
            log("The start of the input axis breaks must be finite, and positive on a log axis.");
            continue;
        }

        let breakOption = brkOption.clone();
        parsedBreaks.push(ParsedAxisBreak { breakOption, vmin, vmax, gapParsed, gapReal: Cell::new(0.0) });
    }

    // Ascending numerical order is the prerequisite of the calculation in Scale#normalize.
    sort(&mut parsedBreaks, |item1, item2| item1.vmin - item2.vmin);
    // Make sure that the intervals in breaks are not overlap.
    let mut lastEnd = f64::NEG_INFINITY;
    parsedBreaks.retain(|brk| {
        let overlaps = lastEnd > brk.vmin;
        lastEnd = brk.vmax;
        !overlaps
    });

    parsedBreaks
}

fn identifyAxisBreak(brk: &Value, identifier: &Value) -> bool {
    serializeAxisBreakIdentifier(identifier) == serializeAxisBreakIdentifier(brk)
}

fn serializeAxisBreakIdentifier(identifier: &Value) -> String {
    // We use user input start/end to identify break. Considered cases like `start: new Date(xxx)`,
    // Theoretically `Scale#parse` should be used here, but not used currently to reduce dependencies,
    // since simply converting to string happens to be correct.
    format!("{}_\0_{}", identifier.get("start").to_js_string(), identifier.get("end").to_js_string())
}

/// - A break pair represents `[vmin, vmax]`,
/// - Only both vmin and vmax item exist, they are counted as a pair.
fn retrieveAxisBreakPairs(itemList: &[Option<Rc<VisualAxisBreak>>]) -> Vec<[usize; 2]> {
    let ofType = |type_: VisualAxisBreakType| {
        let items = itemList.iter().enumerate().filter_map(|(idx, item)| Some((idx, item.as_deref()?)));
        items.filter(move |(_, vBreak)| vBreak.type_ == type_)
    };
    let mut idxPairList: Vec<(&VisualAxisBreak, Vec<usize>)> =
        ofType(VisualAxisBreakType::Vmin).map(|(idx, vBreak)| (vBreak, vec![idx])).collect();
    for (idx, vBreak) in ofType(VisualAxisBreakType::Vmax) {
        // parsedBreak may be changed, can only use breakOption to match them.
        let idxPair = idxPairList
            .iter_mut()
            .find(|(first, _)| identifyAxisBreak(&first.parsedBreak.breakOption, &vBreak.parsedBreak.breakOption));
        if let Some((_, idxPair)) = idxPair {
            idxPair.push(idx);
        }
    }
    idxPairList.into_iter().filter_map(|(_, idxPair)| idxPair.try_into().ok()).collect()
}

/// @return the value and the break of the tick, `None` if no break
fn getTicksBreakOutwardTransform(
    transformOut: &dyn Fn(f64) -> f64, tick: &ScaleTick, outermostBreaks: &[ParsedAxisBreak],
) -> Option<(f64, Rc<VisualAxisBreak>)> {
    let vBreak = tick.break_.as_deref()?;

    let brk = &vBreak.parsedBreak;
    let originalBrkItem =
        outermostBreaks.iter().find(|item| identifyAxisBreak(&item.breakOption, &brk.breakOption))?;
    // NOTE: `tick.break` may have been clamped by scale extent.
    let vmin = transformOut(brk.vmin);
    let vmax = transformOut(brk.vmax);
    let parsedBreak = ParsedAxisBreak {
        vmin,
        vmax,
        breakOption: brk.breakOption.clone(), // It is not changed by extent clamping.
        gapParsed: originalBrkItem.gapParsed,
        gapReal: brk.gapReal.clone(),
    };
    let tickVal = if vBreak.type_ == VisualAxisBreakType::Vmin { vmin } else { vmax };
    Some((tickVal, Rc::new(VisualAxisBreak { type_: vBreak.type_, parsedBreak })))
}

fn parseAxisBreakOptionInwardTransform(
    breakOptionList: &Value, parse: &dyn Fn(&Value) -> f64, transformIn: &dyn Fn(f64) -> f64, noNegative: bool,
    lookupStartIdx: usize,
) -> ParseAxisBreakOptionInwardTransformOut {
    let original = parseAxisBreakOption(breakOptionList, parse, noNegative);
    let mut lookup = Vec::new();

    let transform = |(idx, brk): (usize, &ParsedAxisBreak)| {
        let vmin = transformIn(brk.vmin);
        let vmax = transformIn(brk.vmax);
        let gapParsed = match brk.gapParsed {
            GapParsed::TpAbs(val) => GapParsed::TpAbs(transformIn(brk.vmin + val) - vmin),
            GapParsed::TpPrct(val) => GapParsed::TpPrct(val),
        };

        // (As in upstream, the end of a break is overwritten by the start of the next one.)
        lookup.push((lookupStartIdx + idx, vmin, brk.vmin));
        lookup.push((lookupStartIdx + idx + 1, vmax, brk.vmax));

        ParsedAxisBreak { vmin, vmax, gapParsed, ..brk.clone() }
    };
    let transformed = original.iter().enumerate().map(transform).collect();
    ParseAxisBreakOptionInwardTransformOut { original, transformed, lookup }
}

fn makeAxisLabelFormatterParamBreak(
    extraParam: Option<Object>, vBreak: Option<&VisualAxisBreak>,
) -> Option<Object> {
    let Some(vBreak) = vBreak else { return extraParam };
    let mut extraParam = extraParam.unwrap_or_default();
    // upstream: `BREAK_MIN_MAX_TO_PARAM`
    let type_ = if vBreak.type_ == VisualAxisBreakType::Vmin { "start" } else { "end" };
    let brk = obj! { type: type_, start: vBreak.parsedBreak.vmin, end: vBreak.parsedBreak.vmax };
    extraParam.set("break", brk);
    Some(extraParam)
}

pub fn installScaleBreakHelper() {
    registerScaleBreakHelperImpl(BreakScaleHelper {
        createBreakScaleMapper,
        isPrunedByBreak,
        addBreaksToTicks,
        parseAxisBreakOption,
        identifyAxisBreak,
        serializeAxisBreakIdentifier,
        retrieveAxisBreakPairs,
        getTicksBreakOutwardTransform,
        parseAxisBreakOptionInwardTransform,
        makeAxisLabelFormatterParamBreak,
    });
}
