// Ported from echarts/src/chart/helper/EffectPolyline.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use zrender::core::vector::{self as vec2, VectorArray};
use zrender::El;

use super::effect_line::{symbolT, EffectLineClass};
use super::{EffectLine, LineDrawSeriesScope, LineLike, Polyline};
use crate::data::SeriesData;

/// upstream: the private members of `EffectPolyline`
#[derive(Default)]
struct EffectPolylineMembers {
    _lastFrame: Cell<usize>,
    _lastFramePercent: Cell<f64>,
    _length: Cell<f64>,

    _points: RefCell<Vec<VectorArray>>,
    _offsets: RefCell<Vec<f64>>,
}

pub struct EffectPolyline;

impl EffectLineClass for EffectPolyline {
    fn line(&self) -> &'static dyn LineLike {
        &Polyline
    }

    fn _updateAnimationPoints(&self, this: &El, _symbol: &El, points: &[VectorArray]) {
        let members = this.inner::<EffectPolylineMembers>();
        members._points.replace(points.to_vec());
        let mut accLenArr = vec![0.0];
        let mut len = 0.0;
        for i in 1..points.len() {
            let p1 = points[i - 1];
            let p2 = points[i];
            len += vec2::distance(p1, p2);
            accLenArr.push(len);
        }
        if len == 0.0 {
            members._length.set(0.0);
            return;
        }

        for accLen in &mut accLenArr {
            *accLen /= len;
        }
        members._offsets.replace(accLenArr);
        members._length.set(len);
    }

    fn _getLineLength(&self, this: &El, _symbol: &El) -> f64 {
        this.inner::<EffectPolylineMembers>()._length.get()
    }

    fn _updateSymbolPosition(&self, this: &El, symbol: &El) {
        let members = this.inner::<EffectPolylineMembers>();
        let symbolT = symbolT(symbol);
        let t = if symbolT <= 1.0 { symbolT } else { 2.0 - symbolT };
        let points = members._points.borrow();
        let offsets = members._offsets.borrow();
        let len = points.len();

        if offsets.is_empty() || len < 2 {
            // Has length 0
            return;
        }
        // The offsets are from the points before, if the points have length 0 now.
        let offsetAt = |frame: usize| offsets.get(frame).copied().unwrap_or(f64::NAN);

        let lastFrame = members._lastFrame.get();
        let mut frame;

        if t < members._lastFramePercent.get() {
            // Start from the next frame
            // PENDING start from lastFrame ?
            let start = (lastFrame + 1).min(len - 1);
            frame = start;
            while frame > 0 {
                if offsetAt(frame) <= t {
                    break;
                }
                frame -= 1;
            }
            // PENDING really need to do this ?
            frame = frame.min(len - 2);
        } else {
            frame = lastFrame;
            while frame < len {
                if offsetAt(frame) > t {
                    break;
                }
                frame += 1;
            }
            frame = frame.saturating_sub(1).min(len - 2);
        }

        let p = (t - offsetAt(frame)) / (offsetAt(frame + 1) - offsetAt(frame));
        let p0 = points[frame];
        let p1 = points[frame + 1];

        let [tx, ty] = if symbolT <= 1.0 { vec2::sub(p1, p0) } else { vec2::sub(p0, p1) };
        {
            let mut transformable = symbol.tfMut();
            transformable.x = p0[0] * (1.0 - p) + p * p1[0];
            transformable.y = p0[1] * (1.0 - p) + p * p1[1];
            transformable.rotation = -ty.atan2(tx) - PI / 2.0;
        }

        members._lastFrame.set(frame);
        members._lastFramePercent.set(t);

        symbol.ignore.set(false);
    }
}

impl LineLike for EffectPolyline {
    fn new(&self, data: &Rc<SeriesData>, idx: usize, scope: Option<&LineDrawSeriesScope>) -> El {
        EffectLine::new(&EffectPolyline, data, idx, scope)
    }
    fn updateData(&self, this: &El, data: &Rc<SeriesData>, idx: usize, scope: Option<&LineDrawSeriesScope>) {
        EffectLine::updateData(this, &EffectPolyline, data, idx, scope);
    }
    fn updateLayout(&self, this: &El, data: &Rc<SeriesData>, idx: usize) {
        EffectLine::updateLayout(this, &EffectPolyline, data, idx);
    }
}
