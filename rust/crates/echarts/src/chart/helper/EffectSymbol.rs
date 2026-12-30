// Ported from echarts/src/chart/helper/EffectSymbol.ts — keep in sync with upstream
//! An effect symbol is a group with the symbol group and the ripple group in it. In upstream it is a subclass of
//! `Group`, here `EffectSymbol` has the methods and gets the group as `this`.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::graphic::Group;
use zrender::El;

use super::{Symbol, SymbolDrawSeriesScope, SymbolLike, SymbolOpts};
use crate::data::SeriesData;
use crate::model::SeriesModel;
use crate::util::states::{enterEmphasis, leaveEmphasis, toggleHoverEmphasis};
use crate::util::symbol::{createSymbol, normalizeSymbolOffset, normalizeSymbolSize};
use crate::util::types::getECElement;

#[derive(Clone, Default)]
struct RippleEffectCfg {
    /// 'emphasis' | 'render'
    showEffectOn: Value,
    rippleScale: f64,
    /// 'fill' | 'stroke'
    brushType: Value,
    period: f64,
    effectOffset: f64,
    z: f64,
    zlevel: f64,
    symbolType: Str,
    color: Value,
    rippleEffectColor: Value,
    rippleNumber: f64,
}

/// upstream: `_effectCfg` of `EffectSymbol`
#[derive(Default)]
struct EffectSymbolMembers {
    _effectCfg: RefCell<Option<RippleEffectCfg>>,
}

fn updateRipplePath(rippleGroup: &El, effectCfg: &RippleEffectCfg) {
    let color = effectCfg.rippleEffectColor.clone().or_falsy(effectCfg.color.clone());
    rippleGroup.eachChild(|ripplePath, _| {
        ripplePath.attr(&obj! {
            z: effectCfg.z,
            zlevel: effectCfg.zlevel,
            style: obj! {
                stroke: if effectCfg.brushType.is("stroke") { color.clone() } else { Value::Null },
                fill: if effectCfg.brushType.is("fill") { color.clone() } else { Value::Null }
            }
        });
    });
}

pub struct EffectSymbol;

impl EffectSymbol {
    pub fn new(data: &Rc<SeriesData>, idx: usize) -> El {
        let this = Group::new();

        let symbol = Symbol::new(data, idx, None, &SymbolOpts::default());
        let rippleGroup = Group::new();
        this.add(&symbol);
        this.add(&rippleGroup);

        EffectSymbol::updateData(&this, data, idx);
        this
    }

    pub fn stopEffectAnimation(this: &El) {
        this.childAt(1).expect("an effect symbol has a ripple group").removeAll();
    }

    fn startEffectAnimation(this: &El, effectCfg: &RippleEffectCfg) {
        let symbolType = &effectCfg.symbolType;
        let color = &effectCfg.color;
        let rippleNumber = effectCfg.rippleNumber;
        let rippleGroup = this.childAt(1).expect("an effect symbol has a ripple group");

        let mut i = 0.0;
        while i < rippleNumber {
            // If width/height are set too small (e.g., set to 1) on ios10
            // and macOS Sierra, a circle stroke become a rect, no matter what
            // the scale is set. So we set width/height as 2. See #4136.
            let ripplePath = createSymbol(symbolType, -1.0, -1.0, 2.0, 2.0, color, false);
            ripplePath.attr(&obj! {
                style: obj! { strokeNoScale: true },
                z2: 99.0,
                silent: true,
                scaleX: 0.5,
                scaleY: 0.5
            });

            let delay = -i / rippleNumber * effectCfg.period + effectCfg.effectOffset;
            ripplePath
                .animate("", true, false)
                .when(effectCfg.period, &obj! { scaleX: effectCfg.rippleScale / 2.0, scaleY: effectCfg.rippleScale / 2.0 }, None)
                .delay(delay)
                .start(None);
            ripplePath
                .animate("style", true, false)
                .when(effectCfg.period, &obj! { opacity: 0.0 }, None)
                .delay(delay)
                .start(None);

            rippleGroup.add(&ripplePath);
            i += 1.0;
        }

        updateRipplePath(&rippleGroup, effectCfg);
    }

    /// Update effect symbol
    fn updateEffectAnimation(this: &El, effectCfg: &RippleEffectCfg) {
        let members = this.inner::<EffectSymbolMembers>();
        let oldEffectCfg = members._effectCfg.borrow().clone().unwrap_or_default();
        let rippleGroup = this.childAt(1).expect("an effect symbol has a ripple group");

        // Must reinitialize effect if following configuration changed
        let difficultChanged = oldEffectCfg.symbolType != effectCfg.symbolType
            || oldEffectCfg.period != effectCfg.period
            || oldEffectCfg.rippleScale != effectCfg.rippleScale
            || oldEffectCfg.rippleNumber != effectCfg.rippleNumber;
        if difficultChanged {
            EffectSymbol::stopEffectAnimation(this);
            EffectSymbol::startEffectAnimation(this, effectCfg);
            return;
        }

        updateRipplePath(&rippleGroup, effectCfg);
    }

    /// Highlight symbol
    pub fn highlight(this: &El) {
        enterEmphasis(this, None);
    }

    /// Downplay symbol
    pub fn downplay(this: &El) {
        leaveEmphasis(this, None);
    }

    pub fn getSymbolType(this: &El) -> Option<Str> {
        let symbol = this.childAt(0);
        symbol.and_then(|symbol| Symbol::getSymbolType(&symbol))
    }

    /// Update symbol properties
    pub fn updateData(this: &El, data: &Rc<SeriesData>, idx: usize) {
        let Some(seriesModel) = data.hostModel.upgrade() else { return };

        Symbol::updateData(
            &this.childAt(0).expect("an effect symbol has a symbol"), data, idx, None, &SymbolOpts::default(),
        );

        let rippleGroup = this.childAt(1).expect("an effect symbol has a ripple group");
        let itemModel = data.getItemModel(idx);
        let symbolType = data.getItemVisual(idx, "symbol");
        let symbolSize = normalizeSymbolSize(&data.getItemVisual(idx, "symbolSize"));

        let symbolStyle = data.getItemVisual(idx, "style");
        let color = symbolStyle.get("fill").clone();
        let emphasisModel = itemModel.getModel("emphasis");

        {
            let mut transformable = rippleGroup.tfMut();
            transformable.scaleX = symbolSize[0];
            transformable.scaleY = symbolSize[1];
        }

        rippleGroup.traverse(&mut |ripplePath: &El| {
            ripplePath.setStyleValue("fill", color.clone());
            false
        });

        if let Some(symbolOffset) = normalizeSymbolOffset(&data.getItemVisual(idx, "symbolOffset"), symbolSize) {
            let mut transformable = rippleGroup.tfMut();
            transformable.x = symbolOffset[0];
            transformable.y = symbolOffset[1];
        }

        let symbolRotate = data.getItemVisual(idx, "symbolRotate");
        let rotation = symbolRotate.or_falsy(0.0).to_number() * PI / 180.0;
        rippleGroup.tfMut().rotation = if rotation.is_nan() { 0.0 } else { rotation };

        let effectCfg = RippleEffectCfg {
            showEffectOn: seriesModel.get("showEffectOn"),
            rippleScale: itemModel.get(["rippleEffect", "scale"]).to_number(),
            brushType: itemModel.get(["rippleEffect", "brushType"]),
            period: itemModel.get(["rippleEffect", "period"]).to_number() * 1000.0,
            effectOffset: idx as f64 / data.count() as f64,
            z: seriesModel.getShallow("z").or_falsy(0.0).to_number(),
            zlevel: seriesModel.getShallow("zlevel").or_falsy(0.0).to_number(),
            symbolType: Str::from(symbolType.to_js_string()),
            color,
            rippleEffectColor: itemModel.get(["rippleEffect", "color"]),
            rippleNumber: itemModel.get(["rippleEffect", "number"]).to_number(),
        };

        let members = this.inner::<EffectSymbolMembers>();
        if effectCfg.showEffectOn.is("render") {
            if members._effectCfg.borrow().is_some() {
                EffectSymbol::updateEffectAnimation(this, &effectCfg);
            } else {
                EffectSymbol::startEffectAnimation(this, &effectCfg);
            }

            *members._effectCfg.borrow_mut() = Some(effectCfg.clone());
        } else {
            // Not keep old effect config
            *members._effectCfg.borrow_mut() = None;

            EffectSymbol::stopEffectAnimation(this);

            let hoverEffectCfg = effectCfg.clone();
            *getECElement(this).onHoverStateChange.borrow_mut() = Some(Rc::new(move |el, toState| {
                if toState == "emphasis" {
                    if !hoverEffectCfg.showEffectOn.is("render") {
                        EffectSymbol::startEffectAnimation(el, &hoverEffectCfg);
                    }
                } else if toState == "normal" && !hoverEffectCfg.showEffectOn.is("render") {
                    EffectSymbol::stopEffectAnimation(el);
                }
            }));
        }

        *members._effectCfg.borrow_mut() = Some(effectCfg);

        toggleHoverEmphasis(
            this,
            &emphasisModel.get("focus"),
            &emphasisModel.get("blurScope"),
            emphasisModel.get("disabled").truthy(),
        );
    }

    pub fn fadeOut(cb: Rc<dyn Fn()>) {
        cb();
    }
}

impl SymbolLike for EffectSymbol {
    fn new(&self, data: &Rc<SeriesData>, idx: usize, _: Option<&SymbolDrawSeriesScope>, _: &SymbolOpts) -> El {
        EffectSymbol::new(data, idx)
    }
    fn updateData(&self, this: &El, data: &Rc<SeriesData>, idx: usize, _: Option<&SymbolDrawSeriesScope>, _: &SymbolOpts) {
        EffectSymbol::updateData(this, data, idx);
    }
    fn fadeOut(&self, _this: &El, cb: Rc<dyn Fn()>, _: &Rc<SeriesModel>) {
        EffectSymbol::fadeOut(cb);
    }
    fn getSymbolType(&self, this: &El) -> Option<Str> {
        EffectSymbol::getSymbolType(this)
    }
}
