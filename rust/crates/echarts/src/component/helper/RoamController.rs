// Ported from echarts/src/component/helper/RoamController.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};
use zrender::core::{event as eventTool, Eventful, HandlerId};
use zrender::element::Draggable;
use zrender::handler::ZRRawEvent;
use zrender::{ElementEvent, ZRender};

use super::cursorHelper::onIrrelevantElement;
use super::interactionMutex;
use crate::core::{Api, ExtensionAPI};
use crate::model::ComponentModel;
use crate::util::graphic::retrieveZInfo;

/// `(e, x, y)`, upstream: `RoamPointerChecker`
pub type RoamPointerChecker = Rc<dyn Fn(&ElementEvent, f64, f64) -> bool>;

pub struct RoamOptionZInfo {
    // mandatory to provide z and zlevel and pointer checker criteria.
    pub component: Rc<ComponentModel>,
    pub z2: Option<f64>,
}

pub struct RoamOptionTriggerInfo {
    /// `RoamOptionMixin['roamTrigger']`: `'global'` or nullish
    pub roamTrigger: Value,
    // At present in all scenarios it can be supported.
    pub isInSelf: RoamPointerChecker,
    // Required if clipping is supported
    pub isInClip: Option<RoamPointerChecker>,
}

pub struct RoamOption {
    pub zInfo: RoamOptionZInfo,
    pub triggerInfo: RoamOptionTriggerInfo,
    pub api: Api,

    /// `boolean | 'ctrl' | 'shift' | 'alt'`, `Undefined` for the default
    pub zoomOnMouseWheel: Value,
    pub moveOnMouseMove: Value,
    pub moveOnMouseWheel: Value,
    /// If fixed the page when pan
    pub preventDefaultMouseMove: Option<bool>,

    /// Cursor styles. 'grab' and 'grabbing' by default.
    pub cursorGrab: Option<Str>,
    pub cursorGrabbing: Option<Str>,
}

impl RoamOption {
    pub fn new(zInfo: RoamOptionZInfo, triggerInfo: RoamOptionTriggerInfo, api: Api) -> RoamOption {
        RoamOption {
            zInfo,
            triggerInfo,
            api,
            zoomOnMouseWheel: Value::Undefined,
            moveOnMouseMove: Value::Undefined,
            moveOnMouseWheel: Value::Undefined,
            preventDefaultMouseMove: None,
            cursorGrab: None,
            cursorGrabbing: None,
        }
    }
}

struct ZInfoParsed {
    component: Rc<ComponentModel>,
    z: f64,
    zlevel: f64,
    z2: f64,
}

/// The three behavior flags, also for `RoamEventParams::isAvailableBehavior` of a listener that
/// several components share (the inside dataZoom).
#[derive(Clone, Default)]
pub struct RoamBehaviorSettings {
    pub zoomOnMouseWheel: Value,
    pub moveOnMouseMove: Value,
    pub moveOnMouseWheel: Value,
}

impl RoamBehaviorSettings {
    fn of(&self, behavior: &str) -> &Value {
        match behavior {
            "zoomOnMouseWheel" => &self.zoomOnMouseWheel,
            "moveOnMouseMove" => &self.moveOnMouseMove,
            "moveOnMouseWheel" => &self.moveOnMouseWheel,
            _ => jsvalue::undefined(),
        }
    }
}

/// upstream: `RoamSetting`
struct RoamSetting {
    triggerInfo: RoamOptionTriggerInfo,
    // (Weak: the api is the chart, which owns the view that owns this controller.)
    api: Weak<dyn ExtensionAPI>,
    behavior: RoamBehaviorSettings,
    preventDefaultMouseMove: bool,
    cursorGrab: Str,
    cursorGrabbing: Str,
    zInfoParsed: ZInfoParsed,
}

/// upstream: `RoamEventParams`, the parameters of 'zoom', 'scrollMove' and 'pan' in one struct;
/// an event only fills its own members.
#[derive(Clone, Default)]
pub struct RoamEventParams {
    // 'zoom'
    pub scale: f64,
    // 'scrollMove'
    pub scrollDelta: f64,
    // 'zoom' | 'scrollMove'
    pub originX: f64,
    pub originY: f64,
    // 'pan'
    pub dx: f64,
    pub dy: f64,
    pub oldX: f64,
    pub oldY: f64,
    pub newX: f64,
    pub newY: f64,

    pub isAvailableBehavior: Option<Rc<dyn Fn(&RoamBehaviorSettings) -> bool>>,
}

type RoamControllerZREventListener = Rc<dyn Fn(&ElementEvent)>;

/// An manager of zoom and pan(darg) hehavior.
/// But it is not responsible for updating the view, since view updates vary and can
/// not be handled in a uniform way.
///
/// Note: regarding view updates:
///  - Transformabe views typically use `coord/View` (e.g., geo and series.graph roaming).
///    Some commonly used view update logic has been organized into `roamHelper.ts`.
///  - Non-transformable views handle updates themselves, possibly involving re-layout,
///    (e.g., treemap).
///  - Some scenarios do not require transformation (e.g., dataZoom roaming for cartesian,
///    brush component).
pub struct RoamController {
    /// upstream: `extends Eventful<RoamEventDefinition>`: 'zoom', 'scrollMove' and 'pan'
    pub events: Eventful<RoamEventParams>,

    _zr: Weak<ZRender>,

    _opt: RefCell<Option<RoamSetting>>,

    _dragging: Cell<bool>,

    _pinching: Cell<bool>,

    _x: Cell<f64>,

    _y: Cell<f64>,

    /// (Never assigned, as upstream: the quick optimization of `enable` never takes effect.)
    _controlType: RefCell<Value>,

    _enabled: Cell<bool>,

    // Avoid two roamController bind the same handler
    mousedownHandler: RoamControllerZREventListener,
    mousemoveHandler: RoamControllerZREventListener,
    mouseupHandler: RoamControllerZREventListener,
    mousewheelHandler: RoamControllerZREventListener,
    pinchHandler: RoamControllerZREventListener,
}

impl RoamController {
    pub fn new(zr: &Rc<ZRender>) -> Rc<RoamController> {
        Rc::new_cyclic(|this: &Weak<RoamController>| {
            let bind = |handler: fn(&RoamController, &ElementEvent)| -> RoamControllerZREventListener {
                let this = this.clone();
                Rc::new(move |e| {
                    if let Some(this) = this.upgrade() {
                        handler(&this, e);
                    }
                })
            };
            RoamController {
                events: Eventful::default(),
                _zr: Rc::downgrade(zr),
                _opt: RefCell::new(None),
                _dragging: Cell::new(false),
                _pinching: Cell::new(false),
                _x: Cell::new(0.0),
                _y: Cell::new(0.0),
                _controlType: RefCell::new(Value::Undefined),
                _enabled: Cell::new(false),
                mousedownHandler: bind(RoamController::_mousedownHandler),
                mousemoveHandler: bind(RoamController::_mousemoveHandler),
                mouseupHandler: bind(RoamController::_mouseupHandler),
                mousewheelHandler: bind(RoamController::_mousewheelHandler),
                pinchHandler: bind(RoamController::_pinchHandler),
            }
        })
    }

    /// Notice:
    ///  - only enable needed types. For example, if 'zoom'
    ///    is not needed, 'zoom' should not be enabled, otherwise
    ///    default mousewheel behaviour (scroll page) will be disabled.
    ///  - This method is idempotent.
    ///
    /// `controlType`: `RoamOptionMixin['roam']`: `true`, `false`, `'move'`/`'pan'`, `'scale'`/`'zoom'`
    pub fn enable(&self, controlType: Value, rawOpt: RoamOption) {
        let zInfo = rawOpt.zInfo;
        let [z, zlevel] = retrieveZInfo(&zInfo.component);
        let zInfoParsed = ZInfoParsed {
            component: zInfo.component,
            z,
            zlevel,
            // By default roam controller is the lowest z2 comparing to other elememts in a component.
            z2: zInfo.z2.unwrap_or(f64::NEG_INFINITY),
        };

        self._opt.replace(Some(RoamSetting {
            triggerInfo: rawOpt.triggerInfo,
            api: Rc::downgrade(&rawOpt.api),
            behavior: RoamBehaviorSettings {
                zoomOnMouseWheel: rawOpt.zoomOnMouseWheel.or(true),
                moveOnMouseMove: rawOpt.moveOnMouseMove.or(true),
                // By default, wheel do not trigger move.
                moveOnMouseWheel: rawOpt.moveOnMouseWheel.or(false),
            },
            preventDefaultMouseMove: rawOpt.preventDefaultMouseMove.unwrap_or(true),
            zInfoParsed,
            cursorGrab: rawOpt.cursorGrab.unwrap_or_else(|| "grab".into()), // CSS cursor 'grab'
            cursorGrabbing: rawOpt.cursorGrabbing.unwrap_or_else(|| "grabbing".into()), // CSS cursor 'grabbing'
        }));

        let controlType = if controlType.is_nullish() { true.into() } else { controlType };

        // A quick optimization for repeatedly calling `enable` during roaming.
        // Assert `disable` is only affected by `controlType`.
        if !self._enabled.get() || *self._controlType.borrow() != controlType {
            // Disable previous first
            self.disable();

            self._enabled.set(true);
            let Some(zr) = self._zr.upgrade() else { return };
            let zInfoParsed = self._opt.borrow();
            let zInfoParsed = &zInfoParsed.as_ref().expect("just set").zInfoParsed;
            if controlType.as_bool() == Some(true) || controlType.is("move") || controlType.is("pan") {
                addRoamZrListener(&zr, "mousedown", &self.mousedownHandler, zInfoParsed);
                addRoamZrListener(&zr, "mousemove", &self.mousemoveHandler, zInfoParsed);
                addRoamZrListener(&zr, "mouseup", &self.mouseupHandler, zInfoParsed);
            }
            if controlType.as_bool() == Some(true) || controlType.is("scale") || controlType.is("zoom") {
                addRoamZrListener(&zr, "mousewheel", &self.mousewheelHandler, zInfoParsed);
                addRoamZrListener(&zr, "pinch", &self.pinchHandler, zInfoParsed);
            }
        }
    }

    pub fn disable(&self) {
        if self._enabled.get() {
            self._enabled.set(false);
            let Some(zr) = self._zr.upgrade() else { return };
            removeRoamZrListener(&zr, "mousedown", &self.mousedownHandler);
            removeRoamZrListener(&zr, "mousemove", &self.mousemoveHandler);
            removeRoamZrListener(&zr, "mouseup", &self.mouseupHandler);
            removeRoamZrListener(&zr, "mousewheel", &self.mousewheelHandler);
            removeRoamZrListener(&zr, "pinch", &self.pinchHandler);
        }
    }

    pub fn isDragging(&self) -> bool {
        self._dragging.get()
    }

    pub fn isPinching(&self) -> bool {
        self._pinching.get()
    }

    fn _checkPointer(&self, e: &ElementEvent, x: f64, y: f64) -> bool {
        let opt = self._opt.borrow();
        let Some(opt) = opt.as_ref() else { return false };

        let zInfoParsed = &opt.zInfoParsed;
        if opt.api.upgrade().is_some_and(|api| onIrrelevantElement(e, &api, &zInfoParsed.component)) {
            return false;
        }

        let triggerInfo = &opt.triggerInfo;
        let roamTrigger = &triggerInfo.roamTrigger;
        let mut inArea = false;
        if roamTrigger.is("global") {
            inArea = true;
        }
        if !inArea {
            inArea = (triggerInfo.isInSelf)(e, x, y);
        }
        if inArea && triggerInfo.isInClip.as_ref().is_some_and(|isInClip| !isInClip(e, x, y)) {
            inArea = false;
        }
        inArea
    }

    fn _decideCursorStyle(&self, e: &ElementEvent, x: f64, y: f64, forReverse: bool) -> Option<Str> {
        // If this cursor style decision is not strictly consistent with zrender,
        // it's fine - zr will set the cursor on the next mousemove.

        // This `grab` cursor style should take the lowest precedence. If the hovring element already
        // have a cursor, zrender will set it to be non-'default' before entering this handler.
        // (note, e.target is never silent, e.topTarget can be silent be irrelevant.)
        let target = &e.target;
        if target.is_none() && self._checkPointer(e, x, y) {
            // To indicate users that this area is draggable, otherwise users probably cannot kwown
            // that when hovering out of the shape but still inside the bounding rect.
            return self._opt.borrow().as_ref().map(|opt| opt.cursorGrab.clone());
        }
        if forReverse {
            let cursor = target.as_ref().map(|target| target.cursor.borrow().clone()).filter(|cursor| !cursor.is_empty());
            return Some(cursor.unwrap_or_else(|| "default".into()));
        }
        None
    }

    pub fn dispose(&self) {
        self.disable();
    }

    fn _mousedownHandler(&self, e: &ElementEvent) {
        if eventTool::isMiddleOrRightButtonOnMouseUpDown(&e.event) || eventConsumed(e) {
            return;
        }

        let mut el = e.target.clone();
        while let Some(current) = el {
            if current.draggable.get() != Draggable::No {
                return;
            }
            // check if host is draggable
            el = current.hostTarget().or_else(|| current.parent());
        }

        let x = e.offsetX;
        let y = e.offsetY;

        // To determine dragging start, only by checking on mosedown, but not mousemove.
        // Mouse can be out of target when mouse moving.
        if self._checkPointer(e, x, y) {
            self._x.set(x);
            self._y.set(y);
            self._dragging.set(true);
        }
    }

    fn _mousemoveHandler(&self, e: &ElementEvent) {
        let Some(zr) = self._zr.upgrade() else { return };
        if e.gestureEvent.as_deref() == Some("pinch") || interactionMutex::isTaken(&zr, "globalPan") || eventConsumed(e) {
            return;
        }

        let x = e.offsetX;
        let y = e.offsetY;

        let available = self
            ._opt
            .borrow()
            .as_ref()
            .is_some_and(|opt| isAvailableBehavior(Some("moveOnMouseMove"), e, &opt.behavior));
        if !self._dragging.get() || !available {
            if let Some(cursorStyle) = self._decideCursorStyle(e, x, y, false) {
                zr.setCursorStyle(&cursorStyle);
            }
            return;
        }

        let (cursorGrabbing, preventDefaultMouseMove) = {
            let opt = self._opt.borrow();
            let opt = opt.as_ref().expect("the behavior check found the setting");
            (opt.cursorGrabbing.clone(), opt.preventDefaultMouseMove)
        };
        zr.setCursorStyle(&cursorGrabbing);

        let oldX = self._x.get();
        let oldY = self._y.get();

        let dx = x - oldX;
        let dy = y - oldY;

        self._x.set(x);
        self._y.set(y);

        if preventDefaultMouseMove {
            e.stop();
        }
        e.__ecRoamConsumed.set(true);

        trigger(
            self,
            "pan",
            Some("moveOnMouseMove"),
            e,
            RoamEventParams { dx, dy, oldX, oldY, newX: x, newY: y, ..Default::default() },
        );
    }

    fn _mouseupHandler(&self, e: &ElementEvent) {
        if eventConsumed(e) {
            return;
        }
        let Some(zr) = self._zr.upgrade() else { return };
        if !eventTool::isMiddleOrRightButtonOnMouseUpDown(&e.event) {
            self._dragging.set(false);

            if let Some(cursorStyle) = self._decideCursorStyle(e, e.offsetX, e.offsetY, true) {
                zr.setCursorStyle(&cursorStyle);
            }
        }
    }

    fn _mousewheelHandler(&self, e: &ElementEvent) {
        if eventConsumed(e) {
            return;
        }

        let (shouldZoom, shouldMove) = {
            let opt = self._opt.borrow();
            let Some(opt) = opt.as_ref() else { return };
            (
                isAvailableBehavior(Some("zoomOnMouseWheel"), e, &opt.behavior),
                isAvailableBehavior(Some("moveOnMouseWheel"), e, &opt.behavior),
            )
        };
        let wheelDelta = e.wheelDelta;
        let absWheelDeltaDelta = wheelDelta.abs();
        let originX = e.offsetX;
        let originY = e.offsetY;

        // wheelDelta maybe -0 in chrome mac.
        if wheelDelta == 0.0 || (!shouldZoom && !shouldMove) {
            return;
        }

        // If both `shouldZoom` and `shouldMove` is true, trigger
        // their event both, and the final behavior is determined
        // by event listener themselves.

        if shouldZoom {
            // Convenience:
            // Mac and VM Windows on Mac: scroll up: zoom out.
            // Windows: scroll up: zoom in.

            // FIXME: Should do more test in different environment.
            // wheelDelta is too complicated in difference nvironment
            // (https://developer.mozilla.org/en-US/docs/Web/Events/mousewheel),
            // although it has been normallized by zrender.
            // wheelDelta of mouse wheel is bigger than touch pad.
            let factor = if absWheelDeltaDelta > 3.0 {
                1.4
            } else if absWheelDeltaDelta > 1.0 {
                1.2
            } else {
                1.1
            };
            let scale = if wheelDelta > 0.0 { factor } else { 1.0 / factor };
            self._checkTriggerMoveZoom(
                "zoom",
                Some("zoomOnMouseWheel"),
                e,
                RoamEventParams { scale, originX, originY, ..Default::default() },
            );
        }

        if shouldMove {
            // FIXME: Should do more test in different environment.
            let absDelta = wheelDelta.abs();
            // wheelDelta of mouse wheel is bigger than touch pad.
            let scrollDelta = (if wheelDelta > 0.0 { 1.0 } else { -1.0 })
                * (if absDelta > 3.0 {
                    0.4
                } else if absDelta > 1.0 {
                    0.15
                } else {
                    0.05
                });
            self._checkTriggerMoveZoom(
                "scrollMove",
                Some("moveOnMouseWheel"),
                e,
                RoamEventParams { scrollDelta, originX, originY, ..Default::default() },
            );
        }
    }

    fn _pinchHandler(&self, e: &ElementEvent) {
        let Some(zr) = self._zr.upgrade() else { return };
        if interactionMutex::isTaken(&zr, "globalPan") || eventConsumed(e) {
            return;
        }
        let scale = if e.pinchScale > 1.0 { 1.1 } else { 1.0 / 1.1 };
        self._checkTriggerMoveZoom(
            "zoom",
            None,
            e,
            RoamEventParams { scale, originX: e.pinchX, originY: e.pinchY, ..Default::default() },
        );
    }

    /// `eventName`: 'scrollMove' or 'zoom'
    fn _checkTriggerMoveZoom(
        &self,
        eventName: &str,
        behaviorToCheck: Option<&'static str>,
        e: &ElementEvent,
        contollerEvent: RoamEventParams,
    ) {
        if self._checkPointer(e, contollerEvent.originX, contollerEvent.originY) {
            // When mouse is out of roamController rect,
            // default befavoius should not be be disabled, otherwise
            // page sliding is disabled, contrary to expectation.
            e.stop();
            e.__ecRoamConsumed.set(true);

            trigger(self, eventName, behaviorToCheck, e, contollerEvent);
        }
    }
}

fn eventConsumed(e: &ElementEvent) -> bool {
    e.__ecRoamConsumed.get()
}

struct RoamControllerListenerItem {
    listener: RoamControllerZREventListener,
    // Of `zInfoParsed`; only the numbers, so that the store does not keep models alive.
    zlevel: f64,
    z: f64,
    z2: f64,
}

/// upstream: `innerZrStore = makeInner<…, ZRenderType>()`; `ensureZrStore` is `zr.inner()`.
#[derive(Default)]
struct RoamZrStore {
    roam: RefCell<HashMap<&'static str, Vec<RoamControllerListenerItem>>>,
    uniform: RefCell<HashMap<&'static str, HandlerId>>,
}

/// Listeners are sorted by z2/z/zlevel in descending order.
/// This decides the precedence between different roam controllers if they are overlapped.
///
/// [MEMO]: It's not easy to perfectly reconcile the conflicts caused by overlap.
///  - Consider cases:
///    - Multiple roam controllers overlapped.
///      - Usually only the topmost can trigger roam.
///    - Roam controllers overlap with other zr elements:
///      - zr elements are relevant or irrelevent to the host of the roam controller. e.g., axis split line
///        or series elements is relevant to a cartesian and should trigger roam.
///      - zr elements is above or below the roam controller host, which affects the precedence of interaction.
///      - zr elements may not silent only for triggering tooltip by hovering, which is available to roam;
///        or may not silent for click, where roam is not preferable.
///  - Approach - `addRoamZrListener+pointerChecker+onIrrelevantElement` (currently used):
///    - Resolve the precedence between different roam controllers
///    - But cannot prevent the handling on other zr elements that under the roam controller in z-order.
///  - Approach - "use an invisible zr elements to receive the zr events to trigger roam":
///    - More complicated in impl.
///    - May cause bad cases where zr event cannot be receive due to other non-silient zr elements covering it.
fn addRoamZrListener(
    zr: &Rc<ZRender>,
    eventType: &'static str,
    listener: &RoamControllerZREventListener,
    zInfoParsed: &ZInfoParsed,
) {
    let store = zr.inner::<RoamZrStore>();
    {
        let mut roam = store.roam.borrow_mut();
        let listenerList = roam.entry(eventType).or_default();
        // What `a || b` is for the differences of numbers: 0 and NaN fall through.
        let truthy = |value: f64| value != 0.0 && !value.is_nan();
        let mut idx = 0;
        while idx < listenerList.len() {
            let currZInfo = &listenerList[idx];
            let zlevelDiff = currZInfo.zlevel - zInfoParsed.zlevel;
            let zDiff = currZInfo.z - zInfoParsed.z;
            let diff = if truthy(zlevelDiff) {
                zlevelDiff
            } else if truthy(zDiff) {
                zDiff
            } else {
                currZInfo.z2 - zInfoParsed.z2
            };
            // If all equals, the latter added one has a higher precedence.
            if diff <= 0.0 {
                break;
            }
            idx += 1;
        }
        let item = RoamControllerListenerItem {
            listener: listener.clone(),
            zlevel: zInfoParsed.zlevel,
            z: zInfoParsed.z,
            z2: zInfoParsed.z2,
        };
        listenerList.insert(idx, item);
    }
    ensureUniformListener(zr, eventType);
}

fn removeRoamZrListener(zr: &Rc<ZRender>, eventType: &'static str, listener: &RoamControllerZREventListener) {
    let store = zr.inner::<RoamZrStore>();
    let becameEmpty = {
        let mut roam = store.roam.borrow_mut();
        let Some(listenerList) = roam.get_mut(eventType) else { return };
        let Some(idx) = listenerList.iter().position(|item| Rc::ptr_eq(&item.listener, listener)) else { return };
        listenerList.remove(idx);
        listenerList.is_empty()
    };
    if becameEmpty {
        removeUniformListener(zr, eventType);
    }
}

fn ensureUniformListener(zr: &Rc<ZRender>, eventType: &'static str) {
    let store = zr.inner::<RoamZrStore>();
    if store.uniform.borrow().contains_key(eventType) {
        return;
    }
    let storeOfListener = store.clone();
    let id = zr.handler.events.on(eventType, move |event| {
        // (A copy of the listeners: one of them may enable or disable a controller.)
        let listenerList: Vec<RoamControllerZREventListener> = storeOfListener
            .roam
            .borrow()
            .get(eventType)
            .map(|listenerList| listenerList.iter().map(|item| item.listener.clone()).collect())
            .unwrap_or_default();
        for listener in listenerList {
            listener(event);
        }
    });
    store.uniform.borrow_mut().insert(eventType, id);
}

fn removeUniformListener(zr: &Rc<ZRender>, eventType: &'static str) {
    let store = zr.inner::<RoamZrStore>();
    let id = store.uniform.borrow_mut().remove(eventType);
    if let Some(id) = id {
        zr.handler.events.off(Some(eventType), Some(id));
    }
}

fn trigger(
    controller: &RoamController,
    eventName: &str,
    behaviorToCheck: Option<&'static str>,
    e: &ElementEvent,
    mut contollerEvent: RoamEventParams,
) {
    // Also provide behavior checker for event listener, for some case that
    // multiple components share one listener.
    let event = e.event.clone();
    contollerEvent.isAvailableBehavior =
        Some(Rc::new(move |settings| isAvailableBehaviorOf(behaviorToCheck, &event, settings)));
    controller.events.trigger(eventName, &contollerEvent);
}

// settings: {
//     zoomOnMouseWheel
//     moveOnMouseMove
//     moveOnMouseWheel
// }
// The value can be: true / false / 'shift' / 'ctrl' / 'alt'.
fn isAvailableBehavior(behaviorToCheck: Option<&str>, e: &ElementEvent, settings: &RoamBehaviorSettings) -> bool {
    isAvailableBehaviorOf(behaviorToCheck, &e.event, settings)
}

fn isAvailableBehaviorOf(behaviorToCheck: Option<&str>, event: &ZRRawEvent, settings: &RoamBehaviorSettings) -> bool {
    let Some(behaviorToCheck) = behaviorToCheck else { return true };
    let setting = settings.of(behaviorToCheck);
    setting.truthy()
        && match setting.as_str() {
            None => true,
            Some("shift") => event.shiftKey,
            Some("ctrl") => event.ctrlKey,
            Some("alt") => event.altKey,
            Some(_) => false,
        }
}
