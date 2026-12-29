// Ported from zrender/src/Element.ts — keep in sync with upstream
//! All elements have one type here, because an element is used through references to its base class nearly everywhere.
//! What the subclasses of upstream add is in `Kind`, and their methods are in the files named like upstream's.
//!
//! An element is shared (`El`) and changed through it, so the members are cells. No method keeps one borrowed while it
//! calls something that the user of the library has given.

use crate::animation::{AnimationEasing, AnimationTarget, Animator};
use crate::contain::text::{self, parsePercent, TextPositionCalculationResult};
use crate::core::matrix::{self, MatrixArray};
use crate::core::{BoundingRect, Eventful, Transformable, TRANSFORMABLE_PROPS};
use crate::graphic::constants::*;
use crate::graphic::{ImageData, IncrementalData, PathData, TextData};
use crate::handler::ZRRawEvent;
use crate::tool::color;
use crate::tool::morphPath::addToSubPathListToZr;
use crate::zrender::ZRender;
use jsvalue::{Object, Str, Value};
use std::any::Any;
use std::cell::{Cell, Ref, RefCell, RefMut};
use std::rc::{Rc, Weak};

pub type El = Rc<Element>;

/// What the subclasses of upstream add to an element.
pub enum Kind {
    Group(RefCell<Vec<El>>),
    /// Also `CompoundPath`, whose shape is a list of paths.
    Path(PathData),
    Image(ImageData),
    TSpan,
    Text(TextData),
    /// `IncrementalDisplayable`: displayables that accumulate on a layer that keeps its pixels
    Incremental(IncrementalData),
}

/// Methods that a subclass of upstream overrides, or that somebody replaces in one element.
pub trait ElementHooks {
    /// Hook before update
    fn beforeUpdate(&self, _el: &El) {}
    /// Hook after update
    fn afterUpdate(&self, _el: &El) {}
    /// `contentRetained`: the layer is not cleared before this run of `brush`.
    fn beforeBrush(&self, _el: &El, _contentRetained: bool) {}
    fn afterBrush(&self, _el: &El) {}
    /// None calls the method of the element.
    fn getBoundingRect(&self, _el: &El) -> Option<BoundingRect> {
        None
    }
    /// None calls the method of the element.
    fn contain(&self, _el: &El, _x: f64, _y: f64) -> Option<bool> {
        None
    }
    /// The string value of `textPosition` needs to be calculated to a real postion.
    /// For example, `'inside'` is calculated to `[rect.width/2, rect.height/2]`
    /// by default. See `contain/text.js#calculateTextPosition` for more details.
    /// But some coutom shapes like "pin", "flag" have center that is not exactly
    /// `[width/2, height/2]`. So we provide this hook to customize the calculation
    /// for those shapes. None if the default is fine.
    fn calculateTextPosition(
        &self, _el: &El, _textConfig: &Object, _rect: &BoundingRect,
    ) -> Option<TextPositionCalculationResult> {
        None
    }

    /// Renderer seam for `LargeSymbolDraw.afterBrush` of ECharts: a large path of tiny symbols is filled
    /// as one axis-aligned rect per datum instead of one giant path, which a rasterizer cannot take.
    /// Packed x, y, width, height for each datum, in the coordinates of the element, NaN already applied.
    /// None for a normal path. A painter asks again only if the shape has changed, and an incremental element
    /// returns what is new.
    fn largeSymbolBoostRects(&self, _el: &El) -> Option<Vec<f64>> {
        None
    }

    /// Renderer seam: how many subpaths each symbol has if the path consists of many symbols, so that a rasterizer can take
    /// them in parts. 0 for another path.
    fn largeSymbolSubpaths(&self, _el: &El) -> u32 {
        0
    }

    /// Renderer seam: scatter fills each rect of `largeSymbolBoostRects` on its own, so a translucent
    /// paint adds up; the bars of a large series are filled like one path.
    fn largeRectsAreCompound(&self, _el: &El) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Draggable {
    #[default]
    No,
    Yes,
    Horizontal,
    Vertical,
}

/// What a handler of an event gets.
#[derive(Clone, Default)]
pub struct ElementEvent {
    pub type_: Str,
    pub event: ZRRawEvent,
    // Displayable
    pub target: Option<El>,
    // Displayable
    pub topTarget: Option<El>,
    pub cancelBubble: Cell<bool>,
    pub offsetX: f64,
    pub offsetY: f64,
    pub gestureEvent: Option<Str>,
    pub pinchX: f64,
    pub pinchY: f64,
    pub pinchScale: f64,
    pub wheelDelta: f64,
    /// The members of an event that is not from a pointer.
    pub data: Object,
    /// upstream: `__ecRoamConsumed`, which echarts' RoamController writes onto the event.
    pub __ecRoamConsumed: Cell<bool>,
}

impl ElementEvent {
    /// The system should not use the event for something else, like scrolling.
    pub fn stop(&self) {
        self.event.defaultPrevented.set(true);
    }
}

/// upstream: `Element['stateProxy']`. It gets the element, the name of the state and all states of `useStates`.
pub type StateProxy = Rc<dyn Fn(&El, &str, Option<&[Str]>) -> Option<Rc<Object>>>;

#[derive(Clone, Default)]
pub struct ElementAnimateConfig {
    pub duration: Option<f64>,
    pub delay: Option<f64>,
    pub easing: Option<AnimationEasing>,
    pub during: Option<Rc<dyn Fn(f64)>>,

    // `done` will be called when all of the animations of the target props are
    // "done" or "aborted", and at least one "done" happened.
    // Common cases: animations declared, but some of them are aborted (e.g., by state change).
    // The calling of `animationTo` done rather than aborted if at least one done happened.
    pub done: Option<Rc<dyn Fn()>>,
    // `aborted` will be called when all of the animations of the target props are "aborted".
    pub aborted: Option<Rc<dyn Fn()>>,

    pub scope: Option<Str>,
    /// If force animate
    /// Prevent stop animation and callback
    /// immediently when target values are the same as current values.
    pub force: bool,
    /// If use additive animation.
    pub additive: bool,
    /// If set to final state before animation started.
    /// It can be useful if something you want to calcuate depends on the final state of element.
    /// Like bounding rect for text layouting.
    ///
    /// Only available in animateTo
    pub setToFinal: bool,
}

/// Which members of an object to animate, by the name of the object (`style`, or empty for the element) and the name of
/// the member. The others get their final values at once.
pub type AnimationProps<'a> = Option<&'a dyn Fn(&str, &str) -> bool>;

/// Temporary storage for inside text color configuration.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DefaultTextStyle {
    pub fill: Value,
    pub stroke: Value,
    pub align: Option<Str>,
    pub verticalAlign: Option<Str>,
    pub autoStroke: bool,
    // In text local coord.
    // Exist if and only if `ElementTextConfig['autoOverflowArea']: true`
    pub overflowRect: Option<BoundingRect>,
}

pub const PRESERVED_NORMAL_STATE: &str = "__zr_normal__";

pub struct Element {
    __self: Weak<Element>,

    pub id: u32,
    /// Element type
    pub type_: Str,
    pub kind: Kind,

    /// Element name
    pub name: RefCell<Str>,
    /// If ignore drawing and events of the element object
    pub ignore: Cell<bool>,
    /// Whether to respond to mouse events.
    pub silent: Cell<bool>,
    /// When this element has `__hostTarget` (e.g., this is a `textContent`), whether
    /// its silent is controlled by that host silent. They may need separate silent
    /// settings. e.g., the host do not have `fill` but only `stroke`, or their mouse
    /// events serve for different features.
    pub ignoreHostSilent: Cell<bool>,
    /// Whether it can be dragged.
    pub draggable: Cell<Draggable>,
    /// Whether is it dragging.
    pub dragging: Cell<bool>,

    pub(crate) parent: RefCell<Weak<Element>>,
    pub animators: RefCell<Vec<Rc<Animator>>>,

    /// If ignore clip from it's parent or hosts.
    /// Applied on itself and all it's children.
    ///
    /// NOTE: It won't affect the clipPath set on the children.
    pub ignoreClip: Cell<bool>,

    /// If element is used as a component of other element.
    pub(crate) __hostTarget: RefCell<Weak<Element>>,
    /// ZRender instance will be assigned when element is associated with zrender
    pub(crate) __zr: RefCell<Weak<ZRender>>,

    /// Dirty bits.
    /// From which painter will determine if this displayable object needs brush.
    pub __dirty: Cell<u8>,
    /// If element was painted on the screen
    pub __isRendered: Cell<bool>,
    /// Whether this element has been moved to the hover layer.
    /// If so, dirty will only trigger the zrender refresh hover layer.
    ///
    /// See upstream for `HOVER_LAYER_CONSTRAINTS`: only the style changes when an element enters the hover layer, and
    /// texts never do.
    pub __inHover: Cell<bool>,

    // Shapes for cascade clipping.
    pub __clipPaths: RefCell<Vec<El>>,

    /// path to clip the elements and its children, if it is a group.
    _clipPath: RefCell<Option<El>>,
    /// Attached text element.
    /// `position`, `style.textAlign`, `style.textVerticalAlign`
    /// of element will be ignored if textContent.position is set
    _textContent: RefCell<Option<El>>,
    /// Text guide line.
    _textGuide: RefCell<Option<El>>,

    /// Config of textContent. Inlcuding layout, color, ...etc.
    pub textConfig: RefCell<Option<Object>>,
    /// Config for guide line calculating.
    ///
    /// NOTE: This is just a property signature. READ and WRITE are all done in echarts.
    pub textGuideLineConfig: RefCell<Option<Object>>,

    // FOR ECHARTS
    /// Id for mapping animation
    pub anid: RefCell<Option<Str>>,
    /// upstream: `extra`, and members that somebody adds to an element
    pub extra: RefCell<Object>,
    /// upstream: `makeInner`, which attaches an object to an element.
    inner: RefCell<Vec<Rc<dyn Any>>>,
    hooks: RefCell<Option<Rc<dyn ElementHooks>>>,

    pub currentStates: RefCell<Vec<Str>>,
    // prevStates is for storager in echarts.
    pub prevStates: RefCell<Vec<Str>>,
    /// Store of element state.
    pub states: RefCell<Object>,
    /// Animation config applied on state switching.
    pub stateTransition: RefCell<Option<ElementAnimateConfig>>,
    /// Proxy function for getting state with given stateName.
    /// ZRender will first try to get with stateProxy. Then find from states if stateProxy returns nothing
    pub stateProxy: RefCell<Option<StateProxy>>,

    /// Replaces the method `drift` of this element, like `el.drift = …` in upstream. It gets the element, dx and dy.
    pub onDrift: RefCell<Option<Rc<dyn Fn(&El, f64, f64)>>>,
    _normalState: RefCell<Object>,

    _innerTextDefaultStyle: RefCell<Option<DefaultTextStyle>>,

    pub events: Eventful<ElementEvent>,
    transformable: RefCell<Transformable>,

    // ------------------------------------------------------------------ Displayable, see graphic/Displayable.rs
    /// Whether the displayable object is visible. when it is true, the displayable object
    /// is not drawn, but the mouse event can still trigger the object.
    pub invisible: Cell<bool>,
    pub z: Cell<f64>,
    pub z2: Cell<f64>,
    /// The z level determines the displayable object can be drawn in which layer canvas.
    pub zlevel: Cell<f64>,
    /// If enable culling
    pub culling: Cell<bool>,
    /// Mouse cursor when hovered
    pub cursor: RefCell<Str>,
    /// If hover area is bounding rect
    pub rectHover: Cell<bool>,
    /// Elements with the same number other than 0 are painted a part per frame, in a layer of their own.
    pub incremental: Cell<u32>,
    /// For an incremental element.
    /// `true` can prevent its incremental layer from clearing even when `REDRAW_BIT` is set.
    pub notClear: Cell<bool>,
    /// Never increase to target size
    pub ignoreCoarsePointer: Cell<bool>,
    pub(crate) style: RefCell<Object>,
    pub(crate) __styleVersion: Cell<u32>,
    pub(crate) __shapeVersion: Cell<u32>,
    /// Whether the present style (or shape) is the one of the normal state, and not only equal to it. What changes in one
    /// of them changes in the other, too.
    pub(crate) __styleIsNormal: Cell<bool>,
    pub(crate) __shapeIsNormal: Cell<bool>,
    pub __hoverStyle: RefCell<Option<Object>>,
    pub(crate) _rect: Cell<Option<BoundingRect>>,
    pub(crate) _paintRect: Cell<Option<BoundingRect>>,
    pub(crate) _prevPaintRect: Cell<Option<BoundingRect>>,
    pub dirtyRectTolerance: Cell<f64>,
}

const PRIMARY_STATES_KEYS_EXTRA: &str = "ignore";

fn primaryStatesKeys() -> impl Iterator<Item = &'static str> {
    TRANSFORMABLE_PROPS.into_iter().chain([PRIMARY_STATES_KEYS_EXTRA])
}

thread_local!(static ID: Cell<u32> = const { Cell::new(0) });

impl Element {
    pub(crate) fn create(type_: impl Into<Str>, kind: Kind, dirty: u8) -> El {
        let type_ = type_.into();
        Rc::new_cyclic(|this| Element {
            __self: this.clone(),
            id: ID.replace(ID.get() + 1),
            type_,
            kind,
            name: RefCell::default(),
            ignore: Cell::new(false),
            silent: Cell::new(false),
            ignoreHostSilent: Cell::new(false),
            draggable: Cell::default(),
            dragging: Cell::new(false),
            parent: RefCell::default(),
            animators: RefCell::default(),
            ignoreClip: Cell::new(false),
            __hostTarget: RefCell::default(),
            __zr: RefCell::default(),
            __dirty: Cell::new(dirty),
            __isRendered: Cell::new(false),
            __inHover: Cell::new(false),
            __clipPaths: RefCell::default(),
            _clipPath: RefCell::default(),
            _textContent: RefCell::default(),
            _textGuide: RefCell::default(),
            textConfig: RefCell::default(),
            textGuideLineConfig: RefCell::default(),
            anid: RefCell::default(),
            extra: RefCell::default(),
            inner: RefCell::default(),
            hooks: RefCell::default(),
            currentStates: RefCell::default(),
            prevStates: RefCell::default(),
            states: RefCell::default(),
            stateTransition: RefCell::default(),
            stateProxy: RefCell::default(),
            onDrift: RefCell::default(),
            _normalState: RefCell::default(),
            _innerTextDefaultStyle: RefCell::default(),
            events: Eventful::default(),
            transformable: RefCell::default(),
            invisible: Cell::new(false),
            z: Cell::new(0.0),
            z2: Cell::new(0.0),
            zlevel: Cell::new(0.0),
            culling: Cell::new(false),
            cursor: RefCell::new("pointer".into()),
            rectHover: Cell::new(false),
            incremental: Cell::new(0),
            notClear: Cell::new(false),
            ignoreCoarsePointer: Cell::new(false),
            style: RefCell::default(),
            __styleVersion: Cell::new(0),
            __shapeVersion: Cell::new(0),
            __styleIsNormal: Cell::new(false),
            __shapeIsNormal: Cell::new(false),
            __hoverStyle: RefCell::default(),
            _rect: Cell::new(None),
            _paintRect: Cell::new(None),
            _prevPaintRect: Cell::new(None),
            dirtyRectTolerance: Cell::new(0.0),
        })
    }

    /// Another reference to this element.
    pub fn el(&self) -> El {
        // An element is only created inside of an `Rc`.
        self.__self.upgrade().expect("the element is being dropped")
    }

    pub fn is(&self, other: &Element) -> bool {
        std::ptr::eq(self, other)
    }

    /// 是否是 Group
    pub fn isGroup(&self) -> bool {
        matches!(self.kind, Kind::Group(_))
    }

    pub fn parent(&self) -> Option<El> {
        self.parent.borrow().upgrade()
    }

    pub fn hostTarget(&self) -> Option<El> {
        self.__hostTarget.borrow().upgrade()
    }

    pub fn zr(&self) -> Option<Rc<ZRender>> {
        self.__zr.borrow().upgrade()
    }

    pub fn hooks(&self) -> Option<Rc<dyn ElementHooks>> {
        self.hooks.borrow().clone()
    }

    pub fn setHooks(&self, hooks: impl ElementHooks + 'static) {
        *self.hooks.borrow_mut() = Some(Rc::new(hooks));
    }

    /// upstream: `makeInner()(el)`. The object of the type `T` that belongs to this element.
    pub fn inner<T: Default + 'static>(&self) -> Rc<T> {
        if let Some(found) = self.tryInner::<T>() {
            return found;
        }
        let created = Rc::new(T::default());
        self.inner.borrow_mut().push(created.clone());
        created
    }

    pub fn tryInner<T: 'static>(&self) -> Option<Rc<T>> {
        self.inner.borrow().iter().find_map(|i| i.clone().downcast::<T>().ok())
    }

    /// Replaces the object of the type `T` that belongs to this element.
    pub fn setInner<T: 'static>(&self, value: Rc<T>) {
        let mut inner = self.inner.borrow_mut();
        inner.retain(|i| !(**i).is::<T>());
        inner.push(value);
    }

    // ------------------------------------------------------------------ Transformable

    pub fn tf(&self) -> Ref<'_, Transformable> {
        self.transformable.borrow()
    }

    pub fn tfMut(&self) -> RefMut<'_, Transformable> {
        self.transformable.borrow_mut()
    }

    pub fn transform(&self) -> Option<MatrixArray> {
        self.transformable.borrow().transform
    }

    /// Update global transform
    pub fn updateTransform(&self) {
        if let Kind::Text(text) = &self.kind {
            if self._updateInnerTransform(text) {
                return;
            }
        }
        if self._hasIdentityTransform() {
            self.transformable.borrow_mut().transform = None;
            return;
        }
        let parentTransform = self.parent().and_then(|p| p.transform());
        self.transformable.borrow_mut().updateTransform(parentTransform.as_ref());
    }

    /// Get computed local transform
    pub fn getLocalTransform(&self) -> MatrixArray {
        if let Kind::Text(text) = &self.kind {
            if let Some(inner) = &*text.innerTransformable.borrow() {
                return inner.getLocalTransform();
            }
        }
        self.transformable.borrow().getLocalTransform()
    }

    /// Get computed global transform
    /// NOTE: this method will force update transform on all ancestors.
    /// Please be aware of the potential performance cost.
    pub fn getComputedTransform(&self) -> Option<MatrixArray> {
        if matches!(self.kind, Kind::Text(_)) {
            if let Some(host) = self.hostTarget() {
                // Update host target transform
                host.getComputedTransform();
                // Update text position.
                host.updateInnerText(true);
            }
        }

        let mut ancestors = vec![self.el()];
        while let Some(parent) = ancestors.last().and_then(|el| el.parent()) {
            ancestors.push(parent);
        }
        for el in ancestors.iter().rev() {
            el.updateTransform();
        }
        self.transform()
    }

    /// 分解`transform`矩阵到`position`, `rotation`, `scale`
    pub fn decomposeTransform(&self) {
        let parentInvTransform = self.parent().and_then(|p| {
            let p = p.tf();
            p.transform.and(p.invTransform)
        });
        self.transformable.borrow_mut().decomposeTransform(parentInvTransform.as_ref());
    }

    pub fn setPosition(&self, x: f64, y: f64) {
        let mut tf = self.transformable.borrow_mut();
        tf.x = x;
        tf.y = y;
    }

    // ------------------------------------------------------------------

    /// Drift element
    ///
    /// `dx`, `dy`: on the global space
    pub fn drift(&self, mut dx: f64, mut dy: f64) {
        let onDrift = self.onDrift.borrow().clone();
        if let Some(onDrift) = onDrift {
            return onDrift(&self.el(), dx, dy);
        }

        match self.draggable.get() {
            Draggable::Horizontal => dy = 0.0,
            Draggable::Vertical => dx = 0.0,
            _ => {}
        }

        let mut m = self.transform().unwrap_or_else(matrix::create);
        m[4] += dx;
        m[5] += dy;
        self.transformable.borrow_mut().transform = Some(m);

        self.decomposeTransform();
        self.markRedraw();
    }

    /// Update each frame
    pub fn update(&self) {
        if let Kind::Incremental(data) = &self.kind {
            return self._incrementalUpdate(data);
        }
        self.updateTransform();

        if self.__dirty.get() != 0 {
            self.updateInnerText(false);
        }

        match &self.kind {
            Kind::Path(path) => self._updateDecal(path),
            Kind::Text(text) => self._updateText(text),
            _ => {}
        }
    }

    pub fn updateInnerText(&self, forceUpdate: bool) {
        // Update textContent
        let Some(textEl) = self.getTextContent().filter(|t| !t.ignore.get() || forceUpdate) else { return };
        let Kind::Text(textData) = &textEl.kind else { return };
        let textConfig = self.textConfig.borrow_mut().get_or_insert_default().clone();
        let isLocal = textConfig.at("local").truthy();
        let mut innerTransformable = Transformable::default();

        // Apply host's transform.
        textData.innerLocal.set(isLocal);

        let mut innerOrigin = false;
        let mut textAlign = None;
        let mut textVerticalAlign = None;

        // Reset x/y/rotation
        if let Some(inner) = &*textData.innerTransformable.borrow() {
            innerTransformable.clone_from(inner);
        }
        innerTransformable.copyTransform(&textEl.tf());

        let position = textConfig.at("position");
        let hasPosition = !position.is_nullish();
        let autoOverflowArea = textConfig.at("autoOverflowArea").truthy();

        let mut layoutRect = BoundingRect::default();
        if autoOverflowArea || hasPosition {
            layoutRect = rectOf(textConfig.at("layoutRect")).unwrap_or_else(|| self.getBoundingRect());
            if !isLocal {
                layoutRect.applyTransform(self.transform().as_ref());
            }
        }

        // Force set attached text's position if `position` is in config.
        if hasPosition {
            let custom = self.hooks().and_then(|h| h.calculateTextPosition(&self.el(), &textConfig, &layoutRect));
            let res = custom.unwrap_or_else(|| {
                text::calculateTextPosition(position, textConfig.at("distance").as_f64(), &layoutRect)
            });

            // TODO Should modify back if textConfig.position is set to null again.
            // Or textContent is detached.
            innerTransformable.x = res.x;
            innerTransformable.y = res.y;

            // User specified align/verticalAlign has higher priority, which is
            // useful in the case that attached text is rotated 90 degree.
            textAlign = res.align.map(Str::from);
            textVerticalAlign = res.verticalAlign.map(Str::from);

            let textOrigin = textConfig.at("origin");
            if textOrigin.truthy() && !textConfig.at("rotation").is_nullish() {
                let (relOriginX, relOriginY) = if textOrigin.is("center") {
                    (layoutRect.width * 0.5, layoutRect.height * 0.5)
                } else {
                    (parsePercent(textOrigin.at(0), layoutRect.width), parsePercent(textOrigin.at(1), layoutRect.height))
                };

                innerOrigin = true;
                let (x, y) = if isLocal { (0.0, 0.0) } else { (layoutRect.x, layoutRect.y) };
                innerTransformable.originX = -innerTransformable.x + relOriginX + x;
                innerTransformable.originY = -innerTransformable.y + relOriginY + y;
            }
        }

        if let Some(rotation) = textConfig.at("rotation").as_f64() {
            innerTransformable.rotation = rotation;
        }

        // TODO
        let textOffset = textConfig.at("offset");
        if textOffset.truthy() {
            let (x, y) = (textOffset.at(0).to_number(), textOffset.at(1).to_number());
            innerTransformable.x += x;
            innerTransformable.y += y;

            // Not change the user set origin.
            if !innerOrigin {
                innerTransformable.originX = -x;
                innerTransformable.originY = -y;
            }
        }

        let overflowRect = autoOverflowArea.then(|| {
            let mut overflowRect = layoutRect;
            // If transform to a non-orthogonal state (e.g. rotate PI/3), the result of this "apply"
            // is not expected. But we don't need to address it until a real scenario arises.
            let local = innerTransformable.getLocalTransform();
            overflowRect.applyTransform(matrix::invert(&local).or(Some(local)).as_ref());
            overflowRect
        });
        // [CAUTION] Do not change `innerTransformable` below.
        *textData.innerTransformable.borrow_mut() = Some(innerTransformable);

        // Calculate text color
        let inside = textConfig.at("inside");
        // Force to be inside or not.
        let isInside =
            if inside.is_nullish() { position.as_str().is_some_and(|p| p.contains("inside")) } else { inside.truthy() };

        let isAuto = |value: &Value| value.is_nullish() || value.is("auto");
        let inside = isInside && self.canBeInsideText();
        // In most cases `textContent` need this "auto" strategy.
        // So by default be 'auto'. Otherwise users need to literally
        // set `insideFill: 'auto', insideStroke: 'auto'` each time.
        let mut textFill = textConfig.at(if inside { "insideFill" } else { "outsideFill" }).clone();
        let mut textStroke = textConfig.at(if inside { "insideStroke" } else { "outsideStroke" }).clone();
        let autoStroke = isAuto(&textStroke);
        if isAuto(&textFill) {
            textFill = if inside { self.getInsideTextFill() } else { self.getOutsideFill() }.into();
        }
        if autoStroke {
            // By default give a stroke to distinguish "front end" label with
            // messy background (like other text label, line or other graphic).
            // If textContent.style.fill specified, this auto stroke will not be used.
            textStroke = if inside {
                self.getInsideTextStroke(textFill.as_str().unwrap_or(""))
            } else {
                // If some time need to customize the default stroke getter,
                // add some kind of override method.
                self.getOutsideStroke()
            };
        }
        // Default `textFill` should must have a value to ensure text can be displayed.
        let textFill = textFill.or_falsy("#000");

        let previous = self._innerTextDefaultStyle.borrow().clone().unwrap_or_default();
        let style = DefaultTextStyle {
            fill: textFill,
            stroke: textStroke,
            autoStroke,
            align: textAlign,
            verticalAlign: textVerticalAlign,
            overflowRect,
        };
        let textStyleChanged = style != DefaultTextStyle { overflowRect, ..previous };
        *self._innerTextDefaultStyle.borrow_mut() = Some(style.clone());
        textData.setDefaultTextStyle(style);

        // Mark textEl to update transform.
        // DON'T use markRedraw. It will cause Element itself to dirty again.
        textEl.addDirty(REDRAW_BIT);

        if textStyleChanged {
            // Only mark style dirty if necessary. Update ZRText is costly.
            textEl.dirtyStyle(true);
        }
    }

    fn canBeInsideText(&self) -> bool {
        !matches!(self.kind, Kind::Path(_)) || self.hasFill()
    }

    fn getInsideTextFill(&self) -> &'static str {
        if let Kind::Path(_) = &self.kind { self._pathInsideTextFill() } else { "#fff" }
    }

    fn getInsideTextStroke(&self, textFill: &str) -> Value {
        if let Kind::Path(_) = &self.kind { self._pathInsideTextStroke(textFill) } else { "#000".into() }
    }

    fn getOutsideFill(&self) -> &'static str {
        if self.zr().is_some_and(|zr| zr.isDarkMode()) { LIGHT_LABEL_COLOR } else { DARK_LABEL_COLOR }
    }

    fn getOutsideStroke(&self) -> Value {
        let zr = self.zr();
        let backgroundColor = zr.as_ref().map(|zr| zr.getBackgroundColor()).unwrap_or_default();
        let mut colorArr = backgroundColor.as_str().and_then(color::parse).unwrap_or([255.0, 255.0, 255.0, 1.0]);
        // Assume blending on a white / black(dark) background.
        let alpha = colorArr[3];
        let isDark = zr.is_some_and(|zr| zr.isDarkMode());
        for c in &mut colorArr[..3] {
            *c = *c * alpha + if isDark { 0.0 } else { 255.0 } * (1.0 - alpha);
        }
        colorArr[3] = 1.0;
        color::stringify(&colorArr, "rgba").into()
    }

    /// Of a group: all descendants, and a callback that returns true leaves out those of its element.
    /// Of another element: only the element itself.
    pub fn traverse(&self, cb: &mut dyn FnMut(&El) -> bool) {
        if !self.isGroup() {
            cb(&self.el());
            return;
        }
        let mut i = 0;
        while let Some(child) = self.childAt(i) {
            let stopped = cb(&child);
            if child.isGroup() && !stopped {
                child.traverse(cb);
            }
            i += 1;
        }
    }

    /// `el[key]`. The members of `style` and `shape` have their own methods.
    pub fn getProp(&self, key: &str) -> Value {
        if let Some(value) = self.transformable.borrow().prop(key) {
            return value.into();
        }
        match key {
            "ignore" => self.ignore.get().into(),
            "silent" => self.silent.get().into(),
            "invisible" => self.invisible.get().into(),
            "z" => self.z.get().into(),
            "z2" => self.z2.get().into(),
            "zlevel" => self.zlevel.get().into(),
            "culling" => self.culling.get().into(),
            "rectHover" => self.rectHover.get().into(),
            "ignoreClip" => self.ignoreClip.get().into(),
            "name" => self.name.borrow().clone().into(),
            "cursor" => self.cursor.borrow().clone().into(),
            "style" => self.style.borrow().clone().into(),
            "textConfig" => self.textConfig.borrow().clone().into(),
            "extra" if self.hasExtra() => self.extra.borrow().clone().into(),
            "__morphT" => self.getMorphT().into(),
            _ => self.extra.borrow().at(key).clone(),
        }
    }

    /// `el[key] = value`
    pub fn setProp(&self, key: &str, value: Value) {
        if let Some(prop) = self.transformable.borrow_mut().propMut(key) {
            *prop = value.to_number();
            return;
        }
        let string = |value: Value| if let Value::Str(s) = value { s } else { Str::default() };
        match key {
            "ignore" => self.ignore.set(value.truthy()),
            "silent" => self.silent.set(value.truthy()),
            "invisible" => self.invisible.set(value.truthy()),
            "z" => self.z.set(value.to_number()),
            "z2" => self.z2.set(value.to_number()),
            "zlevel" => self.zlevel.set(value.to_number()),
            "culling" => self.culling.set(value.truthy()),
            "rectHover" => self.rectHover.set(value.truthy()),
            "ignoreClip" => self.ignoreClip.set(value.truthy()),
            "draggable" => self.draggable.set(match value.as_str() {
                Some("horizontal") => Draggable::Horizontal,
                Some("vertical") => Draggable::Vertical,
                _ if value.truthy() => Draggable::Yes,
                _ => Draggable::No,
            }),
            "name" => *self.name.borrow_mut() = string(value),
            "cursor" => *self.cursor.borrow_mut() = string(value),
            "textConfig" => *self.textConfig.borrow_mut() = value.as_object().cloned(),
            "extra" => self.extra.borrow_mut().extend(value.as_object().unwrap_or(&Object::new())),
            "__morphT" => self.setMorphT(value.to_number()),
            _ => self.extra.borrow_mut().set(Str::new(key), value),
        }
    }

    /// Whether `el.extra` exists
    pub fn hasExtra(&self) -> bool {
        !self.extra.borrow().is_empty()
    }

    fn attrKV(&self, key: &str, value: Value) {
        match (key, value) {
            ("textConfig", Value::Object(cfg)) => self.setTextConfig(&cfg),
            ("style", Value::Object(style)) => self.setStyle(&style),
            ("shape", Value::Object(shape)) => self.setShape(&shape),
            // They need an element. Use their own methods.
            ("textContent" | "clipPath", _) => {}
            (key, value) => self.setProp(key, value),
        }
    }

    /// Hide the element
    pub fn hide(&self) {
        self.ignore.set(true);
        self.markRedraw();
    }

    /// Show the element
    pub fn show(&self) {
        self.ignore.set(false);
        self.markRedraw();
    }

    /// upstream: `el.attr(key, value)`
    pub fn attrKey(&self, key: &str, value: Value) {
        self.attrKV(key, value);
        self.markRedraw();
    }

    pub fn attr(&self, props: &Object) -> &Self {
        for (key, value) in props.iter() {
            self.attrKV(key, value.clone());
        }
        self.markRedraw();
        self
    }

    // ------------------------------------------------------------------ States

    // Save current state to normal
    fn saveCurrentToNormalState(&self, toState: &Object) {
        self._syncNormalState();
        self._innerSaveToNormal(toState);

        // If we are switching from normal to other state during animation.
        // We need to save final value of animation to the normal state. Not interpolated value.
        let mut normalState = self._normalState.borrow_mut();
        for animator in self.animators.borrow().iter() {
            let fromStateTransition = animator.__fromStateTransition.borrow();
            // Ignore animation from state transition(except normal).
            // Ignore loop animation.
            if animator.getLoop()
                || fromStateTransition.as_ref().is_some_and(|s| !s.is_empty() && *s != PRESERVED_NORMAL_STATE)
            {
                continue;
            }

            let targetName = animator.targetName.borrow().clone().unwrap_or_default();
            // Respecting the order of animation if multiple animator is
            // animating on the same property(If additive animation is used)
            let target = if targetName.is_empty() {
                Some(&mut *normalState)
            } else {
                normalState.get_mut(&targetName).and_then(Value::object_mut)
            };
            // Only save keys that are changed by the states.
            if let Some(target) = target {
                animator.saveTo(target, None, false);
            }
        }
        if self.__styleIsNormal.get() {
            if let Some(style) = normalState.at("style").as_object() {
                *self.style.borrow_mut() = style.clone();
            }
        }
        if let (true, Some(path)) = (self.__shapeIsNormal.get(), self.asPath()) {
            for (key, value) in normalState.at("shape").as_object().into_iter().flat_map(Object::iter) {
                path.shape.borrow_mut().set(key, value);
            }
        }
    }

    /// Copies the changes of the present style and shape into the normal state if both are the same object in upstream.
    fn _syncNormalState(&self) {
        let mut normalState = self._normalState.borrow_mut();
        if self.__styleIsNormal.get() {
            normalState.set("style", self.style.borrow().clone());
        }
        if let (true, Some(path)) = (self.__shapeIsNormal.get(), self.asPath()) {
            normalState.set("shape", path.shapeObject());
        }
    }

    /// The present style is replaced.
    pub(crate) fn _styleReplaced(&self) {
        self.__styleVersion.set(self.__styleVersion.get() + 1);
        self.__styleIsNormal.set(false);
    }

    /// The present shape is replaced.
    pub(crate) fn _shapeReplaced(&self) {
        self.__shapeVersion.set(self.__shapeVersion.get() + 1);
        self.__shapeIsNormal.set(false);
    }

    fn _innerSaveToNormal(&self, toState: &Object) {
        // Clear previous stored normal states when switching from normalState to otherState.
        let mut normalState = self._normalState.borrow_mut();
        if toState.at("textConfig").truthy() && !normalState.at("textConfig").truthy() {
            normalState.set("textConfig", self.textConfig.borrow().clone());
        }

        for key in primaryStatesKeys() {
            self._savePrimaryToNormal(toState, &mut normalState, key);
        }
        if !self.isGroup() {
            self._displayableSaveToNormal(toState, &mut normalState);
        }
        if let Kind::Path(path) = &self.kind {
            // Clone a new one. DON'T share object reference between states and current using.
            // TODO: Clone array in shape?.
            // TODO: Only save changed shape.
            if toState.at("shape").truthy() && !normalState.at("shape").truthy() {
                normalState.set("shape", path.shapeObject());
            }
        }
    }

    pub(crate) fn _savePrimaryToNormal(&self, toState: &Object, normalState: &mut Object, key: &'static str) {
        // Only save property that will be changed by toState
        // and has not been saved to normalState yet.
        if !toState.at(key).is_nullish() && !normalState.contains_key(key) {
            normalState.set(key, self.getProp(key));
        }
    }

    /// If has any state.
    pub fn hasState(&self) -> bool {
        !self.currentStates.borrow().is_empty()
    }

    /// Get state object
    pub fn getState(&self, name: &str) -> Option<Rc<Object>> {
        match self.states.borrow().at(name) {
            Value::Object(state) => Some(state.clone()),
            _ => None,
        }
    }

    /// Changes a state, after creating it if it does not exist.
    ///
    /// upstream: `ensureState` returns it.
    pub fn ensureState<R>(&self, name: &str, change: impl FnOnce(&mut Object) -> R) -> R {
        let mut states = self.states.borrow_mut();
        if !states.at(name).is_object() {
            states.set(Str::new(name), Object::new());
        }
        let state = states.get_mut(name).and_then(Value::object_mut);
        change(state.expect("the state has just been created"))
    }

    /// Clear all states.
    pub fn clearStates(&self, noAnimation: bool) {
        self.useState(&PRESERVED_NORMAL_STATE.into(), false, noAnimation, false);
        // TODO set _normalState to null?
    }

    fn findState(&self, stateName: &str, targetStates: Option<&[Str]>) -> Option<Rc<Object>> {
        let stateProxy = self.stateProxy.borrow().clone();
        stateProxy.and_then(|proxy| proxy(&self.el(), stateName, targetStates)).or_else(|| self.getState(stateName))
    }

    /// Use state. State is a collection of properties.
    ///
    /// `keepCurrentStates`: If keep current states. If not, it will inherit from the normal state.
    pub fn useState(&self, stateName: &Str, keepCurrentStates: bool, noAnimation: bool, forceUseHoverLayer: bool) {
        // Use preserved word __normal__
        // TODO: Only restore changed properties when restore to normal???
        let toNormalState = *stateName == PRESERVED_NORMAL_STATE;

        if !self.hasState() && toNormalState {
            // If switched from normal to normal.
            return;
        }

        // No need to change in following cases:
        // 1. Keep current states. and already being applied before.
        // 2. Don't keep current states. And new state is same with the only one exists state.
        {
            let currentStates = self.currentStates.borrow();
            if currentStates.contains(stateName) && (keepCurrentStates || currentStates.len() == 1) {
                return;
            }
        }

        // upstream logs that the state does not exist.
        let state = if toNormalState { self.getState(stateName) } else { self.findState(stateName, None) };
        if state.is_none() && !toNormalState {
            return;
        }

        if let (false, Some(state)) = (toNormalState, &state) {
            self.saveCurrentToNormalState(state);
        }

        let useHoverLayer = self._shouldUseHoverLayer(state.as_deref(), forceUseHoverLayer);
        if useHoverLayer {
            // Enter hover layer before states update.
            self.__inHover.set(true);
        }

        self._applyStateObj(stateName, state.as_deref(), keepCurrentStates, noAnimation);

        // Also set text content.
        for attached in [self.getTextContent(), self.getTextGuideLine()].into_iter().flatten() {
            // Force textContent use hover layer if self is using it.
            attached.useState(stateName, keepCurrentStates, noAnimation, useHoverLayer);
        }

        if toNormalState {
            // Clear state
            self.currentStates.borrow_mut().clear();
            // Reset normal state.
            *self._normalState.borrow_mut() = Object::new();
            self.__styleIsNormal.set(false);
            self.__shapeIsNormal.set(false);
        } else {
            let mut currentStates = self.currentStates.borrow_mut();
            if !keepCurrentStates {
                currentStates.clear();
            }
            currentStates.push(stateName.clone());
        }

        // Update animating target to the new object after state changed.
        self._updateAnimationTargets();

        self.markRedraw();
        self._leaveHoverLayer(useHoverLayer);
    }

    /// Apply multiple states.
    pub fn useStates(&self, states: &[Str], noAnimation: bool, forceUseHoverLayer: bool) {
        if states.is_empty() {
            self.clearStates(false);
            return;
        }
        if *states == **self.currentStates.borrow() {
            return;
        }

        let stateObjects: Vec<Rc<Object>> = states.iter().filter_map(|s| self.findState(s, Some(states))).collect();

        let lastStateObj = stateObjects.get(states.len() - 1);
        let useHoverLayer = self._shouldUseHoverLayer(lastStateObj.map(|s| &**s), forceUseHoverLayer);
        if useHoverLayer {
            // Enter hover layer before states update.
            self.__inHover.set(true);
        }

        let mergedState = self._mergeStates(&stateObjects);

        self.saveCurrentToNormalState(&mergedState);

        let stateName = states.iter().map(|s| &**s).collect::<Vec<_>>().join(",");
        self._applyStateObj(&stateName.into(), Some(&mergedState), false, noAnimation);

        for attached in [self.getTextContent(), self.getTextGuideLine()].into_iter().flatten() {
            attached.useStates(states, noAnimation, useHoverLayer);
        }

        // Create a copy
        *self.currentStates.borrow_mut() = states.to_vec();
        // Update animating target to the new object after state changed.
        self._updateAnimationTargets();
        self.markRedraw();
        self._leaveHoverLayer(useHoverLayer);
    }

    fn _leaveHoverLayer(&self, useHoverLayer: bool) {
        if !useHoverLayer && self.__inHover.get() {
            // Leave hover layer after states update and markRedraw.
            self.__inHover.set(false);
            // NOTE: avoid unexpected refresh when moving out from hover layer!!
            // Only clear from hover layer.
            self.__dirty.set(self.__dirty.get() & !REDRAW_BIT);
        }
    }

    fn _shouldUseHoverLayer(&self, nextState: Option<&Object>, forceUseHoverLayer: bool) -> bool {
        // PENDING: See HOVER_LAYER_CONSTRAINTS_TEXT for the reasons.
        let isTextRelatedEl = |el: &Element| matches!(el.kind, Kind::Text(_) | Kind::TSpan);
        (forceUseHoverLayer || nextState.is_some_and(|s| s.at("hoverLayer").truthy()))
            && !isTextRelatedEl(self)
            && !self.getTextContent().is_some_and(|t| isTextRelatedEl(&t))
    }

    /// Update animation targets when reference is changed.
    fn _updateAnimationTargets(&self) {
        for animator in self.animators.borrow().iter() {
            animator.getTarget().updateTarget();
        }
    }

    /// Return if el.silent or any ancestor element has silent true.
    pub fn isSilent(&self) -> bool {
        // Follow the logic of `Handler.ts`#`isHover`.
        let mut el = Some(self.el());
        while let Some(current) = el {
            if current.silent.get() {
                return true;
            }
            el = match current.hostTarget() {
                Some(_) if current.ignoreHostSilent.get() => None,
                Some(host) => Some(host),
                None => current.parent(),
            };
        }
        false
    }

    /// Remove state
    pub fn removeState(&self, state: &str) {
        let mut currentStates = self.currentStates.borrow().clone();
        if let Some(idx) = currentStates.iter().position(|s| *s == *state) {
            currentStates.remove(idx);
            self.useStates(&currentStates, false, false);
        }
    }

    /// Replace exists state.
    ///
    /// `forceAdd`: If still add when even if replaced target not exists.
    pub fn replaceState(&self, oldState: &str, newState: &Str, forceAdd: bool) {
        let mut currentStates = self.currentStates.borrow().clone();
        let idx = currentStates.iter().position(|s| *s == *oldState);
        let newStateExists = currentStates.contains(newState);
        match idx {
            // Replace the old with the new one.
            Some(idx) if !newStateExists => currentStates[idx] = newState.clone(),
            // Only remove the old one.
            Some(idx) => {
                currentStates.remove(idx);
            }
            None if forceAdd && !newStateExists => currentStates.push(newState.clone()),
            None => {}
        }
        self.useStates(&currentStates, false, false);
    }

    /// Toogle state.
    pub fn toggleState(&self, state: &Str, enable: bool) {
        if enable {
            self.useState(state, true, false, false);
        } else {
            self.removeState(state);
        }
    }

    fn _mergeStates(&self, states: &[Rc<Object>]) -> Object {
        let mut mergedState = Object::new();
        for state in states {
            mergedState.extend(state);
        }
        let merge = |key: &'static str, merge: &dyn Fn(&mut Object, &Object)| {
            let mut merged: Option<Object> = None;
            for state in states {
                if let Some(value) = state.at(key).as_object() {
                    merge(merged.get_or_insert_default(), value);
                }
            }
            merged
        };
        let mut set = |key: &'static str, value: Option<Object>| {
            if let Some(value) = value {
                mergedState.set(key, value);
            }
        };
        set("textConfig", merge("textConfig", &|target, source| target.extend(source)));
        if !self.isGroup() {
            set("style", merge("style", &|target, source| self._mergeStyle(target, source)));
        }
        if matches!(self.kind, Kind::Path(_)) {
            set("shape", merge("shape", &|target, source| target.extend(source)));
        }
        mergedState
    }

    fn _applyStateObj(&self, stateName: &Str, state: Option<&Object>, keepCurrentStates: bool, noAnimation: bool) {
        self._syncNormalState();
        let normalState = self._normalState.borrow().clone();
        let animationCfg = self.stateTransition.borrow().clone();
        let transition = !noAnimation
            && !self.__inHover.get()
            && animationCfg.as_ref().is_some_and(|cfg| cfg.duration.is_some_and(|d| d > 0.0));
        let apply = StateChange {
            stateName,
            state,
            normalState: &normalState,
            keepCurrentStates,
            // Not only `transition`: the configuration of a transition always exists.
            transition: animationCfg.filter(|_| transition),
        };
        // `__inHover` has only one kind: only the style changes.
        if !self.__inHover.get() {
            self._applyElementState(&apply);
        }
        if !self.isGroup() {
            self._applyDisplayableState(&apply);
        }
        if let (Kind::Path(path), false) = (&self.kind, self.__inHover.get()) {
            self._applyPathState(path, &apply);
        }
    }

    fn _applyElementState(&self, change: &StateChange) {
        let StateChange { state, normalState, keepCurrentStates, .. } = *change;
        let needsRestoreToNormal = change.needsRestoreToNormal();
        // TODO: Save current state to normal?
        // TODO: Animation
        let stateTextConfig = change.member("textConfig").as_object();
        if let Some(stateTextConfig) = stateTextConfig {
            // Inherit from current state or normal state.
            let mut textConfig = if keepCurrentStates {
                self.textConfig.borrow().clone().unwrap_or_default()
            } else {
                normalState.at("textConfig").as_object().cloned().unwrap_or_default()
            };
            textConfig.extend(stateTextConfig);
            *self.textConfig.borrow_mut() = Some(textConfig);
        } else if needsRestoreToNormal {
            if let Some(textConfig) = normalState.at("textConfig").as_object() {
                // Only restore if changed and saved.
                *self.textConfig.borrow_mut() = Some(textConfig.clone());
            }
        }

        let mut transitionTarget = Object::new();
        for key in primaryStatesKeys() {
            let propNeedsTransition = change.transition.is_some() && key != PRIMARY_STATES_KEYS_EXTRA;
            let mut value = change.member(key);
            if value.is_nullish() && needsRestoreToNormal {
                // Restore to normal state
                value = normalState.at(key);
            }
            if value.is_nullish() {
                continue;
            }
            if propNeedsTransition {
                transitionTarget.set(key, value.clone());
            } else {
                // Replace if it exist in target state
                self.setProp(key, value.clone());
            }
        }

        match &change.transition {
            None => {
                // Keep the running animation to the new values after states changed.
                // Not simply stop animation. Or it may have jump effect.
                let animators = self.animators.borrow().clone();
                for animator in animators.iter().filter(|a| !a.getLoop()) {
                    // Ignore loop animation
                    let targetName = animator.targetName.borrow().clone().unwrap_or_default();
                    let values = state.unwrap_or(normalState);
                    let values = if targetName.is_empty() { Some(values) } else { values.at(&targetName).as_object() };
                    if let Some(values) = values {
                        animator.__changeFinalValue(values);
                    }
                }
            }
            Some(cfg) if !transitionTarget.is_empty() => {
                self._transitionState(change.stateName, &transitionTarget, cfg, None);
            }
            Some(_) => {}
        }
    }

    // ------------------------------------------------------------------ Attached elements

    /// Component is some elements attached on this element for specific purpose.
    /// Like clipPath, textContent
    fn _attachComponent(&self, componentEl: &El) {
        // upstream throws in both cases when it is not a production build.
        if (componentEl.zr().is_some() && componentEl.hostTarget().is_none()) || componentEl.is(self) {
            return;
        }

        let zr = self.zr();
        if let Some(zr) = &zr {
            // Needs to add self to zrender. For rerender triggering, or animation.
            componentEl.addSelfToZr(zr);
        }

        componentEl.setZr(zr.as_ref());
        *componentEl.__hostTarget.borrow_mut() = self.__self.clone();
    }

    fn _detachComponent(&self, componentEl: &El) {
        if let Some(zr) = componentEl.zr() {
            componentEl.removeSelfFromZr(&zr);
        }

        componentEl.setZr(None);
        *componentEl.__hostTarget.borrow_mut() = Weak::new();
    }

    pub(crate) fn setZr(&self, zr: Option<&Rc<ZRender>>) {
        *self.__zr.borrow_mut() = zr.map_or_else(Weak::new, Rc::downgrade);
    }

    /// Get clip path
    pub fn getClipPath(&self) -> Option<El> {
        self._clipPath.borrow().clone()
    }

    /// Set clip path
    ///
    /// clipPath can't be shared between two elements.
    pub fn setClipPath(&self, clipPath: &El) {
        // Remove previous clip path
        if self.getClipPath().is_some_and(|c| !c.is(clipPath)) {
            self.removeClipPath();
        }

        self._attachComponent(clipPath);

        *self._clipPath.borrow_mut() = Some(clipPath.clone());
        self.markRedraw();
    }

    /// Remove clip path
    pub fn removeClipPath(&self) {
        let clipPath = self._clipPath.borrow_mut().take();
        if let Some(clipPath) = clipPath {
            self._detachComponent(&clipPath);
            self.markRedraw();
        }
    }

    /// Get attached text content.
    pub fn getTextContent(&self) -> Option<El> {
        self._textContent.borrow().clone()
    }

    /// Attach text on element
    pub fn setTextContent(&self, textEl: &El) {
        // upstream throws: Can't attach text on another text
        let Kind::Text(text) = &textEl.kind else { return };
        if let Some(previousTextContent) = self.getTextContent() {
            if previousTextContent.is(textEl) {
                return;
            }
            // Remove previous textContent
            self.removeTextContent();
        }

        *text.innerTransformable.borrow_mut() = Some(Transformable::default());

        self._attachComponent(textEl);

        *self._textContent.borrow_mut() = Some(textEl.clone());

        self.markRedraw();
    }

    /// Set layout of attached text. Will merge with the previous.
    pub fn setTextConfig(&self, cfg: &Object) {
        // TODO hide cfg property?
        self.textConfig.borrow_mut().get_or_insert_default().extend(cfg);
        self.markRedraw();
    }

    /// Remove text config
    pub fn removeTextConfig(&self) {
        *self.textConfig.borrow_mut() = None;
        self.markRedraw();
    }

    /// Remove attached text element.
    pub fn removeTextContent(&self) {
        let textEl = self._textContent.borrow_mut().take();
        if let Some(textEl) = textEl {
            if let Kind::Text(text) = &textEl.kind {
                *text.innerTransformable.borrow_mut() = None;
            }
            self._detachComponent(&textEl);
            *self._innerTextDefaultStyle.borrow_mut() = None;
            self.markRedraw();
        }
    }

    pub fn getTextGuideLine(&self) -> Option<El> {
        self._textGuide.borrow().clone()
    }

    pub fn setTextGuideLine(&self, guideLine: &El) {
        // Remove previous clip path
        if self.getTextGuideLine().is_some_and(|g| !g.is(guideLine)) {
            self.removeTextGuideLine();
        }

        self._attachComponent(guideLine);

        *self._textGuide.borrow_mut() = Some(guideLine.clone());

        self.markRedraw();
    }

    pub fn removeTextGuideLine(&self) {
        let textGuide = self._textGuide.borrow_mut().take();
        if let Some(textGuide) = textGuide {
            self._detachComponent(&textGuide);
            self.markRedraw();
        }
    }

    // ------------------------------------------------------------------

    pub(crate) fn addDirty(&self, bits: u8) {
        self.__dirty.set(self.__dirty.get() | bits);
    }

    /// Mark element needs to be repainted
    pub fn markRedraw(&self) {
        self.addDirty(REDRAW_BIT);
        if let Some(zr) = self.zr() {
            if self.__inHover.get() {
                zr.refreshHover();
            } else {
                zr.refresh();
            }
        }

        // Used as a clipPath or textContent
        if let Some(host) = self.hostTarget() {
            host.markRedraw();
        }
    }

    /// Besides marking elements to be refreshed.
    /// It will also invalid all cache and doing recalculate next frame.
    pub fn dirty(&self) {
        if self.isGroup() {
            self.markRedraw();
            return;
        }
        self.dirtyStyle(false);
        if matches!(self.kind, Kind::Path(_)) {
            self.dirtyShape();
        }
    }

    /// Add self from zrender instance.
    /// Not recursively because it will be invoked when element added to storage.
    pub fn addSelfToZr(&self, zr: &Rc<ZRender>) {
        if !self.zr().is_some_and(|own| Rc::ptr_eq(&own, zr)) {
            self.setZr(Some(zr));
            // 添加动画
            for animator in self.animators.borrow().iter() {
                zr.animation.addAnimator(animator);
            }

            for attached in self.attached() {
                attached.addSelfToZr(zr);
            }
        }

        match &self.kind {
            Kind::Group(children) => children.borrow().iter().for_each(|child| child.addSelfToZr(zr)),
            // Also need mount __zr for case like hover detection.
            // The case: hover on a label (position: 'top') causes host el
            // scaled and label Y position lifts a bit so that out of the
            // pointer, then mouse move should be able to trigger "mouseout".
            Kind::Text(text) => text._children.borrow().iter().for_each(|child| child.setZr(Some(zr))),
            Kind::Path(_) => {
                if let Some(toSubPathList) = self._combineMorphingChildren() {
                    addToSubPathListToZr(&toSubPathList, zr);
                }
            }
            _ => {}
        }
    }

    /// Remove self from zrender instance.
    /// Not recursively because it will be invoked when element added to storage.
    pub fn removeSelfFromZr(&self, zr: &Rc<ZRender>) {
        if self.zr().is_some() {
            self.setZr(None);
            // Remove animation
            for animator in self.animators.borrow().iter() {
                zr.animation.removeAnimator(animator);
            }

            for attached in self.attached() {
                attached.removeSelfFromZr(zr);
            }
        }

        match &self.kind {
            Kind::Group(children) => children.borrow().iter().for_each(|child| child.removeSelfFromZr(zr)),
            Kind::Text(text) => text._children.borrow().iter().for_each(|child| child.setZr(None)),
            Kind::Path(_) => {
                for toSubPath in self._combineMorphingChildren().iter().flat_map(|children| children.iter()) {
                    toSubPath.removeSelfFromZr(zr);
                }
            }
            _ => {}
        }
    }

    fn attached(&self) -> impl Iterator<Item = El> {
        [self.getClipPath(), self.getTextContent(), self.getTextGuideLine()].into_iter().flatten()
    }

    // ------------------------------------------------------------------ Animation

    /// 动画
    ///
    /// `key`: The key to fetch value from object. Mostly style or shape, or empty for the element.
    pub fn animate(&self, key: &'static str, loop_: bool, allowDiscreteAnimation: bool) -> Rc<Animator> {
        let target = ElementTarget::new(self, key.into());
        let animator = Animator::new(target, loop_, allowDiscreteAnimation, None);
        *animator.targetName.borrow_mut() = Some(key.into()).filter(|_| !key.is_empty());
        self.addAnimator(&animator, key.into());
        animator
    }

    pub fn addAnimator(&self, animator: &Rc<Animator>, key: Str) {
        let el = self.__self.clone();
        let doneEl = self.__self.clone();
        let doneAnimator = Rc::downgrade(animator);
        animator
            .during(move |_| {
                if let Some(el) = el.upgrade() {
                    el.updateDuringAnimation(&key);
                }
            })
            .done(move || {
                // FIXME Animator will not be removed if use `Animator#stop` to stop animation
                if let Some(el) = doneEl.upgrade() {
                    el.animators.borrow_mut().retain(|a| !std::ptr::eq(Rc::as_ptr(a), doneAnimator.as_ptr()));
                }
            });

        self.animators.borrow_mut().push(animator.clone());

        // If animate after added to the zrender
        if let Some(zr) = self.zr() {
            zr.animation.addAnimator(animator);

            // Wake up zrender to start the animation loop.
            zr.wakeUp();
        }
    }

    pub fn updateDuringAnimation(&self, targetKey: &str) {
        match (targetKey, &self.kind) {
            ("style", Kind::Group(_)) => self.markRedraw(),
            ("style", _) => self.dirtyStyle(false),
            ("shape", Kind::Path(_)) => self.dirtyShape(),
            _ => self.markRedraw(),
        }
    }

    /// 停止动画
    ///
    /// `forwardToLast`: If move to last frame before stop
    pub fn stopAnimation(&self, scope: Option<&str>, forwardToLast: bool) -> &Self {
        let animators = self.animators.borrow().clone();
        let mut leftAnimators = Vec::new();
        for animator in animators {
            let stops = scope.is_none_or(|s| s.is_empty() || animator.scope.borrow().as_deref() == Some(s));
            if stops {
                animator.stop(forwardToLast);
            } else {
                leftAnimators.push(animator);
            }
        }
        *self.animators.borrow_mut() = leftAnimators;

        self
    }

    /// `animationProps`: A map to specify which property to animate. If not specified, will animate all.
    ///
    /// Animate shape, style and position in 100ms, delayed 100ms, with cubicOut easing:
    /// `el.animateTo(&obj! { shape: obj! { width: 500.0 }, x: 10.0 }, &cfg, None)`
    pub fn animateTo(&self, target: &Object, cfg: &ElementAnimateConfig, animationProps: AnimationProps) {
        self._animateTo(target, cfg, animationProps, false);
    }

    /// Animate from the target state to current state.
    /// The params and the value are the same as `this.animateTo`.
    pub fn animateFrom(&self, target: &Object, cfg: &ElementAnimateConfig, animationProps: AnimationProps) {
        self._animateTo(target, cfg, animationProps, true);
    }

    pub(crate) fn _transitionState(
        &self, stateName: &Str, target: &Object, cfg: &ElementAnimateConfig, animationProps: AnimationProps,
    ) {
        for animator in self._animateTo(target, cfg, animationProps, false) {
            *animator.__fromStateTransition.borrow_mut() = Some(stateName.clone());
        }
    }

    fn _animateTo(
        &self, target: &Object, cfg: &ElementAnimateConfig, animationProps: AnimationProps, reverse: bool,
    ) -> Vec<Rc<Animator>> {
        let mut animators = Vec::new();
        self.animateToShallow("".into(), target, cfg, animationProps, &mut animators, reverse);

        // No animators. This should be checked before animators[i].start(),
        // because 'done' may be executed immediately if no need to animate.
        if animators.is_empty() {
            if let Some(done) = &cfg.done {
                done();
            }
        }

        // Adding during callback to the first animator
        if let (Some(first), Some(during)) = (animators.first(), cfg.during.clone()) {
            // TODO If there are two animators in animateTo, and the first one is stopped by other animator.
            first.during(move |percent| during(percent));
        }

        let finishCount = Rc::new(Cell::new(animators.len()));
        let doneHappened = Rc::new(Cell::new(false));
        let (cfgDone, cfgAborted) = (cfg.done.clone(), cfg.aborted.clone());
        let finish: Rc<dyn Fn(bool)> = Rc::new(move |done| {
            if done {
                doneHappened.set(true);
            }
            finishCount.set(finishCount.get().saturating_sub(1));
            if finishCount.get() == 0 {
                if let Some(callback) = if doneHappened.get() { &cfgDone } else { &cfgAborted } {
                    callback();
                }
            }
        });

        // Start after all animators created
        // Incase any animator is done immediately when all animation properties are not changed
        for animator in &animators {
            let (done, aborted) = (finish.clone(), finish.clone());
            animator.done(move || done(true)).aborted(move || aborted(false));
            if cfg.force {
                animator.duration(cfg.duration.unwrap_or(0.0));
            }
            animator.start(cfg.easing.as_ref());
        }

        animators
    }

    /// Changes when the style or the shape is replaced.
    fn memberVersion(&self, topKey: &str) -> u32 {
        match topKey {
            "style" => self.__styleVersion.get(),
            "shape" => self.__shapeVersion.get(),
            _ => 0,
        }
    }

    /// `el[topKey][key]`, or `el[key]` if `topKey` is empty
    fn getMember(&self, topKey: &str, key: &str) -> Value {
        match (topKey, &self.kind) {
            ("", _) => self.getProp(key),
            ("style", _) => self.styleValue(key),
            ("shape", Kind::Path(path)) => path.shape.borrow().get(key).unwrap_or_default(),
            ("extra", _) => self.extra.borrow().at(key).clone(),
            _ => Value::Undefined,
        }
    }

    fn setMember(&self, topKey: &str, key: &Str, value: Value) {
        match (topKey, &self.kind) {
            ("", _) => self.setProp(key, value),
            ("style", _) => self.style.borrow_mut().set(key.clone(), value),
            ("shape", Kind::Path(path)) => {
                path.shape.borrow_mut().set(key, &value);
            }
            ("extra", _) => self.extra.borrow_mut().set(key.clone(), value),
            _ => {}
        }
    }

    /// `reverse`: If `true`, animate from the `target` to current state.
    fn animateToShallow(
        &self, topKey: Str, target: &Object, cfg: &ElementAnimateConfig, animationProps: AnimationProps,
        animators: &mut Vec<Rc<Animator>>, reverse: bool,
    ) {
        let additive = cfg.additive;
        let setToFinal = cfg.setToFinal;

        let mut animationKeys: Vec<Str> = Vec::new();
        for (innerKey, targetVal) in target.iter() {
            // An object with members to animate, but not a gradient
            let nested = targetVal.as_object().filter(|v| !v.at("colorStops").truthy());
            // The first two exist in all elements that can have them.
            let isObjectOfElement = topKey.is_empty()
                && (matches!(&**innerKey, "style" | "shape") || &**innerKey == "extra" && self.hasExtra());
            let exists = || isObjectOfElement || !self.getMember(&topKey, innerKey).is_nullish();
            let animates = || {
                isObjectOfElement || animationProps.is_none_or(|animationProps| animationProps(&topKey, innerKey))
            };
            if !targetVal.is_nullish() && exists() && animates() {
                match nested {
                    Some(nested) if isObjectOfElement => {
                        self.animateToShallow(innerKey.clone(), nested, cfg, animationProps, animators, reverse);
                    }
                    Some(_) => {
                        // logError('Only support 1 depth nest object animation.');
                        // Assign directly.
                        // TODO richText?
                        if !reverse {
                            self.setMember(&topKey, innerKey, targetVal.clone());
                            self.updateDuringAnimation(&topKey);
                        }
                    }
                    None => animationKeys.push(innerKey.clone()),
                }
            } else if !reverse {
                // Assign target value directly.
                self.setMember(&topKey, innerKey, targetVal.clone());
                self.updateDuringAnimation(&topKey);
                // Previous animation will be stopped on the changed keys.
                // So direct assign is also included.
                animationKeys.push(innerKey.clone());
            }
        }

        // Stop previous animations on the same property.
        if !additive && !animationKeys.is_empty() {
            // Stop exists animation on specific tracks. Only one animator available for each property.
            // TODO Should invoke previous animation callback?
            let mut i = 0;
            loop {
                // Find last animator animating same prop.
                let Some(animator) = self.animators.borrow().get(i).cloned() else { break };
                if animator.targetName.borrow().as_ref() == Some(&topKey) && animator.stopTracks(&animationKeys, false) {
                    // This animator can't be used.
                    self.animators.borrow_mut().retain(|a| !Rc::ptr_eq(a, &animator));
                }
                i += 1;
            }
        }

        // Ignore values not changed.
        // NOTE: Must filter it after previous animation stopped
        // and make sure the value to compare is using initial frame if animation is not started yet when setToFinal is used.
        if !cfg.force {
            animationKeys.retain(|key| !isValueSame(target.at(key), &self.getMember(&topKey, key)));
        }

        if animationKeys.is_empty()
            // cfg.force is mainly for keep invoking onframe and ondone callback even if animation is not necessary.
            // So if there is already has animators. There is no need to create another animator if not necessary.
            // Or it will always add one more with empty target.
            && !(cfg.force && animators.is_empty())
        {
            return;
        }

        let mut reversedTarget = None;
        let mut sourceClone = None;
        if reverse || setToFinal {
            // The present values, before they change below.
            let present: Object = animationKeys.iter().map(|k| (k.clone(), self.getMember(&topKey, k))).collect();
            if !(reverse && setToFinal) {
                // The usage of "animateFrom" expects that the element props has been updated dirctly to
                // "final" values outside, and input the "from" values here (i.e., in variable `target` here).
                // So here we assign the "from" values directly to element here (rather that in the next frame)
                // to prevent the "final" values from being read in any other places (like other running
                // animator during callbacks).
                // But if `setToFinal: true` this feature can not be satisfied.
                for innerKey in &animationKeys {
                    // `copyValue` of upstream leaves a typed array of the same length as it is.
                    let length = |value: &Value| value.native::<Vec<f64>>().map(|array| array.len());
                    let lengthOfTarget = length(target.at(innerKey));
                    if !reverse && lengthOfTarget.is_some() && lengthOfTarget == length(present.at(innerKey)) {
                        continue;
                    }
                    self.setMember(&topKey, innerKey, target.at(innerKey).clone());
                }
            }
            if reverse {
                reversedTarget = Some(present);
                sourceClone = setToFinal.then(|| target.clone());
            } else {
                sourceClone = Some(present);
            }
        }

        let animatorTarget = ElementTarget::new(self, topKey.clone());
        let additiveTo = additive.then(|| {
            // Use key string instead object reference because ref may be changed.
            self.animators.borrow().iter().filter(|a| a.targetName.borrow().as_ref() == Some(&topKey)).cloned().collect()
        });
        let animator = Animator::new(animatorTarget, false, false, additiveTo);

        *animator.targetName.borrow_mut() = Some(topKey.clone());
        *animator.scope.borrow_mut() = cfg.scope.clone();

        if let Some(source) = &sourceClone {
            animator.whenWithKeys(0.0, source, &animationKeys, None);
        }

        animator
            .whenWithKeys(cfg.duration.unwrap_or(500.0), reversedTarget.as_ref().unwrap_or(target), &animationKeys, None)
            .delay(cfg.delay.unwrap_or(0.0));

        self.addAnimator(&animator, topKey);
        animators.push(animator);
    }

    // ------------------------------------------------------------------

    /// Interface of getting the minimum bounding box.
    pub fn getBoundingRect(&self) -> BoundingRect {
        if let Some(rect) = self.hooks().and_then(|h| h.getBoundingRect(&self.el())) {
            return rect;
        }
        match &self.kind {
            Kind::Group(children) => crate::graphic::groupBoundingRect(&children.borrow()),
            Kind::Path(path) => self._pathBoundingRect(path),
            Kind::Image(_) => self._imageBoundingRect(),
            Kind::TSpan => self._tspanBoundingRect(),
            Kind::Text(text) => self._textBoundingRect(text),
            Kind::Incremental(data) => self._incrementalBoundingRect(data),
        }
    }
}

/// What `_applyStateObj` gets.
pub(crate) struct StateChange<'a> {
    pub stateName: &'a Str,
    /// None if the element goes back to normal.
    pub state: Option<&'a Object>,
    pub normalState: &'a Object,
    pub keepCurrentStates: bool,
    /// None if the element changes at once.
    pub transition: Option<ElementAnimateConfig>,
}

impl<'a> StateChange<'a> {
    pub fn needsRestoreToNormal(&self) -> bool {
        !(self.state.is_some() && self.keepCurrentStates)
    }

    /// `state && state[key]`
    pub fn member(&self, key: &str) -> &'a Value {
        self.state.map_or(jsvalue::undefined(), |state| state.at(key))
    }
}

/// The element, its style or its shape as the target of an animator.
struct ElementTarget {
    el: Weak<Element>,
    name: Str,
    /// Which of the styles or shapes that the element has had is the target
    version: Cell<u32>,
}

impl ElementTarget {
    fn new(el: &Element, name: Str) -> Rc<ElementTarget> {
        Rc::new(ElementTarget { el: el.__self.clone(), version: Cell::new(el.memberVersion(&name)), name })
    }
}

impl AnimationTarget for ElementTarget {
    fn getProp(&self, key: &str) -> Value {
        self.el.upgrade().map_or(Value::Undefined, |el| el.getMember(&self.name, key))
    }
    fn setProp(&self, key: &str, value: Value) {
        if let Some(el) = self.el.upgrade().filter(|el| el.memberVersion(&self.name) == self.version.get()) {
            el.setMember(&self.name, &Str::new(key), value);
        }
    }
    fn updateTarget(&self) {
        if let Some(el) = self.el.upgrade() {
            self.version.set(el.memberVersion(&self.name));
        }
    }
}

fn isValueSame(val1: &Value, val2: &Value) -> bool {
    if val1.strict_eq(val2) {
        return true;
    }
    // Only check 1 dimension array
    match (val1.as_array(), val2.as_array()) {
        (Some(a), Some(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.strict_eq(b)),
        // Typed arrays
        (None, None) => val1.native::<Vec<f64>>().is_some_and(|a| val2.native::<Vec<f64>>().is_some_and(|b| a == b)),
        _ => false,
    }
}

/// `{x, y, width, height}`
pub(crate) fn rectOf(value: &Value) -> Option<BoundingRect> {
    let member = |key: &str| value.get(key).to_number();
    value.is_object().then(|| BoundingRect { x: member("x"), y: member("y"), width: member("width"), height: member("height") })
}
