// Ported from zrender/src/Handler.ts, zrender/src/mixin/Draggable.ts and zrender/src/core/GestureMgr.ts
// — keep in sync with upstream
//! See upstream for `DRAG_OUTSIDE`: the host goes on sending `mousemove` and `mouseup` while a button or a finger that
//! went down inside is outside of the view.

use crate::core::{vector, BoundingRect, Eventful};
use crate::element::{Draggable, El, Element, ElementEvent};
use crate::zrender::ZRender;
use jsvalue::Str;
use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::{Rc, Weak};

/// What the host knows about an event of a pointer.
///
/// upstream: `ZRRawEvent`, the event of the browser with additions. Its proxy is `dom/HandlerProxy.ts`.
#[derive(Debug, Clone, Default)]
pub struct ZRRawEvent {
    pub zrX: f64,
    pub zrY: f64,
    /// Of a wheel: 1 is one step away from the user.
    pub zrDelta: f64,
    pub zrByTouch: bool,
    /// 1: left, 2: middle, 3: right button
    pub which: u32,
    pub ctrlKey: bool,
    pub shiftKey: bool,
    pub altKey: bool,
    pub zrEventControl: ZREventControl,
    /// The positions of all fingers
    pub touches: Vec<[f64; 2]>,
    /// `event.preventDefault()` has been called: the system should not use the event for something else.
    pub defaultPrevented: Rc<Cell<bool>>,
}

/// Of `mouseout`
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ZREventControl {
    #[default]
    Both,
    NoGlobalout,
    OnlyGlobalout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureStage {
    Start,
    Change,
    End,
}

#[derive(Clone, Default)]
pub struct HoveredResult {
    pub x: f64,
    pub y: f64,
    pub target: Option<El>,
    pub topTarget: Option<El>,
}

struct TrackItem {
    points: Vec<[f64; 2]>,
    target: Option<El>,
}

#[derive(Default)]
pub struct Handler {
    pub events: Eventful<ElementEvent>,
    zr: Weak<ZRender>,

    _hovered: RefCell<HoveredResult>,
    _pointerSize: Cell<f64>,

    _downEl: RefCell<Option<El>>,
    _upEl: RefCell<Option<El>>,
    _downPoint: Cell<Option<[f64; 2]>>,

    // GestureMgr
    _track: RefCell<Vec<TrackItem>>,

    // Draggable
    _draggingTarget: RefCell<Option<El>>,
    _dropTarget: RefCell<Option<El>>,
    _dragPoint: Cell<[f64; 2]>,

    /// upstream: `proxy.setCursor`
    setCursor: RefCell<Option<Rc<dyn Fn(&str)>>>,
}

fn sameEl(a: &Option<El>, b: &Option<El>) -> bool {
    a.as_ref().map(Rc::as_ptr) == b.as_ref().map(Rc::as_ptr)
}

impl Handler {
    /// `pointerSize`: 0 if a pointer is a point.
    pub(crate) fn new(zr: Weak<ZRender>, pointerSize: f64) -> Handler {
        Handler { zr, _pointerSize: Cell::new(pointerSize), ..Default::default() }
    }

    /// upstream: only in the constructor
    pub fn setPointerSize(&self, pointerSize: f64) {
        self._pointerSize.set(pointerSize);
    }

    /// The host shows the cursor.
    pub fn onCursor(&self, setCursor: impl Fn(&str) + 'static) {
        *self.setCursor.borrow_mut() = Some(Rc::new(setCursor));
    }

    /// Calls what upstream has registered with `handler.on` for `eventName`.
    pub fn dispatch(&self, eventName: &'static str, event: &ZRRawEvent) {
        match eventName {
            "mousemove" => self.mousemove(event),
            "mouseout" => self.mouseout(event),
            _ => self.common(eventName, event),
        }
    }

    fn mousemove(&self, event: &ZRRawEvent) {
        let x = event.zrX;
        let y = event.zrY;

        let isOutside = self.isOutsideBoundary(x, y);

        let mut lastHovered = self._hovered.borrow().clone();

        // If lastHoveredTarget is removed from zr (detected by '__zr') by some API call
        // (like 'setOption' or 'dispatchAction') in event handlers, we should find
        // lastHovered again here. Otherwise 'mouseout' can not be triggered normally.
        // See #6198.
        if lastHovered.target.as_ref().is_some_and(|target| target.zr().is_none()) {
            lastHovered = self.findHover(lastHovered.x, lastHovered.y, None);
        }

        let hovered = if isOutside { HoveredResult { x, y, ..Default::default() } } else { self.findHover(x, y, None) };
        *self._hovered.borrow_mut() = hovered.clone();

        let cursor = hovered.target.as_ref().map(|target| target.cursor.borrow().clone());
        self.setCursorStyle(cursor.as_deref().unwrap_or("default"));

        // Mouse out on previous hovered element
        let changed = !sameEl(&hovered.target, &lastHovered.target);
        if lastHovered.target.is_some() && changed {
            self.dispatchToElement(&lastHovered, "mouseout".into(), event);
        }

        // Mouse moving on one element
        self.dispatchToElement(&hovered, "mousemove".into(), event);

        // Mouse over on a new element
        if hovered.target.is_some() && changed {
            self.dispatchToElement(&hovered, "mouseover".into(), event);
        }
    }

    fn mouseout(&self, event: &ZRRawEvent) {
        if event.zrEventControl != ZREventControl::OnlyGlobalout {
            let hovered = self._hovered.borrow().clone();
            self.dispatchToElement(&hovered, "mouseout".into(), event);
        }

        if event.zrEventControl != ZREventControl::NoGlobalout {
            // FIXME: if the pointer moving from the extra doms to realy "outside",
            // the `globalout` should have been triggered. But currently not.
            self.trigger(&makeEventPacket("globalout".into(), &HoveredResult::default(), event));
        }
    }

    // Common handlers
    fn common(&self, name: &'static str, event: &ZRRawEvent) {
        let isOutside = self.isOutsideBoundary(event.zrX, event.zrY);

        let mut hovered = HoveredResult::default();
        if name != "mouseup" || !isOutside {
            // Find hover again to avoid click event is dispatched manually. Or click is triggered without mouseover
            hovered = self.findHover(event.zrX, event.zrY, None);
        }

        match name {
            "mousedown" => {
                *self._downEl.borrow_mut() = hovered.target.clone();
                self._downPoint.set(Some([event.zrX, event.zrY]));
                // In case click triggered before mouseup
                *self._upEl.borrow_mut() = hovered.target.clone();
            }
            "mouseup" => *self._upEl.borrow_mut() = hovered.target.clone(),
            "click" => {
                // Original click event is triggered on the whole canvas element,
                // including the case that `mousedown` - `mousemove` - `mouseup`,
                // which should be filtered, otherwise it will bring trouble to
                // pan and zoom.
                let near = self
                    ._downPoint
                    .get()
                    // Arbitrary value
                    .is_some_and(|p| vector::distance(p, [event.zrX, event.zrY]) <= 4.0);
                if !sameEl(&self._downEl.borrow(), &self._upEl.borrow()) || !near {
                    return;
                }
                self._downPoint.set(None);
            }
            _ => {}
        }

        self.dispatchToElement(&hovered, name.into(), event);
    }

    /// Resize
    pub(crate) fn resize(&self) {
        *self._hovered.borrow_mut() = HoveredResult::default();
    }

    /// Dispose
    pub(crate) fn dispose(&self) {
        self.events.off(None, None);
        self.resize();
        for el in [&self._downEl, &self._upEl, &self._draggingTarget, &self._dropTarget] {
            el.borrow_mut().take();
        }
        self._track.borrow_mut().clear();
        self.setCursor.borrow_mut().take();
    }

    /// 设置默认的cursor style
    ///
    /// `cursorStyle`: 例如 crosshair，默认为 'default'
    pub fn setCursorStyle(&self, cursorStyle: &str) {
        let setCursor = self.setCursor.borrow().clone();
        if let Some(setCursor) = setCursor {
            setCursor(cursorStyle);
        }
    }

    /// 事件分发代理
    ///
    /// `targetInfo`: 目标图形元素
    pub fn dispatchToElement(&self, targetInfo: &HoveredResult, eventName: Str, event: &ZRRawEvent) {
        let mut el = targetInfo.target.clone();
        if el.as_ref().is_some_and(|el| el.silent.get()) {
            return;
        }
        let eventPacket = makeEventPacket(eventName.clone(), targetInfo, event);
        // A child does not keep its parent alive here. If a listener removes the elements (a click that renders
        // a component again), the listeners after it still have to find the parents of the target.
        let mut path = Vec::new();

        while let Some(current) = el {
            // upstream calls a member like `onclick` first. Use `events.on` for these.
            current.events.trigger(&eventName, &eventPacket);

            // Bubble to the host if on the textContent.
            // PENDING
            el = current.hostTarget().or_else(|| current.parent());

            if eventPacket.cancelBubble.get() {
                return;
            }
            path.push(current);
        }

        // 冒泡到顶级 zrender 对象
        self.trigger(&eventPacket);
    }

    pub fn trigger(&self, event: &ElementEvent) {
        // upstream: `Draggable` is the first one that listens.
        match &*event.type_ {
            "mousedown" => self._dragStart(event),
            "mousemove" => self._drag(event),
            "mouseup" => self._dragEnd(event),
            _ => {}
        }
        self.events.trigger(&event.type_, event);
    }

    pub fn findHover(&self, x: f64, y: f64, exclude: Option<&El>) -> HoveredResult {
        let mut out = HoveredResult { x, y, ..Default::default() };
        let Some(zr) = self.zr.upgrade() else { return out };
        let list: Vec<El> = zr.storage.getDisplayList(false, false).clone();
        setHoverTarget(&list, &mut out, x, y, exclude);

        let pointerSize = self._pointerSize.get();
        if pointerSize == 0.0 || out.target.is_some() {
            return out;
        }

        // If no element at pointer position, check intersection with
        // elements with pointer enlarged by target size.
        let targetSizeHalf = pointerSize / 2.0;
        let pointerRect = BoundingRect::new(x - targetSizeHalf, y - targetSizeHalf, pointerSize, pointerSize);
        let mut candidates: Vec<El> = list
            .iter()
            .rev()
            .filter(|el| {
                if exclude.is_some_and(|exclude| exclude.is(el))
                    || el.ignore.get()
                    || el.ignoreCoarsePointer.get()
                    // If an element ignores, its textContent should also ignore.
                    // TSpan's parent is not a Group but a ZRText.
                    // See Text.js _getOrCreateChild
                    || el.parent().is_some_and(|parent| parent.ignoreCoarsePointer.get())
                {
                    return false;
                }
                let mut rect = el.getBoundingRect();
                rect.applyTransform(el.transform().as_ref());
                BoundingRect::intersect(&rect, &pointerRect, None, &Default::default(), None)
            })
            .cloned()
            .collect();
        candidates.shrink_to_fit();

        // If there are elements whose bounding boxes are near the pointer,
        // use the most top one that intersects with the enlarged pointer.
        if !candidates.is_empty() {
            let rStep = 4.0;
            let thetaStep = PI / 12.0;
            let mut r = 0.0;
            while r < targetSizeHalf {
                let mut theta = 0.0;
                while theta < PI * 2.0 {
                    let x1 = x + r * f64::cos(theta);
                    let y1 = y + r * f64::sin(theta);
                    setHoverTarget(&candidates, &mut out, x1, y1, exclude);
                    if out.target.is_some() {
                        return out;
                    }
                    theta += thetaStep;
                }
                r += rStep;
            }
        }

        out
    }

    /// `stage`: of the fingers, None if the event is only for the gesture.
    pub fn processGesture(&self, event: &ZRRawEvent, stage: Option<GestureStage>) {
        if stage == Some(GestureStage::Start) {
            self._track.borrow_mut().clear();
        }

        let target = self.findHover(event.zrX, event.zrY, None).target;
        self._track.borrow_mut().push(TrackItem { points: event.touches.clone(), target });
        let pinch = recognizePinch(&self._track.borrow());

        if stage == Some(GestureStage::End) {
            self._track.borrow_mut().clear();
        }

        // Do not do any preventDefault here. Upper application do that if necessary.
        if let Some((target, pinchScale, pinchCenter)) = pinch {
            let res = HoveredResult { target, ..Default::default() };
            // upstream writes these members into the event.
            let mut packet = makeEventPacket("pinch".into(), &res, event);
            packet.gestureEvent = Some("pinch".into());
            packet.pinchScale = pinchScale;
            packet.pinchX = pinchCenter[0];
            packet.pinchY = pinchCenter[1];
            self.dispatchGesture(res.target, &packet);
        }
    }

    /// A pinch that the platform recognized itself, with the scale since the last report. The zrender
    /// recognizer (`processGesture`) must not see the second finger then, or every step comes twice.
    ///
    /// upstream: the commented-out `onMSGestureChange` of HandlerProxy.ts dispatches a `pinch` to the
    /// hovered element.
    pub fn pinch(&self, event: &ZRRawEvent, pinchScale: f64) {
        let res = HoveredResult { target: self.findHover(event.zrX, event.zrY, None).target, ..Default::default() };
        let mut packet = makeEventPacket("pinch".into(), &res, event);
        packet.gestureEvent = Some("pinch".into());
        packet.pinchScale = pinchScale;
        packet.pinchX = event.zrX;
        packet.pinchY = event.zrY;
        self.dispatchGesture(res.target.clone(), &packet);
    }

    /// `dispatchToElement` with an event that already exists.
    fn dispatchGesture(&self, mut el: Option<El>, eventPacket: &ElementEvent) {
        if el.as_ref().is_some_and(|el| el.silent.get()) {
            return;
        }
        while let Some(current) = el {
            current.events.trigger(&eventPacket.type_, eventPacket);
            el = current.hostTarget().or_else(|| current.parent());
            if eventPacket.cancelBubble.get() {
                return;
            }
        }
        self.trigger(eventPacket);
    }

    /// See [DRAG_OUTSIDE].
    fn isOutsideBoundary(&self, x: f64, y: f64) -> bool {
        let Some(zr) = self.zr.upgrade() else { return true };
        x < 0.0 || x > zr.painter.getWidth() || y < 0.0 || y > zr.painter.getHeight()
    }

    // ------------------------------------------------------------------ Draggable
    // FIXME Draggable on element which has parent rotation or scale

    /// (Not in upstream.) Whether an element is being dragged. A host keeps the gesture from an enclosing scroll view then.
    pub fn isDragging(&self) -> bool {
        self._draggingTarget.borrow().is_some()
    }

    fn _dragStart(&self, e: &ElementEvent) {
        let mut draggingTarget = e.target.clone();
        // Find if there is draggable in the ancestor
        while let Some(target) = draggingTarget.clone().filter(|t| t.draggable.get() == Draggable::No) {
            draggingTarget = target.parent().or_else(|| target.hostTarget());
        }
        if let Some(target) = &draggingTarget {
            target.dragging.set(true);
            *self._draggingTarget.borrow_mut() = draggingTarget.clone();
            self._dragPoint.set([e.offsetX, e.offsetY]);

            self.dispatchDrag(draggingTarget, "dragstart", e);
        }
    }

    fn _drag(&self, e: &ElementEvent) {
        let draggingTarget = self._draggingTarget.borrow().clone();
        let Some(target) = &draggingTarget else { return };
        let [x, y] = [e.offsetX, e.offsetY];
        let last = self._dragPoint.replace([x, y]);

        target.drift(x - last[0], y - last[1]);
        self.dispatchDrag(draggingTarget.clone(), "drag", e);

        let dropTarget = self.findHover(x, y, Some(target)).target;
        let lastDropTarget = self._dropTarget.replace(dropTarget.clone());

        if !sameEl(&draggingTarget, &dropTarget) && !sameEl(&dropTarget, &lastDropTarget) {
            if lastDropTarget.is_some() {
                self.dispatchDrag(lastDropTarget, "dragleave", e);
            }
            if dropTarget.is_some() {
                self.dispatchDrag(dropTarget, "dragenter", e);
            }
        }
    }

    fn _dragEnd(&self, e: &ElementEvent) {
        let draggingTarget = self._draggingTarget.borrow().clone();

        if let Some(target) = &draggingTarget {
            target.dragging.set(false);
        }

        self.dispatchDrag(draggingTarget, "dragend", e);

        let dropTarget = self._dropTarget.borrow().clone();
        if dropTarget.is_some() {
            self.dispatchDrag(dropTarget, "drop", e);
        }

        self._draggingTarget.borrow_mut().take();
        self._dropTarget.borrow_mut().take();
    }

    fn dispatchDrag(&self, target: Option<El>, eventName: &'static str, e: &ElementEvent) {
        let param = HoveredResult { target, topTarget: e.topTarget.clone(), ..Default::default() };
        self.dispatchToElement(&param, eventName.into(), &e.event);
    }
}

fn makeEventPacket(eveType: Str, targetInfo: &HoveredResult, event: &ZRRawEvent) -> ElementEvent {
    ElementEvent {
        type_: eveType,
        event: event.clone(),
        // target can only be an element that is not silent.
        target: targetInfo.target.clone(),
        // topTarget can be a silent element.
        topTarget: targetInfo.topTarget.clone(),
        offsetX: event.zrX,
        offsetY: event.zrY,
        wheelDelta: event.zrDelta,
        ..Default::default()
    }
}

/// None if the element is not at the position. Otherwise whether it, or one of its ancestors, is silent.
fn isHover(displayable: &Element, x: f64, y: f64) -> Option<bool> {
    if !(if displayable.rectHover.get() { displayable.rectContain(x, y) } else { displayable.contain(x, y) }) {
        return None;
    }
    let mut el = Some(displayable.el());
    let mut isSilent = false;
    let mut ignoreClip = false;
    while let Some(current) = el {
        // Ignore clip on any ancestors.
        if current.ignoreClip.get() {
            ignoreClip = true;
        }
        // If clipped by ancestor.
        // FIXME: If clipPath has neither stroke nor fill,
        // el.clipPath.contain(x, y) will always return false.
        if !ignoreClip && current.getClipPath().is_some_and(|clipPath| !clipPath.contain(x, y)) {
            return None;
        }
        if current.silent.get() {
            isSilent = true;
        }
        // Consider when el is textContent, also need to be silent
        // if any of its host el and its ancestors is silent.
        el = match current.hostTarget() {
            Some(_) if current.ignoreHostSilent.get() => None,
            Some(host) => Some(host),
            None => current.parent(),
        };
    }
    Some(isSilent)
}

fn setHoverTarget(list: &[El], out: &mut HoveredResult, x: f64, y: f64, exclude: Option<&El>) {
    for el in list.iter().rev() {
        // getDisplayList may include ignored item in VML mode
        if exclude.is_some_and(|exclude| exclude.is(el)) || el.ignore.get() {
            continue;
        }
        if let Some(isSilent) = isHover(el, x, y) {
            if out.topTarget.is_none() {
                out.topTarget = Some(el.clone());
            }
            if !isSilent {
                out.target = Some(el.clone());
                break;
            }
        }
    }
}

/// upstream: `recognizers.pinch`. Only implements needed gestures for mobile.
fn recognizePinch(tracks: &[TrackItem]) -> Option<(Option<El>, f64, [f64; 2])> {
    let pinchEnd = &tracks.last()?.points;
    let pinchPre = tracks.len().checked_sub(2).map_or(pinchEnd, |i| &tracks[i].points);
    let (&[end0, end1, ..], &[pre0, pre1, ..]) = (&**pinchEnd, &**pinchPre) else { return None };

    let mut pinchScale = vector::distance(end0, end1) / vector::distance(pre0, pre1);
    if !pinchScale.is_finite() {
        pinchScale = 1.0;
    }
    let pinchCenter = [(end0[0] + end1[0]) / 2.0, (end0[1] + end1[1]) / 2.0];
    Some((tracks[0].target.clone(), pinchScale, pinchCenter))
}
