// Ported from echarts/src/chart/helper/Symbol.ts — keep in sync with upstream
//! A symbol is a group with one path in it. In upstream it is a subclass of `Group`, here `Symbol` has the methods and
//! gets the group as `this`.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::jsMath::max as mathMax;
use zrender::graphic::Group;
use zrender::element::Draggable;
use zrender::El;

use super::labelHelper::getDefaultLabel;
use super::SymbolDrawSeriesScope;
use crate::animation::basicTransition::{
    initProps, removeElement, saveOldStyle, updateProps, AnimatableModel, AnimateOrSetPropsOption,
};
use crate::data::SeriesData;
use crate::label::labelStyle::{
    getLabelStatesModels, seriesLabelFetcher, setLabelStyle, DefaultText, SetLabelStyleOpt, TextCommonParams,
};
use crate::util::innerStore::getECData;
use crate::util::states::{enterEmphasis, leaveEmphasis, toggleHoverEmphasis};
use crate::util::symbol::{createSymbol, normalizeSymbolOffset, normalizeSymbolSize, symbolPathSetColor};

#[derive(Clone, Default)]
pub struct SymbolOpts {
    pub disableAnimation: bool,

    pub useNameLabel: bool,
    pub symbolInnerColor: Value,
}

#[derive(Clone, Default)]
pub struct FadeOutOpt {
    pub fadeLabel: bool,
    /// `AnimationOption`
    pub animation: Option<Object>,
}

#[derive(Default)]
struct SymbolMembers {
    _symbolType: RefCell<Option<Str>>,

    // Original scale
    _sizeX: Cell<f64>,
    _sizeY: Cell<f64>,

    _z2: Cell<Option<f64>>,
}

pub struct Symbol;

impl Symbol {
    pub fn new(
        data: &Rc<SeriesData>, idx: usize, seriesScope: Option<&SymbolDrawSeriesScope>, opts: &SymbolOpts,
    ) -> El {
        let this = Group::new();
        Symbol::updateData(&this, data, idx, seriesScope, opts);
        this
    }

    fn _createSymbol(this: &El, symbolType: &Str, symbolSize: [f64; 2], z2: &Value, keepAspect: bool) {
        // Remove paths created before
        this.removeAll();

        // let symbolPath = createSymbol(
        //     symbolType, -0.5, -0.5, 1, 1, color
        // );
        // If width/height are set too small (e.g., set to 1) on ios10
        // and macOS Sierra, a circle stroke become a rect, no matter what
        // the scale is set. So we set width/height as 2. See #4150.
        let symbolPath = createSymbol(symbolType, -1.0, -1.0, 2.0, 2.0, &Value::Null, keepAspect);

        symbolPath.attr(&obj! {
            z2: z2.clone().or(100.0),
            culling: true,
            scaleX: symbolSize[0] / 2.0,
            scaleY: symbolSize[1] / 2.0
        });
        // Rewrite drift method
        *symbolPath.onDrift.borrow_mut() = Some(Rc::new(driftSymbol));

        *this.inner::<SymbolMembers>()._symbolType.borrow_mut() = Some(symbolType.clone());

        this.add(&symbolPath);
    }

    /// Stop animation
    pub fn stopSymbolAnimation(this: &El, toLastFrame: bool) {
        Symbol::getSymbolPath(this).stopAnimation(None, toLastFrame);
    }

    /// None if the element is not a symbol
    pub fn getSymbolType(this: &El) -> Option<Str> {
        this.tryInner::<SymbolMembers>()?._symbolType.borrow().clone()
    }

    /// FIXME:
    /// Caution: This method breaks the encapsulation of this module,
    /// but it indeed brings convenience. So do not use the method
    /// unless you detailedly know all the implements of `Symbol`,
    /// especially animation.
    ///
    /// Get symbol path element.
    pub fn getSymbolPath(this: &El) -> El {
        this.childAt(0).expect("a symbol has a path")
    }

    /// Highlight symbol
    pub fn highlight(this: &El) {
        enterEmphasis(&Symbol::getSymbolPath(this), None);
    }

    /// Downplay symbol
    pub fn downplay(this: &El) {
        leaveEmphasis(&Symbol::getSymbolPath(this), None);
    }

    pub fn setZ(this: &El, zlevel: f64, z: f64) {
        let symbolPath = Symbol::getSymbolPath(this);
        symbolPath.zlevel.set(zlevel);
        symbolPath.z.set(z);
    }

    pub fn setDraggable(this: &El, draggable: bool, hasCursorOption: bool) {
        let symbolPath = Symbol::getSymbolPath(this);
        symbolPath.draggable.set(if draggable { Draggable::Yes } else { Draggable::No });
        if !hasCursorOption && draggable {
            symbolPath.cursor.replace("move".into());
        }
    }

    /// Update symbol properties
    pub fn updateData(
        this: &El, data: &Rc<SeriesData>, idx: usize, seriesScope: Option<&SymbolDrawSeriesScope>, opts: &SymbolOpts,
    ) {
        this.silent.set(false);

        let symbolType = match data.getItemVisual(idx, "symbol") {
            Value::Str(symbolType) if !symbolType.is_empty() => symbolType,
            _ => "circle".into(),
        };
        let Some(seriesModel) = data.hostModel.upgrade() else { return };
        let symbolSize = Symbol::getSymbolSize(data, idx);
        let z2 = Symbol::getSymbolZ2(data, idx);
        let members = this.inner::<SymbolMembers>();
        let isInit = members._symbolType.borrow().as_ref() != Some(&symbolType);
        let disableAnimation = opts.disableAnimation;

        if isInit {
            let keepAspect = data.getItemVisual(idx, "symbolKeepAspect").truthy();
            Symbol::_createSymbol(this, &symbolType, symbolSize, &z2, keepAspect);
        } else {
            let symbolPath = Symbol::getSymbolPath(this);
            symbolPath.silent.set(false);
            let target = obj! { scaleX: symbolSize[0] / 2.0, scaleY: symbolSize[1] / 2.0 };
            if disableAnimation {
                symbolPath.attr(&target);
            } else {
                updateProps(&symbolPath, &target, &seriesModel, idx);
            }

            saveOldStyle(&symbolPath);
        }

        Symbol::_updateCommon(this, data, idx, symbolSize, seriesScope, opts);

        let symbolPath = Symbol::getSymbolPath(this);
        if isInit && !disableAnimation {
            let target = obj! {
                scaleX: members._sizeX.get(),
                scaleY: members._sizeY.get(),
                // Always fadeIn. Because it has fadeOut animation when symbol is removed..
                style: obj! { opacity: symbolPath.styleValue("opacity") }
            };
            {
                let mut transformable = symbolPath.tfMut();
                transformable.scaleX = 0.0;
                transformable.scaleY = 0.0;
            }
            symbolPath.setStyleValue("opacity", 0.0);
            initProps(&symbolPath, &target, &seriesModel, idx);
        }

        if disableAnimation {
            // Must stop leave transition manually if don't call initProps or updateProps.
            symbolPath.stopAnimation(Some("leave"), false);
        }
    }

    fn _updateCommon(
        this: &El, data: &Rc<SeriesData>, idx: usize, symbolSize: [f64; 2],
        seriesScope: Option<&SymbolDrawSeriesScope>, opts: &SymbolOpts,
    ) {
        let symbolPath = Symbol::getSymbolPath(this);
        let Some(seriesModel) = data.hostModel.upgrade() else { return };

        let ofItem;
        let scope = match seriesScope {
            Some(seriesScope) if !data.hasItemOption.get() => seriesScope,
            _ => {
                let itemModel = seriesScope
                    .and_then(|seriesScope| seriesScope.itemModel.clone())
                    .unwrap_or_else(|| data.getItemModel(idx));
                let emphasisModel = itemModel.getModel("emphasis");

                ofItem = SymbolDrawSeriesScope {
                    emphasisItemStyle: emphasisModel.getModel("itemStyle").getItemStyle(&[], None),
                    selectItemStyle: itemModel.getModel(["select", "itemStyle"]).getItemStyle(&[], None),
                    blurItemStyle: itemModel.getModel(["blur", "itemStyle"]).getItemStyle(&[], None),

                    focus: emphasisModel.get("focus"),
                    blurScope: emphasisModel.get("blurScope"),
                    emphasisDisabled: emphasisModel.get("disabled").truthy(),

                    labelStatesModels: getLabelStatesModels(&itemModel, "label"),

                    hoverScale: emphasisModel.getShallow("scale"),
                    cursorStyle: itemModel.getShallow("cursor"),
                    itemModel: None,
                };
                &ofItem
            }
        };

        let number = |value: f64| if value.is_nan() { 0.0 } else { value };
        let symbolRotate = data.getItemVisual(idx, "symbolRotate").or_falsy(0.0).to_number();
        symbolPath.attr(&obj! { rotation: number(symbolRotate * PI / 180.0) });

        if let Some(symbolOffset) = normalizeSymbolOffset(&data.getItemVisual(idx, "symbolOffset"), symbolSize) {
            let mut transformable = symbolPath.tfMut();
            transformable.x = symbolOffset[0];
            transformable.y = symbolOffset[1];
        }

        if scope.cursorStyle.truthy() {
            symbolPath.attr(&obj! { cursor: scope.cursorStyle.clone() });
        }

        let symbolStyle = data.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default();
        let visualColor = symbolStyle.at("fill").clone();

        if symbolPath.asPath().is_none() {
            // TODO other properties like x, y ?
            let mut style: Object = ["image", "x", "y", "width", "height"]
                .into_iter()
                .map(|key| (key, symbolPath.style().at(key).clone()))
                .collect();
            style.extend(&symbolStyle);
            symbolPath.useStyle(style);
        } else {
            // upstream: fill and stroke will be swapped if it's empty (`__isEmptyBrush`).
            // So we cloned a new style to avoid it affecting the original style in visual storage.
            symbolPath.useStyle(symbolStyle.clone());
            // Disable decal because symbol scale will been applied on the decal.
            symbolPath.setStyleValue("decal", Value::Null);
            symbolPathSetColor(&symbolPath, &visualColor, &opts.symbolInnerColor);
            symbolPath.setStyleValue("strokeNoScale", true);
        }

        let members = this.inner::<SymbolMembers>();
        let liftZ = data.getItemVisual(idx, "liftZ");
        let z2Origin = members._z2.get();
        if !liftZ.is_nullish() {
            if z2Origin.is_none() {
                members._z2.set(Some(symbolPath.z2.get()));
                symbolPath.z2.set(symbolPath.z2.get() + liftZ.to_number());
            }
        } else if let Some(z2Origin) = z2Origin {
            symbolPath.z2.set(z2Origin);
            members._z2.set(None);
        }

        let useNameLabel = opts.useNameLabel;

        // Do not execute util needed.
        let getLabelDefaultText = {
            let data = data.clone();
            move |_: Option<&Value>| if useNameLabel { data.getName(idx).into() } else { getDefaultLabel(&data, idx) }
        };
        setLabelStyle(
            &symbolPath,
            &scope.labelStatesModels,
            &SetLabelStyleOpt {
                common: TextCommonParams {
                    inheritColor: visualColor,
                    defaultOpacity: symbolStyle.at("opacity").as_f64(),
                    ..TextCommonParams::default()
                },
                labelFetcher: Some(seriesLabelFetcher(&seriesModel)),
                labelDataIndex: idx,
                defaultText: DefaultText::Func(Rc::new(getLabelDefaultText)),
                ..SetLabelStyleOpt::default()
            },
            None,
        );

        let [sizeX, sizeY] = symbolSize.map(|size| size / 2.0);
        members._sizeX.set(sizeX);
        members._sizeY.set(sizeY);

        symbolPath.ensureState("select", |state| state.set("style", scope.selectItemStyle.clone()));
        symbolPath.ensureState("blur", |state| state.set("style", scope.blurItemStyle.clone()));

        // null / undefined / true means to use default strategy.
        // 0 / false / negative number / NaN / Infinity means no scale.
        let hoverScale = &scope.hoverScale;
        let scaleRatio = if hoverScale.is_nullish() || hoverScale.as_bool() == Some(true) {
            mathMax(1.1, 3.0 / sizeY)
        } else {
            // PENDING: restrict hoverScale > 1? It seems unreasonable to scale down
            Some(hoverScale.to_number()).filter(|hoverScale| hoverScale.is_finite() && *hoverScale > 0.0).unwrap_or(1.0)
        };
        symbolPath.ensureState("emphasis", |emphasisState| {
            emphasisState.set("style", scope.emphasisItemStyle.clone());
            // always set scale to allow resetting
            emphasisState.set("scaleX", sizeX * scaleRatio);
            emphasisState.set("scaleY", sizeY * scaleRatio);
        });

        Symbol::setSymbolScale(this, 1.0);

        toggleHoverEmphasis(this, &scope.focus, &scope.blurScope, scope.emphasisDisabled);
    }

    pub fn setSymbolScale(this: &El, scale: f64) {
        let mut transformable = this.tfMut();
        transformable.scaleX = scale;
        transformable.scaleY = scale;
    }

    pub fn fadeOut(this: &El, cb: Rc<dyn Fn()>, seriesModel: &dyn AnimatableModel, opt: FadeOutOpt) {
        let symbolPath = Symbol::getSymbolPath(this);
        let dataIndex = getECData(this).borrow().dataIndex;
        // Avoid mistaken hover when fading out
        this.silent.set(true);
        symbolPath.silent.set(true);
        // Not show text when animating
        if opt.fadeLabel {
            if let Some(textContent) = symbolPath.getTextContent() {
                let path = Rc::downgrade(&symbolPath);
                let removeTextContent = move || {
                    if let Some(symbolPath) = path.upgrade() {
                        symbolPath.removeTextContent();
                    }
                };
                removeElement(
                    &textContent,
                    &obj! { style: obj! { opacity: 0.0 } },
                    seriesModel,
                    AnimateOrSetPropsOption {
                        dataIndex,
                        removeOpt: opt.animation.clone(),
                        cb: Some(Rc::new(removeTextContent)),
                        ..Default::default()
                    },
                );
            }
        } else {
            symbolPath.removeTextContent();
        }

        removeElement(
            &symbolPath,
            &obj! { style: obj! { opacity: 0.0 }, scaleX: 0.0, scaleY: 0.0 },
            seriesModel,
            AnimateOrSetPropsOption { dataIndex, cb: Some(cb), removeOpt: opt.animation, ..Default::default() },
        );
    }

    pub fn getSymbolSize(data: &SeriesData, idx: usize) -> [f64; 2] {
        normalizeSymbolSize(&data.getItemVisual(idx, "symbolSize"))
    }

    pub fn getSymbolZ2(data: &SeriesData, idx: usize) -> Value {
        data.getItemVisual(idx, "z2")
    }
}

fn driftSymbol(this: &El, dx: f64, dy: f64) {
    if let Some(parent) = this.parent() {
        parent.drift(dx, dy);
    }
}
