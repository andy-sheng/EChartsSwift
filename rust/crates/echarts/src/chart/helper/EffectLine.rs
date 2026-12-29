// Ported from echarts/src/chart/helper/EffectLine.ts — keep in sync with upstream
//! Provide effect for line
//!
//! An effect line is a group with the line and the moving symbol in it. In upstream it is a subclass of `Group` with the
//! subclass `EffectPolyline`. Here `EffectLine` has the methods and gets the group as `this`, and what the subclass
//! overrides are the methods of `EffectLineClass`.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::curve as curveUtil;
use zrender::core::vector::{self as vec2, VectorArray};
use zrender::graphic::Group;
use zrender::El;

use super::line::pointsOfLayout;
use super::{Line, LineDrawSeriesScope, LineLike};
use crate::data::SeriesData;
use crate::model::Model;
use crate::util::symbol::{createSymbol, symbolPathSetColor};

/// upstream: the members of `ECSymbolOnEffectLine`. `__t` is a property of the element, because it is animated.
#[derive(Default)]
struct ECSymbolOnEffectLine {
    __lastT: Cell<Option<f64>>,
    __p1: Cell<VectorArray>,
    __p2: Cell<VectorArray>,
    __cp1: Cell<VectorArray>,
}

pub(super) fn symbolT(symbol: &El) -> f64 {
    symbol.getProp("__t").to_number()
}

/// upstream: the private members of `EffectLine`
#[derive(Default)]
struct EffectLineMembers {
    _symbolType: RefCell<Value>,

    _period: Cell<Option<f64>>,

    _loop: RefCell<Value>,

    _roundTrip: RefCell<Value>,

    _symbolScale: Cell<[f64; 2]>,
}

/// What a subclass of `EffectLine` overrides. `line()` is the class of the line that `createLine` creates.
pub(super) trait EffectLineClass {
    fn line(&self) -> &'static dyn LineLike;
    fn _getLineLength(&self, this: &El, symbol: &El) -> f64;
    fn _updateAnimationPoints(&self, this: &El, symbol: &El, points: &[VectorArray]);
    fn _updateSymbolPosition(&self, this: &El, symbol: &El);
}

pub struct EffectLine;

impl EffectLine {
    pub(super) fn new(
        class: &'static dyn EffectLineClass, lineData: &Rc<SeriesData>, idx: usize,
        seriesScope: Option<&LineDrawSeriesScope>,
    ) -> El {
        let this = Group::new();
        this.add(&class.line().new(lineData, idx, seriesScope));

        EffectLine::_updateEffectSymbol(&this, class, lineData, idx);
        this
    }

    fn _updateEffectSymbol(this: &El, class: &'static dyn EffectLineClass, lineData: &Rc<SeriesData>, idx: usize) {
        let members = this.inner::<EffectLineMembers>();
        let itemModel = lineData.getItemModel(idx);
        let effectModel = itemModel.getModel("effect");
        let size = effectModel.get("symbolSize");
        let symbolType = effectModel.get("symbol");
        let size = if size.is_array() { [0, 1].map(|i| size.at(i).to_number()) } else { [size.to_number(); 2] };

        let lineStyle = lineData.getItemVisual(idx, "style");
        let color = effectModel.get("color").or_falsy(lineStyle.get("stroke").clone());
        let mut symbol = this.childAt(1);

        if !members._symbolType.borrow().strict_eq(&symbolType) {
            // Remove previous
            if let Some(symbol) = symbol {
                this.remove(&symbol);
            }

            let created = createSymbol(&symbolType.to_js_string(), -0.5, -0.5, 1.0, 1.0, &color, false);
            created.z2.set(100.0);
            created.culling.set(true);

            this.add(&created);
            symbol = Some(created);
        }

        // Symbol may be removed if loop is false
        let Some(symbol) = symbol else { return };

        // Shadow color is same with color in default
        symbol.setStyleValue("shadowColor", color.clone());
        symbol.setStyle(&effectModel.getItemStyle(&["color"], None));

        {
            let mut transformable = symbol.tfMut();
            [transformable.scaleX, transformable.scaleY] = size;
        }

        symbolPathSetColor(&symbol, &color, &Value::Undefined);

        members._symbolType.replace(symbolType);
        members._symbolScale.set(size);

        EffectLine::_updateEffectAnimation(this, class, lineData, &effectModel, idx);
    }

    fn _updateEffectAnimation(
        this: &El, class: &'static dyn EffectLineClass, lineData: &Rc<SeriesData>, effectModel: &Model, idx: usize,
    ) {
        let Some(symbol) = this.childAt(1) else { return };
        let members = this.inner::<EffectLineMembers>();

        let points = pointsOfLayout(&lineData.getItemLayout(idx));

        let mut period = effectModel.get("period").to_number() * 1000.0;
        let loop_ = effectModel.get("loop");
        let roundTrip = effectModel.get("roundTrip");
        let constantSpeed = effectModel.get("constantSpeed").to_number();
        let delayExpr = effectModel.get("delay");

        // Ignore when updating
        symbol.ignore.set(true);

        class._updateAnimationPoints(this, &symbol, &points);

        if constantSpeed > 0.0 {
            period = class._getLineLength(this, &symbol) / constantSpeed * 1000.0;
        }

        if members._period.get() != Some(period)
            || !loop_.strict_eq(&members._loop.borrow())
            || !roundTrip.strict_eq(&members._roundTrip.borrow())
        {
            symbol.stopAnimation(None, false);
            let mut delayNum = match &delayExpr {
                Value::Undefined | Value::Null => idx as f64 / lineData.count() as f64 * period / 3.0,
                Value::Func(delayExpr) => (delayExpr.0)(&[idx.into()]).to_number(),
                delayExpr => delayExpr.to_number(),
            };
            let t = symbolT(&symbol);
            if t > 0.0 {
                delayNum = -period * t;
            }

            EffectLine::_animateSymbol(this, class, &symbol, period, delayNum, loop_.truthy(), roundTrip.truthy());
        }

        members._period.set(Some(period));
        members._loop.replace(loop_);
        members._roundTrip.replace(roundTrip);
    }

    fn _animateSymbol(
        this: &El, class: &'static dyn EffectLineClass, symbol: &El, period: f64, delayNum: f64, loop_: bool,
        roundTrip: bool,
    ) {
        if period > 0.0 {
            symbol.setProp("__t", 0.0.into());
            let weak = [Rc::downgrade(this), Rc::downgrade(symbol)];
            let both = move || Some((weak[0].upgrade()?, weak[1].upgrade()?));
            let bothWhenDone = both.clone();
            let animator = symbol.animate("", loop_, false);
            animator
                .when(
                    if roundTrip { period * 2.0 } else { period },
                    &obj! { __t: if roundTrip { 2.0 } else { 1.0 } },
                    None,
                )
                .delay(delayNum)
                .during(move |_| {
                    if let Some((this, symbol)) = both() {
                        class._updateSymbolPosition(&this, &symbol);
                    }
                });
            if !loop_ {
                animator.done(move || {
                    if let Some((this, symbol)) = bothWhenDone() {
                        this.remove(&symbol);
                    }
                });
            }
            animator.start(None);
        }
    }

    pub(super) fn updateData(
        this: &El, class: &'static dyn EffectLineClass, lineData: &Rc<SeriesData>, idx: usize,
        seriesScope: Option<&LineDrawSeriesScope>,
    ) {
        class.line().updateData(&EffectLine::line(this), lineData, idx, seriesScope);
        EffectLine::_updateEffectSymbol(this, class, lineData, idx);
    }

    fn line(this: &El) -> El {
        this.childAt(0).expect("an effect line has a line")
    }

    pub(super) fn updateLayout(this: &El, class: &'static dyn EffectLineClass, lineData: &Rc<SeriesData>, idx: usize) {
        class.line().updateLayout(&EffectLine::line(this), lineData, idx);

        let effectModel = lineData.getItemModel(idx).getModel("effect");
        EffectLine::_updateEffectAnimation(this, class, lineData, &effectModel, idx);
    }
}

impl EffectLineClass for EffectLine {
    fn line(&self) -> &'static dyn LineLike {
        &Line
    }

    fn _getLineLength(&self, _this: &El, symbol: &El) -> f64 {
        let points = symbol.inner::<ECSymbolOnEffectLine>();
        // Not so accurate
        vec2::distance(points.__p1.get(), points.__cp1.get()) + vec2::distance(points.__cp1.get(), points.__p2.get())
    }

    fn _updateAnimationPoints(&self, _this: &El, symbol: &El, points: &[VectorArray]) {
        let [p1, p2] = [0, 1].map(|i| points.get(i).copied().unwrap_or([f64::NAN; 2]));
        let members = symbol.inner::<ECSymbolOnEffectLine>();
        members.__p1.set(p1);
        members.__p2.set(p2);
        members.__cp1.set(points.get(2).copied().unwrap_or([(p1[0] + p2[0]) / 2.0, (p1[1] + p2[1]) / 2.0]));
    }

    fn _updateSymbolPosition(&self, this: &El, symbol: &El) {
        let members = this.inner::<EffectLineMembers>();
        let points = symbol.inner::<ECSymbolOnEffectLine>();
        let p1 = points.__p1.get();
        let p2 = points.__p2.get();
        let cp1 = points.__cp1.get();
        let symbolT = symbolT(symbol);
        let t = if symbolT <= 1.0 { symbolT } else { 2.0 - symbolT };
        let lastPos = {
            let transformable = symbol.tf();
            [transformable.x, transformable.y]
        };
        let quadraticAt = curveUtil::quadraticAt;
        let quadraticDerivativeAt = curveUtil::quadraticDerivativeAt;
        let mut pos = [quadraticAt(p1[0], cp1[0], p2[0], t), quadraticAt(p1[1], cp1[1], p2[1], t)];

        // Tangent
        let [tx, ty] = [0, 1].map(|dim| {
            if symbolT <= 1.0 {
                quadraticDerivativeAt(p1[dim], cp1[dim], p2[dim], t)
            } else {
                quadraticDerivativeAt(p2[dim], cp1[dim], p1[dim], 1.0 - t)
            }
        });

        let mut transformable = symbol.tfMut();
        transformable.rotation = -ty.atan2(tx) - PI / 2.0;
        // enable continuity trail for 'line', 'rect', 'roundRect' symbolType
        if matches!(members._symbolType.borrow().as_str(), Some("line" | "rect" | "roundRect")) {
            let lastT = points.__lastT.get();
            if lastT.is_some_and(|lastT| lastT < symbolT) {
                transformable.scaleY = vec2::distance(lastPos, pos) * 1.05;
                // make sure the last segment render within endPoint
                if t == 1.0 {
                    pos[0] = lastPos[0] + (pos[0] - lastPos[0]) / 2.0;
                    pos[1] = lastPos[1] + (pos[1] - lastPos[1]) / 2.0;
                }
            } else if lastT == Some(1.0) {
                // After first loop, symbol.__t does NOT start with 0, so connect p1 to pos directly.
                transformable.scaleY = 2.0 * vec2::distance(p1, pos);
            } else {
                transformable.scaleY = members._symbolScale.get()[1];
            }
        }
        points.__lastT.set(Some(symbolT));
        symbol.ignore.set(false);
        [transformable.x, transformable.y] = pos;
    }
}

impl LineLike for EffectLine {
    fn new(&self, data: &Rc<SeriesData>, idx: usize, scope: Option<&LineDrawSeriesScope>) -> El {
        EffectLine::new(&EffectLine, data, idx, scope)
    }
    fn updateData(&self, this: &El, data: &Rc<SeriesData>, idx: usize, scope: Option<&LineDrawSeriesScope>) {
        EffectLine::updateData(this, &EffectLine, data, idx, scope);
    }
    fn updateLayout(&self, this: &El, data: &Rc<SeriesData>, idx: usize) {
        EffectLine::updateLayout(this, &EffectLine, data, idx);
    }
}
