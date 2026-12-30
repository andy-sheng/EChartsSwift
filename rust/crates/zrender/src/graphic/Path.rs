// Ported from zrender/src/graphic/Path.ts — keep in sync with upstream

use super::constants::*;
use super::shape::{BuildOptions, Shape};
use super::compound_path::CompoundPathShape;
use super::displayable::{commonAnimationStyleProp, commonDefaultStyle};
use crate::contain::path as pathContain;
use crate::core::jsMath::max as mathMax;
use crate::core::{BoundingRect, PathProxy};
use crate::element::{El, Element, Kind, StateChange};
use crate::tool::color::lum;
use crate::tool::morphPath::MorphingPath;
use jsvalue::{obj, Object, Str, Value};
use std::cell::{Cell, OnceCell, Ref, RefCell, RefMut};
use std::rc::{Rc, Weak};

/// upstream: `DEFAULT_PATH_STYLE`
pub fn pathDefaultStyle(key: &str) -> Option<Value> {
    Some(match key {
        "fill" => "#000".into(),
        "stroke" => Value::Null,
        "strokePercent" | "fillOpacity" | "strokeOpacity" | "lineWidth" => 1.0.into(),
        "lineDashOffset" => 0.0.into(),
        "lineCap" => "butt".into(),
        "miterLimit" => 10.0.into(),
        "strokeNoScale" | "strokeFirst" => false.into(),
        _ => return commonDefaultStyle(key),
    })
}

/// upstream: `DEFAULT_PATH_ANIMATION_PROPS.style`
pub fn pathAnimationStyleProp(key: &str) -> bool {
    matches!(
        key,
        "fill" | "stroke" | "strokePercent" | "fillOpacity" | "strokeOpacity" | "lineDashOffset" | "lineWidth"
            | "miterLimit"
    ) || commonAnimationStyleProp(key)
}

/// The members of a path that other elements do not have.
pub struct PathData {
    pub(crate) shape: RefCell<Box<dyn Shape>>,
    pub(crate) path: RefCell<Option<PathProxy>>,

    pub strokeContainThreshold: Cell<f64>,
    // This item default to be false. But in map series in echarts,
    // in order to improve performance, it should be set to true,
    // so the shorty segment won't draw.
    pub segmentIgnoreThreshold: Cell<f64>,
    pub subPixelOptimize: Cell<bool>,
    /// Whether elements can be batched (call `fill()` and `stroke()` only once) if possible.
    /// Users should guarantee batched elements are consecutive in display list (sorted by
    /// zlevel, z, z2) and has the same style, otherwise the effect may be unexpected.
    pub autoBatch: Cell<bool>,

    _rectStroke: Cell<Option<BoundingRect>>,
    pub(crate) _decalEl: RefCell<Option<El>>,
    /// The element whose decal this is, for `buildPath`
    _decalHost: RefCell<Weak<Element>>,
    /// What `morphPath` adds to a path
    pub(crate) morphing: OnceCell<Box<MorphingPath>>,
}

impl PathData {
    pub(crate) fn createPathProxy(&self) {
        *self.path.borrow_mut() = Some(PathProxy::new());
    }

    /// All members of the shape.
    pub(crate) fn shapeObject(&self) -> Object {
        let shape = self.shape.borrow();
        shape.keys().iter().filter_map(|key| Some((*key, shape.get(key)?))).collect()
    }
}

/// Creates path elements, for example `Path::new(RectShape { width: 10.0, ..Default::default() })`.
pub struct Path;

impl Path {
    pub fn new(shape: impl Shape) -> El {
        Path::fromShape(Box::new(shape))
    }

    pub fn fromShape(shape: Box<dyn Shape>) -> El {
        let type_ = shape.type_name();
        let stroked = shape.strokedByDefault();
        let el = Path::ofType(type_, shape);
        if stroked {
            // upstream: `getDefaultStyle`
            *el.style.borrow_mut() = obj! { stroke: "#000", fill: Value::Null };
        }
        el
    }

    /// A path that is not of the class that its shape belongs to
    pub(crate) fn ofType(type_: &'static str, shape: Box<dyn Shape>) -> El {
        let data = PathData {
            shape: RefCell::new(shape),
            path: RefCell::new(None),
            strokeContainThreshold: Cell::new(5.0),
            segmentIgnoreThreshold: Cell::new(0.0),
            subPixelOptimize: Cell::new(false),
            autoBatch: Cell::new(false),
            _rectStroke: Cell::new(None),
            _decalEl: RefCell::new(None),
            _decalHost: RefCell::default(),
            morphing: OnceCell::new(),
        };
        Element::create(type_, Kind::Path(data), REDRAW_BIT | STYLE_CHANGED_BIT | SHAPE_CHANGED_BIT)
    }
}

impl Element {
    /// The members that only a path has.
    pub fn asPath(&self) -> Option<&PathData> {
        if let Kind::Path(path) = &self.kind { Some(path) } else { None }
    }

    /// The shape, if it is a `T`.
    pub fn shape<T: Shape>(&self) -> Option<Ref<'_, T>> {
        Ref::filter_map(self.asPath()?.shape.borrow(), |s| s.as_any().downcast_ref::<T>()).ok()
    }

    /// The shape to change, if it is a `T`. Call `dirtyShape` afterwards.
    pub fn shapeMut<T: Shape>(&self) -> Option<RefMut<'_, T>> {
        RefMut::filter_map(self.asPath()?.shape.borrow_mut(), |s| s.as_any_mut().downcast_mut::<T>()).ok()
    }

    /// `el.shape[key]`
    pub fn shapeValue(&self, key: &str) -> Value {
        self.asPath().and_then(|path| path.shape.borrow().get(key)).unwrap_or_default()
    }

    /// A copy of `el.shape`
    pub fn shapeObject(&self) -> Object {
        self.asPath().map(PathData::shapeObject).unwrap_or_default()
    }

    /// A copy of `el.shape` for `Path::fromShape`. None if the element is not a path.
    pub fn cloneShape(&self) -> Option<Box<dyn Shape>> {
        self.asPath().map(|path| path.shape.borrow().clone())
    }

    pub(crate) fn _updateDecal(&self, path: &PathData) {
        if self.__dirty.get() == 0 && path._decalEl.borrow().is_none() {
            // The style has not changed. There can be very many elements like this.
            return;
        }
        let decal = self.styleValue("decal");
        if !decal.truthy() {
            path._decalEl.borrow_mut().take();
            return;
        }
        let decalEl = path._decalEl.borrow().clone().unwrap_or_else(|| {
            let decalEl = Path::ofType("path", Box::<CompoundPathShape>::default());
            if let Some(decalPath) = decalEl.asPath() {
                *decalPath._decalHost.borrow_mut() = Rc::downgrade(&self.el());
            }
            decalEl
        });
        *path._decalEl.borrow_mut() = Some(decalEl.clone());

        decalEl.silent.set(true);

        let mut decalElStyle = self.style.borrow().clone();
        decalElStyle.set("fill", if self.styleValue("fill").truthy() { decal } else { Value::Null });
        decalElStyle.set("decal", Value::Null);
        decalElStyle.set("shadowColor", Value::Null);
        if decalElStyle.at("strokeFirst").truthy() {
            decalElStyle.set("stroke", Value::Null);
        }
        *decalEl.style.borrow_mut() = decalElStyle;

        decalEl.tfMut().copyTransform(&self.tf());
        decalEl.invisible.set(self.invisible.get());
        decalEl.culling.set(self.culling.get());
        decalEl.z.set(self.z.get());
        decalEl.z2.set(self.z2.get());
        decalEl.zlevel.set(self.zlevel.get());
        *decalEl.parent.borrow_mut() = self.parent.borrow().clone();

        decalEl.addDirty(REDRAW_BIT);
    }

    pub fn getDecalElement(&self) -> Option<El> {
        self.asPath().and_then(|path| path._decalEl.borrow().clone())
    }

    /// The element whose shape a decal has
    pub fn decalHost(&self) -> Option<El> {
        self.asPath().and_then(|path| path._decalHost.borrow().upgrade())
    }

    pub(crate) fn _pathInsideTextFill(&self) -> &'static str {
        let pathFill = self.styleValue("fill");
        if let Some(pathFill) = pathFill.as_str() {
            if pathFill == "none" {
                return DARK_LABEL_COLOR;
            }
            let fillLum = lum(pathFill, 0.0);
            // Determin text color based on the lum of path fill.
            // TODO use (1 - DARK_MODE_THRESHOLD)?
            if fillLum > 0.5 {
                // TODO Consider background lum?
                return DARK_LABEL_COLOR;
            } else if fillLum > 0.2 {
                return LIGHTER_LABEL_COLOR;
            }
            return LIGHT_LABEL_COLOR;
        }
        if pathFill.truthy() { LIGHT_LABEL_COLOR } else { DARK_LABEL_COLOR }
    }

    pub(crate) fn _pathInsideTextStroke(&self, textFill: &str) -> Value {
        let pathFill = self.styleValue("fill");
        // Not stroke on none fill object or gradient object
        if pathFill.as_str().is_some() {
            let isDarkMode = self.zr().is_some_and(|zr| zr.isDarkMode());
            let isDarkLabel = lum(textFill, 0.0) < DARK_MODE_THRESHOLD;
            // All dark or all light.
            if isDarkMode == isDarkLabel {
                return pathFill;
            }
        }
        Value::Undefined
    }

    pub fn buildPath(&self, ctx: &mut PathProxy) {
        if self._morphBuildPath(ctx) {
            return;
        }
        if let Some(path) = self.asPath() {
            // upstream: the `buildPath` of the decal calls that of this element.
            if let Some(host) = path._decalHost.borrow().upgrade() {
                return host.buildPath(ctx);
            }
            let options = BuildOptions {
                subPixelOptimize: path.subPixelOptimize.get(),
                lineWidth: self.styleNumber("lineWidth"),
                incremental: self.incremental.get() != 0,
            };
            path.shape.borrow().buildPath(ctx, &options);
        }
    }

    pub fn pathUpdated(&self) {
        self.__dirty.set(self.__dirty.get() & !SHAPE_CHANGED_BIT);
    }

    /// Runs `f` with the up to date path.
    ///
    /// upstream: the first half of `brushPath` in canvas/graphic.ts
    pub fn withPath<R>(&self, f: impl FnOnce(&mut PathProxy) -> R) -> Option<R> {
        let mut path = self.asPath()?.path.borrow_mut();
        let first = path.is_none();
        let path = path.get_or_insert_with(PathProxy::new);
        if first || self.shapeChanged() {
            path.beginPath();
            self.buildPath(path);
            self.pathUpdated();
        }
        Some(f(path))
    }

    /// Runs `f` with the path as it has been built last, even if the shape has changed since. It is only built if that
    /// has never happened.
    pub fn withPresentPath<R>(&self, f: impl FnOnce(&PathProxy) -> R) -> Option<R> {
        let mut path = self.asPath()?.path.borrow_mut();
        let path = path.get_or_insert_with(|| {
            let mut path = PathProxy::new();
            self.buildPath(&mut path);
            path
        });
        Some(f(path))
    }

    /// Update path proxy data to latest.
    pub fn getUpdatedPathProxy(&self) -> PathProxy {
        let mut path = PathProxy::new();
        path.beginPath();
        self.buildPath(&mut path);
        if let Some(data) = self.asPath() {
            *data.path.borrow_mut() = Some(path.clone());
        }
        path
    }

    pub(crate) fn _pathBoundingRect(&self, data: &PathData) -> BoundingRect {
        self._updateCompoundDirty(data);

        let needsUpdateRect = self._rect.get().is_none();
        let rect = self._rect.get().unwrap_or_else(|| {
            // Create path on demand.
            let firstInvoke = data.path.borrow().is_none();
            let mut path = data.path.borrow_mut();
            let path = path.get_or_insert_with(PathProxy::new);
            if firstInvoke || self.shapeChanged() {
                path.beginPath();
                self.buildPath(path);
                self.pathUpdated();
            }
            path.getBoundingRect()
        });
        self._rect.set(Some(rect));

        if !self.hasStroke() || data.path.borrow().as_ref().is_none_or(|path| path.is_empty()) {
            return rect;
        }

        // Needs update rect with stroke lineWidth when
        // 1. Element changes scale or lineWidth
        // 2. Shape is changed
        let mut rectStroke = data._rectStroke.get().unwrap_or(rect);
        if self.__dirty.get() != 0 || needsUpdateRect {
            rectStroke = rect;
            // PENDING, Min line width is needed when line is horizontal or vertical
            let lineScale = if self.styleValue("strokeNoScale").truthy() { self.tf().getLineScale() } else { 1.0 };
            // FIXME Must after updateTransform
            let mut w = self.styleNumber("lineWidth");

            // Only add extra hover lineWidth when there are no fill
            if !self.hasFill() {
                w = mathMax(w, data.strokeContainThreshold.get());
            }
            // Consider line width
            // Line scale can't be 0;
            if lineScale > 1e-10 {
                rectStroke.width += w / lineScale;
                rectStroke.height += w / lineScale;
                rectStroke.x -= w / lineScale / 2.0;
                rectStroke.y -= w / lineScale / 2.0;
            }
        }
        data._rectStroke.set(Some(rectStroke));

        // Return rect with stroke
        rectStroke
    }

    pub(crate) fn _pathContain(&self, data: &PathData, x: f64, y: f64) -> bool {
        let [x, y] = self.tf().transformCoordToLocal(x, y);
        let rect = self.getBoundingRect();

        if rect.contain(x, y) {
            let path = data.path.borrow();
            let Some(pathProxy) = &*path else { return false };
            if self.hasStroke() {
                let mut lineWidth = self.styleNumber("lineWidth");
                let lineScale = if self.styleValue("strokeNoScale").truthy() { self.tf().getLineScale() } else { 1.0 };
                // Line scale can't be 0;
                if lineScale > 1e-10 {
                    // Only add extra hover lineWidth when there are no fill
                    if !self.hasFill() {
                        lineWidth = mathMax(lineWidth, data.strokeContainThreshold.get());
                    }
                    if pathContain::containStroke(pathProxy, lineWidth / lineScale, x, y) {
                        return true;
                    }
                }
            }
            if self.hasFill() {
                return pathContain::contain(pathProxy, x, y);
            }
        }
        false
    }

    /// Shape changed
    pub fn dirtyShape(&self) {
        self.addDirty(SHAPE_CHANGED_BIT);
        self._rect.set(None);
        if let Some(decalEl) = self.getDecalElement() {
            decalEl.dirtyShape();
        }
        self.markRedraw();
    }

    /// `el.setShape(obj)`
    pub fn setShape(&self, obj: &Object) {
        if let Some(path) = self.asPath() {
            let mut shape = path.shape.borrow_mut();
            for (key, value) in obj.iter() {
                shape.set(key, value);
            }
            drop(shape);
            self.dirtyShape();
        }
    }

    /// `el.setShape(key, value)`
    pub fn setShapeValue(&self, key: impl Into<Str>, value: impl Into<Value>) {
        if let Some(path) = self.asPath() {
            path.shape.borrow_mut().set(&key.into(), &value.into());
            self.dirtyShape();
        }
    }

    /// upstream: `path.shape = shape`, which does not mark the path dirty
    ///
    /// Members that are missing get their default values here. In upstream they are undefined, which counts like
    /// `false` in a flag, and like the default value in the members that a shape works without.
    pub fn replaceShape(&self, obj: &Object) {
        let Some(path) = self.asPath() else { return };
        let mut shape = path.shape.borrow_mut();
        if let Some(created) = super::shape::create(shape.type_name()) {
            *shape = created;
        }
        for key in shape.keys() {
            let isFlag = shape.get(key).is_some_and(|value| value.as_bool().is_some());
            let missing = if isFlag { false.into() } else { Value::Undefined };
            shape.set(key, obj.get(key).unwrap_or(&missing));
        }
    }

    /// If shape changed. used with dirtyShape
    pub fn shapeChanged(&self) -> bool {
        self.__dirty.get() & SHAPE_CHANGED_BIT != 0
    }

    pub(crate) fn _applyPathState(&self, path: &PathData, change: &StateChange) {
        let StateChange { normalState, keepCurrentStates, .. } = *change;
        let needsRestoreToNormal = change.needsRestoreToNormal();
        let normalShape = || normalState.at("shape").as_object().cloned();
        let mut targetShape = None;
        if let Some(stateShape) = change.member("shape").as_object() {
            // Only animate changed properties.
            // upstream replaces the shape when there is no animation, so it inherits from the present one.
            // Here all others stay in the shape anyway.
            let mut shape = if keepCurrentStates { Object::new() } else { normalShape().unwrap_or_default() };
            // Inherits from normal state.
            shape.extend(stateShape);
            targetShape = Some(shape);
        } else if needsRestoreToNormal {
            targetShape = normalShape();
        }

        let Some(targetShape) = targetShape else { return };
        // upstream has a new object from here on.
        self._shapeReplaced();
        let Some(cfg) = &change.transition else {
            self.setShape(&targetShape);
            self.__shapeIsNormal.set(change.member("shape").as_object().is_none());
            return;
        };
        // Only supports transition on primary props. Because shape is not deep cloned.
        let mut targetShapePrimaryProps = Object::new();
        for (key, value) in targetShape.iter() {
            // `typeof null` is also `object`. As in upstream, this alone does not make the path dirty.
            if matches!(value, Value::Object(_) | Value::Array(_)) || value.is_nullish() {
                path.shape.borrow_mut().set(key, value);
            } else {
                targetShapePrimaryProps.set(key.clone(), value.clone());
            }
        }
        self._transitionState(change.stateName, &obj! { shape: targetShapePrimaryProps }, cfg, None);
    }

    /// upstream: `CompoundPath`
    pub(crate) fn _updateCompoundDirty(&self, path: &PathData) {
        let dirtyPath = match path.shape.borrow().as_any().downcast_ref::<CompoundPathShape>() {
            // Mark as dirty if any subpath is dirty
            Some(shape) => self.shapeChanged() || shape.paths.iter().any(|path| path.shapeChanged()),
            None => false,
        };
        if dirtyPath {
            self.dirtyShape();
        }
    }
}
