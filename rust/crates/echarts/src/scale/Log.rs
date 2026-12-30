// Ported from echarts/src/scale/Log.ts — keep in sync with upstream

use std::cell::RefCell;

use jsvalue::Value;

use super::break_::getScaleBreakHelper;
use super::helper::{logScaleLogTick, logScalePowTick, Lookup};
use super::interval::parse;
use super::{IntervalScale, ScaleExtentKind, ScaleGetTicksOpt, ScaleMapperDepth, ScaleTick};
use crate::util::model::isValidBoundsForExtent;

const LOOKUP_IDX_EXTENT_START: usize = 0;
const LOOKUP_IDX_EXTENT_END: usize = 1;
const LOOKUP_IDX_BREAK_START: usize = 2;

pub struct LogScale {
    pub base: f64,

    /// `powStub` is used to save original values, i.e., values before logarithm
    /// applied, such as raw extent and raw breaks.
    /// NOTE: Logarithm transform is probably not inversible by rounding error, which
    /// may cause min/max tick is displayed like `5.999999999999999`. The extent in
    /// powStub is used to get the original precise extent for this issue.
    ///
    /// \[CAVEAT] `powStub` and `intervalStub` should be modified synchronously.
    pub powStub: IntervalScale,
    /// `intervalStub` provides linear tick arrangement (logarithm applied).
    /// @see `powStub`
    pub intervalStub: IntervalScale,

    _lookup: RefCell<Lookup>,
}

impl LogScale {
    /// @param logBase 10 if it is `None`
    pub fn new(logBase: Option<f64>, breakOption: &Value) -> LogScale {
        let base = logBase.filter(|base| *base != 0.0 && !base.is_nan()).unwrap_or(10.0);
        let mut lookup = Lookup { from: vec![f64::NAN; 2], to: vec![f64::NAN; 2] };
        let mut original = Vec::new();
        let mut transformed = Vec::new();
        if let Some(helper) = getScaleBreakHelper() {
            let transformIn = |val: f64| logScaleLogTick(val, base);
            let out = (helper.parseAxisBreakOptionInwardTransform)(
                breakOption,
                &parse,
                &transformIn,
                true,
                LOOKUP_IDX_BREAK_START,
            );
            for (idx, from, to) in out.lookup {
                lookup.from.resize(lookup.from.len().max(idx + 1), f64::NAN);
                lookup.to.resize(lookup.to.len().max(idx + 1), f64::NAN);
                lookup.from[idx] = from;
                lookup.to[idx] = to;
            }
            (original, transformed) = (out.original, out.transformed);
        }
        LogScale {
            base,
            powStub: IntervalScale::new(original),
            intervalStub: IntervalScale::new(transformed),
            _lookup: RefCell::new(lookup),
        }
    }

    pub(super) fn getTicks(&self, opt: ScaleGetTicksOpt) -> Vec<ScaleTick> {
        let lookup = Lookup { from: self.intervalStub.getExtent().to_vec(), to: self.powStub.getExtent().to_vec() };
        let transformOut = |val: f64| self.transformOut(val, ScaleMapperDepth::OutOfBreak);
        let toPow = |tick: ScaleTick| {
            let brkPowResult = getScaleBreakHelper().and_then(|helper| {
                (helper.getTicksBreakOutwardTransform)(&transformOut, &tick, self.powStub.mapper.breaks())
            });
            match brkPowResult {
                Some((value, vBreak)) => ScaleTick { break_: Some(vBreak), ..ScaleTick::new(value) },
                None => ScaleTick::new(logScalePowTick(tick.value, self.base, Some(&lookup))),
            }
        };
        self.intervalStub.getTicks(opt).into_iter().map(toPow).collect()
    }

    pub(super) fn normalize(&self, val: f64) -> f64 {
        self.intervalStub.mapper.normalize(logScaleLogTick(val, self.base))
    }

    pub(super) fn scale(&self, val: f64) -> f64 {
        // PENDING: Input `intervalStub.getExtent()` and `powStub.getExtent()` may
        // break monotonicity. Do not do it until real problems found.
        logScalePowTick(self.intervalStub.mapper.scale(val), self.base, None)
    }

    pub(super) fn transformIn(&self, val: f64, depth: ScaleMapperDepth) -> f64 {
        self.intervalStub.mapper.transformIn(logScaleLogTick(val, self.base), depth)
    }

    pub(super) fn transformOut(&self, val: f64, depth: ScaleMapperDepth) -> f64 {
        logScalePowTick(self.intervalStub.mapper.transformOut(val, depth), self.base, Some(&self._lookup.borrow()))
    }

    /// NOTICE: The caller should ensure `start` and `end` are both non-negative.
    pub(super) fn setExtent2(&self, kind: ScaleExtentKind, start: f64, end: f64) {
        if !isValidBoundsForExtent(start, end) || start <= 0.0 || end <= 0.0 {
            return;
        }
        let from = [logScaleLogTick(start, self.base), logScaleLogTick(end, self.base)];
        if kind == ScaleExtentKind::Effective {
            let mut lookup = self._lookup.borrow_mut();
            lookup.from[LOOKUP_IDX_EXTENT_START..=LOOKUP_IDX_EXTENT_END].copy_from_slice(&from);
            lookup.to[LOOKUP_IDX_EXTENT_START..=LOOKUP_IDX_EXTENT_END].copy_from_slice(&[start, end]);
        }
        self.powStub.mapper.setExtent2(kind, start, end);
        self.intervalStub.mapper.setExtent2(kind, from[0], from[1]);
    }
}
