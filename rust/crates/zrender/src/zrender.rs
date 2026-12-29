// Ported from zrender/src/zrender.ts and zrender/src/PainterBase.ts — keep in sync with upstream
//! ZRender, a high performance 2d drawing library.

use crate::animation::Animation;
use crate::core::platform::getTime;
use crate::core::BoundingRect;
use crate::element::{El, ElementEvent};
use crate::graphic::constants::DARK_MODE_THRESHOLD;
use crate::graphic::helper::image::waitForBackground;
use crate::handler::{Handler, HoveredResult};
use crate::storage::Storage;
use crate::tool::color::lum;
use jsvalue::{obj, Object, Value};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

pub trait PainterBase {
    fn resize(&self, width: f64, height: f64, devicePixelRatio: f64);
    /// `refresh`: the normal layers. `refreshHover`: the layer of elements that are in the hover layer, which is always
    /// refreshed when refreshing normal layers.
    fn refresh(&self, storage: &Storage, refresh: bool, refreshHover: bool);
    fn clear(&self);
    fn getWidth(&self) -> f64;
    fn getHeight(&self) -> f64;
    fn getDevicePixelRatio(&self) -> f64 {
        1.0
    }
    /// Where the painter is on the screen, in the same units as its size. The image of connected charts has them at these
    /// places. A host that does not tell it has them all over each other.
    ///
    /// upstream: the one of the DOM element of a chart
    fn getBoundingClientRect(&self) -> BoundingRect {
        BoundingRect::new(0.0, 0.0, self.getWidth(), self.getHeight())
    }
    fn setBackgroundColor(&self, backgroundColor: &Value);
    /// `config`: `{motionBlur, lastFrameAlpha}`
    fn configLayer(&self, _zlevel: f64, _config: &Value) {}
    /// Forgets the previous frames that the motion blur of the layer still shows.
    ///
    /// upstream: `painter.getLayer(zlevel).clear(true)` of the canvas painter
    fn clearLayer(&self, _zlevel: f64) {}
    fn dispose(&self) {}
}

fn isDarkMode(backgroundColor: &Value) -> bool {
    if let Some(color) = backgroundColor.as_str() {
        return !color.is_empty() && lum(color, 1.0) < DARK_MODE_THRESHOLD;
    }
    if let Some(colorStops) = backgroundColor.get("colorStops").as_array() {
        // Simply do the math of average the color. Not consider the offset
        let totalLum: f64 = colorStops.iter().map(|stop| lum(stop.get("color").as_str().unwrap_or(""), 1.0)).sum();
        return totalLum / (colorStops.len() as f64) < DARK_MODE_THRESHOLD;
    }
    // Can't determine
    false
}

#[derive(Debug, Clone, Default)]
pub struct ZRenderInitOpt {
    /// The size of a finger. Elements that are not hit exactly are found within this distance. 0 for a mouse.
    ///
    /// upstream: `useCoarsePointer` and `pointerSize`, which is 44 by default.
    pub pointerSize: f64,
    /// If enable ssr mode: nothing is painted until `flush` or `refreshImmediately` is called.
    pub ssr: bool,
}

pub struct ZRender {
    pub id: u32,
    pub storage: Storage,
    pub painter: Box<dyn PainterBase>,
    pub handler: Handler,
    pub animation: Rc<Animation>,

    _sleepAfterStill: Cell<u32>,
    _stillFrameAccum: Cell<u32>,

    _needsRefresh: Cell<bool>,
    // true can lead to creating a hover layer. Do not set true unless required.
    _needsRefreshHover: Cell<bool>,
    _disposed: Cell<bool>,
    /// If theme is dark mode. It will determine the color strategy for labels.
    _darkMode: Cell<bool>,

    _backgroundColor: RefCell<Value>,

    /// What the chart says about itself to the host, like the `aria-label` for its accessibility.
    ///
    /// upstream: the attributes of `zr.dom`
    pub attributes: RefCell<Object>,

    /// Members that others keep on the ZRender instance, like `Element::inner`.
    ///
    /// upstream: `makeInner()(zr)`
    inner: RefCell<Vec<Rc<dyn Any>>>,
}

thread_local!(static ID: Cell<u32> = const { Cell::new(1) });

impl ZRender {
    /// upstream: `init`
    pub fn new(painter: Box<dyn PainterBase>, opts: ZRenderInitOpt) -> Rc<ZRender> {
        let zr = Rc::new_cyclic(|this: &Weak<ZRender>| {
            let animation = Animation::new();
            if !opts.ssr {
                let this = this.clone();
                animation.setStageUpdate(move || {
                    if let Some(this) = this.upgrade() {
                        this._flush(false);
                    }
                });
            }
            ZRender {
                id: ID.replace(ID.get() + 1),
                storage: Storage::default(),
                painter,
                handler: Handler::new(this.clone(), opts.pointerSize),
                animation,
                _sleepAfterStill: Cell::new(10),
                _stillFrameAccum: Cell::new(0),
                _needsRefresh: Cell::new(true),
                _needsRefreshHover: Cell::new(false),
                _disposed: Cell::new(false),
                _darkMode: Cell::new(false),
                _backgroundColor: RefCell::default(),
                attributes: RefCell::default(),
                inner: RefCell::default(),
            }
        });
        if !opts.ssr {
            zr.animation.start();
        }
        zr
    }

    /// upstream: `makeInner()(zr)`. The object of the type `T` that belongs to this ZRender instance.
    pub fn inner<T: Default + 'static>(&self) -> Rc<T> {
        if let Some(found) = self.inner.borrow().iter().find_map(|inner| inner.clone().downcast::<T>().ok()) {
            return found;
        }
        let created = Rc::new(T::default());
        self.inner.borrow_mut().push(created.clone());
        created
    }

    /// 添加元素
    pub fn add(self: &Rc<Self>, el: &El) {
        if self._disposed.get() {
            return;
        }
        self.storage.addRoot(el);
        el.addSelfToZr(self);
        self.refresh();
    }

    /// 删除元素
    pub fn remove(self: &Rc<Self>, el: &El) {
        if self._disposed.get() {
            return;
        }
        self.storage.delRoot(el);
        el.removeSelfFromZr(self);
        self.refresh();
    }

    /// Change configuration of layer
    pub fn configLayer(&self, zLevel: f64, config: &Value) {
        if self._disposed.get() {
            return;
        }
        self.painter.configLayer(zLevel, config);
        self.refresh();
    }

    /// Set background color
    pub fn setBackgroundColor(self: &Rc<Self>, backgroundColor: Value) {
        if self._disposed.get() {
            return;
        }
        self.painter.setBackgroundColor(&backgroundColor);
        let image = backgroundColor.get("image");
        if !image.is_nullish() {
            waitForBackground(image, self);
        }
        self.refresh();
        self._darkMode.set(isDarkMode(&backgroundColor));
        *self._backgroundColor.borrow_mut() = backgroundColor;
    }

    pub fn getBackgroundColor(&self) -> Value {
        self._backgroundColor.borrow().clone()
    }

    /// Force to set dark mode
    pub fn setDarkMode(&self, darkMode: bool) {
        self._darkMode.set(darkMode);
    }

    pub fn isDarkMode(&self) -> bool {
        self._darkMode.get()
    }

    /// Repaint the canvas immediately
    pub fn refreshImmediately(&self, noAnimationUpdate: bool) {
        if self._disposed.get() {
            return;
        }
        self._refresh(!noAnimationUpdate, true, false);
    }

    fn _refresh(&self, animUpdate: bool, refresh: bool, refreshHover: bool) {
        if animUpdate {
            // Update animation if refreshImmediately is invoked from outside.
            // Not trigger stage update to call flush again. Which may refresh twice
            self.animation.update(true);
        }

        // Clear needsRefresh ahead to avoid something wrong happens in refresh
        // Or it will cause zrender refreshes again and again.
        self._needsRefresh.set(false);
        self._needsRefreshHover.set(false);
        self.painter.refresh(&self.storage, refresh, refreshHover);
        // Avoid trigger zr.refresh in Element#beforeUpdate hook.
        // Hover layer is always refreshed when refreshing normal layers.
        self._needsRefresh.set(false);
        self._needsRefreshHover.set(false);
    }

    /// Mark and repaint the canvas in the next frame of browser
    pub fn refresh(&self) {
        if self._disposed.get() {
            return;
        }

        self._needsRefresh.set(true);
        // Active the animation again.
        self.animation.start();
    }

    /// Perform all refresh
    pub fn flush(&self) {
        if self._disposed.get() {
            return;
        }
        self._flush(true);
    }

    fn _flush(&self, animationUpdate: bool) {
        let start = getTime();
        let needsRefresh = self._needsRefresh.get();
        let needsRefreshHover = self._needsRefreshHover.get();

        if needsRefresh || needsRefreshHover {
            self._refresh(animationUpdate, needsRefresh, needsRefreshHover);
            let end = getTime();

            self._stillFrameAccum.set(0);
            let data = obj! { elapsedTime: end - start };
            self.trigger(&ElementEvent { type_: "rendered".into(), data, ..Default::default() });
        } else if self._sleepAfterStill.get() > 0 {
            self._stillFrameAccum.set(self._stillFrameAccum.get() + 1);
            // Stop the animation after still for 10 frames.
            if self._stillFrameAccum.get() > self._sleepAfterStill.get() {
                self.animation.stop();
            }
        }
    }

    /// Set sleep after still for frames.
    /// Disable auto sleep when it's 0.
    pub fn setSleepAfterStill(&self, stillFramesCount: u32) {
        self._sleepAfterStill.set(stillFramesCount);
    }

    /// Wake up animation loop. But not render.
    pub fn wakeUp(&self) {
        if self._disposed.get() {
            return;
        }
        self.animation.start();
        // Reset the frame count.
        self._stillFrameAccum.set(0);
    }

    /// Refresh hover in next frame
    pub fn refreshHover(&self) {
        self._needsRefreshHover.set(true);
    }

    /// Resize the canvas.
    /// Should be invoked when container size is changed
    pub fn resize(&self, width: f64, height: f64, devicePixelRatio: f64) {
        if self._disposed.get() {
            return;
        }
        self.painter.resize(width, height, devicePixelRatio);
        self.handler.resize();
    }

    /// Stop and clear all animation immediately
    pub fn clearAnimation(&self) {
        self.animation.clear();
    }

    /// Get container width
    pub fn getWidth(&self) -> f64 {
        self.painter.getWidth()
    }

    /// Get container height
    pub fn getHeight(&self) -> f64 {
        self.painter.getHeight()
    }

    /// Set default cursor
    ///
    /// `cursorStyle`: 'default' 例如 crosshair
    pub fn setCursorStyle(&self, cursorStyle: &str) {
        self.handler.setCursorStyle(cursorStyle);
    }

    /// Find hovered element
    pub fn findHover(&self, x: f64, y: f64) -> HoveredResult {
        self.handler.findHover(x, y, None)
    }

    /// Trigger event manually
    pub fn trigger(&self, event: &ElementEvent) {
        if self._disposed.get() {
            return;
        }
        self.handler.trigger(event);
    }

    /// Clear all objects and the canvas.
    pub fn clear(self: &Rc<Self>) {
        if self._disposed.get() {
            return;
        }
        // upstream only does it for groups.
        for root in self.storage.getRoots() {
            root.removeSelfFromZr(self);
        }
        self.storage.delAllRoots();
        self.painter.clear();
    }

    pub fn isDisposed(&self) -> bool {
        self._disposed.get()
    }

    /// Dispose self.
    pub fn dispose(self: &Rc<Self>) {
        if self._disposed.get() {
            return;
        }

        self.animation.stop();

        self.clear();
        self.painter.dispose();
        self.handler.dispose();
        self.animation.clear();

        self._disposed.set(true);
    }
}
