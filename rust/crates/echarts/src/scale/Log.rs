// Ported from echarts/src/scale/Log.ts — keep in sync with upstream

use std::cell::Cell;

use super::helper::{logScaleLogTick, logScalePowTick, Lookup};
use super::{IntervalScale, ScaleExtentKind, ScaleGetTicksOpt, ScaleTick};
use crate::util::model::isValidBoundsForExtent;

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

    _lookup: Cell<Lookup>,
}

impl LogScale {
    /// @param logBase 10 if it is `None`
    pub fn new(logBase: Option<f64>) -> LogScale {
        LogScale {
            base: logBase.filter(|base| *base != 0.0 && !base.is_nan()).unwrap_or(10.0),
            powStub: IntervalScale::default(),
            intervalStub: IntervalScale::default(),
            _lookup: Cell::new(Lookup { from: [f64::NAN; 2], to: [f64::NAN; 2] }),
        }
    }

    pub(super) fn getTicks(&self, opt: ScaleGetTicksOpt) -> Vec<ScaleTick> {
        let lookup = Lookup { from: self.intervalStub.mapper.getExtent(), to: self.powStub.mapper.getExtent() };
        let ticks = self.intervalStub.getTicks(opt).into_iter();
        ticks.map(|tick| ScaleTick::new(logScalePowTick(tick.value, self.base, Some(&lookup)))).collect()
    }

    pub(super) fn normalize(&self, val: f64) -> f64 {
        self.intervalStub.mapper.normalize(logScaleLogTick(val, self.base))
    }

    pub(super) fn scale(&self, val: f64) -> f64 {
        // PENDING: Input `intervalStub.getExtent()` and `powStub.getExtent()` may
        // break monotonicity. Do not do it until real problems found.
        logScalePowTick(self.intervalStub.mapper.scale(val), self.base, None)
    }

    pub(super) fn transformIn(&self, val: f64) -> f64 {
        logScaleLogTick(val, self.base)
    }

    pub(super) fn transformOut(&self, val: f64) -> f64 {
        logScalePowTick(val, self.base, Some(&self._lookup.get()))
    }

    /// NOTICE: The caller should ensure `start` and `end` are both non-negative.
    pub(super) fn setExtent2(&self, kind: ScaleExtentKind, start: f64, end: f64) {
        if !isValidBoundsForExtent(start, end) || start <= 0.0 || end <= 0.0 {
            return;
        }
        let from = [logScaleLogTick(start, self.base), logScaleLogTick(end, self.base)];
        if kind == ScaleExtentKind::Effective {
            self._lookup.set(Lookup { from, to: [start, end] });
        }
        self.powStub.mapper.setExtent2(kind, start, end);
        self.intervalStub.mapper.setExtent2(kind, from[0], from[1]);
    }
}
