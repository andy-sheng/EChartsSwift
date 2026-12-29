// Ported from zrender/src/graphic/Displayable.ts — keep in sync with upstream
//! Base class of all displayable graphic objects
//!
//! In upstream a style is an object whose prototype has the default values. Here `Element::style` has only the own
//! members, and `styleValue` looks up the default of the others.

use super::constants::*;
use super::path::pathDefaultStyle;
use crate::core::jsMath::min as mathMin;
use crate::core::BoundingRect;
use crate::element::{ElementAnimateConfig, Element, Kind, StateChange};
use jsvalue::{obj, Object, Str, Value};
use std::cell::Ref;

/// upstream: `DEFAULT_COMMON_STYLE`
pub fn commonDefaultStyle(key: &str) -> Option<Value> {
    Some(match key {
        "shadowBlur" | "shadowOffsetX" | "shadowOffsetY" => 0.0.into(),
        "shadowColor" => "#000".into(),
        "opacity" => 1.0.into(),
        "blend" => "source-over".into(),
        _ => return None,
    })
}

/// upstream: `DEFAULT_COMMON_ANIMATION_PROPS.style`
pub fn commonAnimationStyleProp(key: &str) -> bool {
    matches!(key, "shadowBlur" | "shadowOffsetX" | "shadowOffsetY" | "shadowColor" | "opacity")
}

const PRIMARY_STATES_KEYS: [&str; 3] = ["z", "z2", "invisible"];

impl Element {
    /// The members of the style that somebody has set.
    pub fn style(&self) -> Ref<'_, Object> {
        self.style.borrow()
    }

    /// upstream: the prototype of the style
    fn defaultStyle(&self, key: &str) -> Option<Value> {
        match &self.kind {
            Kind::Path(_) => pathDefaultStyle(key),
            Kind::TSpan => super::tspan::tspanDefaultStyle(key),
            Kind::Image(_) => super::image::imageDefaultStyle(key),
            Kind::Text(_) | Kind::Group(_) | Kind::Incremental(_) => commonDefaultStyle(key),
        }
    }

    /// `style[key]`
    pub fn styleValue(&self, key: &str) -> Value {
        let own = self.style.borrow().get(key).cloned();
        own.or_else(|| self.defaultStyle(key)).unwrap_or_default()
    }

    /// The value of a member of a style that this element could have.
    pub fn valueOfStyle(&self, style: &Object, key: &str) -> Value {
        style.get(key).cloned().unwrap_or_else(|| self.defaultStyle(key).unwrap_or_default())
    }

    /// `style[key]` as a number. NaN if it is missing.
    pub fn styleNumber(&self, key: &str) -> f64 {
        self.styleValue(key).to_number()
    }

    pub fn shouldBePainted(
        &self, viewWidth: f64, viewHeight: f64, considerClipPath: bool, considerAncestors: bool,
    ) -> bool {
        let m = self.transform();
        if self.ignore.get()
            // Ignore invisible element
            || self.invisible.get()
            // Ignore transparent element
            || self.styleValue("opacity").as_f64() == Some(0.0)
            // Ignore culled element
            || (self.culling.get() && self.isDisplayableCulled(viewWidth, viewHeight))
            // Ignore scale 0 element, in some environment like node-canvas
            // Draw a scale 0 element can cause all following draw wrong
            // And setTransform with scale 0 will cause set back transform failed.
            || m.is_some_and(|m| (m[0] == 0.0 || m[0].is_nan()) && (m[3] == 0.0 || m[3].is_nan()))
        {
            return false;
        }

        if considerClipPath && self.__clipPaths.borrow().iter().any(|clipPath| clipPath.isZeroArea()) {
            return false;
        }

        if considerAncestors {
            let mut parent = self.parent();
            while let Some(current) = parent {
                if current.ignore.get() {
                    return false;
                }
                parent = current.parent();
            }
        }

        true
    }

    fn isDisplayableCulled(&self, width: f64, height: f64) -> bool {
        let mut rect = self.getBoundingRect();
        rect.applyTransform(self.transform().as_ref());
        let viewRect = BoundingRect::new(0.0, 0.0, width, height);
        !BoundingRect::intersect(&rect, &viewRect, None, &Default::default(), None)
    }

    /// If displayable element contain coord x, y
    pub fn contain(&self, x: f64, y: f64) -> bool {
        if let Some(result) = self.hooks().and_then(|h| h.contain(&self.el(), x, y)) {
            return result;
        }
        match &self.kind {
            Kind::Path(path) => self._pathContain(path, x, y),
            Kind::Incremental(data) => self._incrementalContain(data, x, y),
            _ => self.rectContain(x, y),
        }
    }

    /// If bounding rect of element contain coord x, y
    pub fn rectContain(&self, x: f64, y: f64) -> bool {
        let coord = self.tf().transformCoordToLocal(x, y);
        self.getBoundingRect().contain(coord[0], coord[1])
    }

    pub fn getPaintRect(&self) -> BoundingRect {
        if let (Some(rect), 0) = (self._paintRect.get(), self.__dirty.get()) {
            return rect;
        }
        let mut rect = self.getBoundingRect();
        rect.applyTransform(self.transform().as_ref());

        let number = |key: &str| Some(self.styleNumber(key)).filter(|n| !n.is_nan()).unwrap_or(0.0);
        let shadowSize = number("shadowBlur");
        let shadowOffsetX = number("shadowOffsetX");
        let shadowOffsetY = number("shadowOffsetY");

        if shadowSize != 0.0 || shadowOffsetX != 0.0 || shadowOffsetY != 0.0 {
            rect.width += shadowSize * 2.0 + shadowOffsetX.abs();
            rect.height += shadowSize * 2.0 + shadowOffsetY.abs();
            rect.x = mathMin(rect.x, rect.x + shadowOffsetX - shadowSize);
            rect.y = mathMin(rect.y, rect.y + shadowOffsetY - shadowSize);
        }

        // For the accuracy tolerance of text height or line joint point
        let tolerance = self.dirtyRectTolerance.get();
        if !rect.isZero() {
            rect.x = (rect.x - tolerance).floor();
            rect.y = (rect.y - tolerance).floor();
            rect.width = (rect.width + 1.0 + tolerance * 2.0).ceil();
            rect.height = (rect.height + 1.0 + tolerance * 2.0).ceil();
        }
        self._paintRect.set(Some(rect));
        rect
    }

    pub fn setPrevPaintRect(&self, paintRect: Option<BoundingRect>) {
        self._prevPaintRect.set(paintRect);
    }

    pub fn getPrevPaintRect(&self) -> Option<BoundingRect> {
        self._prevPaintRect.get()
    }

    /// `el.setStyle(obj)`
    pub fn setStyle(&self, obj: &Object) {
        self.style.borrow_mut().extend(obj);
        self.dirtyStyle(false);
    }

    /// `el.setStyle(key, value)`
    pub fn setStyleValue(&self, key: impl Into<Str>, value: impl Into<Value>) {
        self.style.borrow_mut().set(key, value);
        self.dirtyStyle(false);
    }

    /// upstream: `el.style.blend = blend`. It does not mark the element dirty.
    pub fn setBlend(&self, blend: &Value) {
        let mut style = self.style.borrow_mut();
        if !blend.is_nullish() {
            style.set("blend", blend.clone());
        } else if style.contains_key("blend") {
            style.remove("blend");
        }
    }

    pub fn dirtyStyle(&self, notRedraw: bool) {
        if !notRedraw {
            self.markRedraw();
        }
        self.addDirty(STYLE_CHANGED_BIT);
        // Clear bounding rect.
        self._rect.set(None);
    }

    /// Is style changed. Used with dirtyStyle.
    pub fn styleChanged(&self) -> bool {
        self.__dirty.get() & STYLE_CHANGED_BIT != 0
    }

    /// Mark style updated. Only useful when style is used for caching. Like in the text.
    pub fn styleUpdated(&self) {
        self.__dirty.set(self.__dirty.get() & !STYLE_CHANGED_BIT);
    }

    /// Replace style property.
    pub fn useStyle(&self, obj: Object) {
        // IncrementalDisplayable: Use an empty style
        // PENDING
        let obj = if matches!(self.kind, Kind::Incremental(_)) { Object::new() } else { obj };
        *self.style.borrow_mut() = obj;
        self._styleReplaced();
        self.dirtyStyle(false);
    }

    pub(crate) fn _displayableSaveToNormal(&self, toState: &Object, normalState: &mut Object) {
        if toState.at("style").truthy() && !normalState.at("style").truthy() {
            // Clone style object.
            // TODO: Only save changed style.
            normalState.set("style", self.style.borrow().clone());
        }

        for key in PRIMARY_STATES_KEYS {
            self._savePrimaryToNormal(toState, normalState, key);
        }
    }

    pub(crate) fn _applyDisplayableState(&self, change: &StateChange) {
        let StateChange { normalState, keepCurrentStates, .. } = *change;
        let needsRestoreToNormal = change.needsRestoreToNormal();
        let inHoverOnlyStyleChange = self.__inHover.get();

        // NOTE: `transition` has been garanteed `false` when `this.__inHover` is a truthy value.

        let normalStyle = || normalState.at("style").as_object().cloned();
        let mut targetStyle = None;
        if let Some(stateStyle) = change.member("style").as_object() {
            // Only animate changed properties.
            let base = match (&change.transition, keepCurrentStates) {
                (Some(_), true) => None,
                (None, true) => Some(self.style.borrow().clone()),
                (_, false) => Some(normalStyle().unwrap_or_default()),
            };
            targetStyle = Some(match base {
                None => stateStyle.clone(),
                Some(mut base) => {
                    self._mergeStyle(&mut base, stateStyle);
                    base
                }
            });
        } else if needsRestoreToNormal {
            targetStyle = normalStyle();
        }

        match (targetStyle, &change.transition) {
            // transition must be false if hoverLayer is used.
            (Some(targetStyle), Some(cfg)) => self._transitionStyle(change, targetStyle, cfg),
            (Some(targetStyle), None) if inHoverOnlyStyleChange => {
                *self.__hoverStyle.borrow_mut() = Some(targetStyle);
            }
            (Some(targetStyle), None) => {
                self.useStyle(targetStyle);
                self.__styleIsNormal.set(change.member("style").as_object().is_none());
            }
            (None, _) => {}
        }

        // Don't change z, z2 for element moved into hover layer.
        // It's not necessary and will cause paint list order changed.
        if !inHoverOnlyStyleChange {
            for key in PRIMARY_STATES_KEYS {
                let value = change.member(key);
                if !value.is_nullish() {
                    // Replace if it exist in target state
                    self.setProp(key, value.clone());
                } else if needsRestoreToNormal && !normalState.at(key).is_nullish() {
                    // Restore to normal state
                    self.setProp(key, normalState.at(key).clone());
                }
            }
        }
    }

    fn _transitionStyle(&self, change: &StateChange, mut targetStyle: Object, cfg: &ElementAnimateConfig) {
        // Clone a new style. Not affect the original one.
        let sourceStyle = self.style.borrow().clone();
        self._styleReplaced();

        if change.needsRestoreToNormal() {
            let mut style = Object::new();
            for (key, value) in sourceStyle.iter() {
                let default = self.defaultStyle(key);
                // Not use `key == null` because == null may means no stroke/fill.
                if targetStyle.contains_key(key) || default.is_some() {
                    // Pick out from prototype. Or the property won't be animated.
                    if let (false, Some(default)) = (targetStyle.contains_key(key), default) {
                        targetStyle.set(key.clone(), default);
                    }
                    // Omit the property has no default value.
                    style.set(key.clone(), value.clone());
                }
            }
            *self.style.borrow_mut() = style;
        }

        // If states is switched twice in ONE FRAME, for example:
        // one property(for example shadowBlur) changed from default value to a specifed value,
        // then switched back in immediately. this.style may don't set this property yet when switching back.
        // It won't treat it as an changed property when switching back. And it won't be animated.
        // So here we make sure the properties will be animated from default value to a specifed value are set.
        for key in targetStyle.keys() {
            let value = self.styleValue(key);
            self.style.borrow_mut().set(key.clone(), value);
        }

        let animates = |topKey: &str, key: &str| topKey == "style" && self.animatesStyle(key);
        self._transitionState(change.stateName, &obj! { style: targetStyle }, cfg, Some(&animates));
    }

    /// upstream: `getAnimationStyleProps().style[key]`
    pub fn animatesStyle(&self, key: &str) -> bool {
        match &self.kind {
            Kind::Path(_) => super::path::pathAnimationStyleProp(key),
            Kind::Image(_) => super::image::imageAnimationStyleProp(key),
            Kind::Text(_) => super::text::textAnimationStyleProp(key),
            _ => commonAnimationStyleProp(key),
        }
    }

    pub(crate) fn _mergeStyle(&self, targetStyle: &mut Object, sourceStyle: &Object) {
        if let Kind::Text(_) = &self.kind {
            super::text::mergeTextStyle(targetStyle, sourceStyle);
        } else {
            targetStyle.extend(sourceStyle);
        }
    }

    /// Whether the clip path or the path has nothing inside.
    pub fn isZeroArea(&self) -> bool {
        if let Kind::Path(path) = &self.kind { path.shape.borrow().isZeroArea() } else { false }
    }

    /// Of a path or a text.
    pub fn hasStroke(&self) -> bool {
        let stroke = self.styleValue("stroke");
        !(stroke.is_nullish() || stroke.is("none")) && self.styleNumber("lineWidth") > 0.0
    }

    /// Of a path or a text.
    pub fn hasFill(&self) -> bool {
        let fill = self.styleValue("fill");
        !(fill.is_nullish() || fill.is("none"))
    }
}
