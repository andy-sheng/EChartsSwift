// Ported from echarts/src/component/graphic/GraphicView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::BoundingRect;
use zrender::graphic::{Group, ZRImage, ZRText};
use zrender::{El, ElementEvent};

use super::graphicModel::{setSharedStyles, useElOptionsToUpdate, ElOptionToUpdate};
use crate::animation::basicTransition::updateProps;
use crate::animation::customGraphicKeyframeAnimation::{applyKeyframeAnimation, stopPreviousKeyframeAnimationAndRestore};
use crate::animation::customGraphicTransition::{
    applyLeaveTransition, applyUpdateTransition, hasTransition, isTransitionAll, updateLeaveTo, ApplyUpdateTransitionOpt,
};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::graphic::{getShapeClass, setTooltipConfig};
use crate::util::innerStore::getECData;
use crate::util::layout::{positionElement, BoundingMode, PositionElementOpt, LOCATION_PARAMS};
use crate::util::model::convertOptionIdName;
use crate::util::number::parsePercent;
use crate::util::styleCompat::{convertFromEC4CompatibleStyle, isEC4CompatibleStyle};
use crate::view::{View, ViewHooks};

#[derive(Default)]
struct GraphicElementInner {
    width: Cell<f64>,
    height: Cell<f64>,
    isNew: Cell<bool>,
    id: RefCell<Str>,
    type_: RefCell<Value>,
    option: RefCell<Object>,
    /// The handlers `on…` of the option, which are members of the element in upstream
    handlers: RefCell<Object>,
}

fn inner(el: &El) -> Rc<GraphicElementInner> {
    el.inner()
}

type ElementMap = RefCell<HashMap<Str, El>>;

fn getEl(elMap: &ElementMap, id: &Value) -> Option<El> {
    elMap.borrow().get(&convertOptionIdName(id)?).cloned()
}

// ------------------------
// View
// ------------------------
#[derive(Default)]
pub struct GraphicComponentView {
    _elMap: ElementMap,
    _lastGraphicModel: RefCell<Option<Rc<ComponentModel>>>,
}

impl ViewHooks for GraphicComponentView {
    fn render(
        &self, this: &Rc<View>, graphicModel: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, api: &Api, _payload: &Value,
    ) {
        // Having leveraged between use cases and algorithm complexity, a very
        // simple layout mechanism is used:
        // The size(width/height) can be determined by itself or its parent (not
        // implemented yet), but can not by its children. (Top-down travel)
        // The location(x/y) can be determined by the bounding rect of itself
        // (can including its descendants or not) and the size of its parent.
        // (Bottom-up travel)

        // When `chart.clear()` or `chart.setOption({...}, true)` with the same id,
        // view will be reused.
        if !self._lastGraphicModel.borrow().as_ref().is_some_and(|last| Rc::ptr_eq(last, graphicModel)) {
            self._clear();
        }
        self._lastGraphicModel.replace(Some(graphicModel.clone()));

        self._updateElements(this, graphicModel);
        self._relocate(this, graphicModel, api);
    }

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        self._clear();
    }
}

impl GraphicComponentView {
    /// Update graphic elements.
    fn _updateElements(&self, this: &View, graphicModel: &Rc<ComponentModel>) {
        let elMap = &self._elMap;
        let rootGroup = &this.group;

        let mut sharedStyles = HashMap::new();

        // Top-down tranverse to assign graphic settings to each elements.
        for ElOptionToUpdate { option: mut elOption, sharesStyle } in useElOptionsToUpdate(graphicModel) {
            let id = convertOptionIdName(elOption.at("id")).unwrap_or_default();
            let elExisting = getEl(elMap, elOption.at("id"));
            let targetElParent = match convertOptionIdName(elOption.at("parentId")) {
                Some(parentId) => elMap.borrow().get(&parentId).cloned(),
                None => Some(rootGroup.clone()),
            };

            let elType = elOption.at("type").clone();
            let isLocatedVertically = elOption.at("hv").at(1).truthy();
            let hasTextContent = elOption.at("textContent").truthy();
            let hasTextConfig = elOption.at("textConfig").truthy();
            let mut textContentOption = elOption.at("textContent").clone();
            let mut convertedTextConfig = None;
            if let Some(elOptionStyle) = elOption.get_mut("style").and_then(Value::object_mut) {
                if elType.is("text") && isLocatedVertically {
                    // In top/bottom mode, textVerticalAlign should not be used, which cause
                    // inaccurately locating.
                    for name in ["textVerticalAlign", "textBaseline", "verticalAlign", "align"] {
                        elOptionStyle.set(name, Value::Null);
                    }
                }

                if isEC4CompatibleStyle(elOptionStyle, &elType, hasTextConfig, hasTextContent) {
                    let convertResult = convertFromEC4CompatibleStyle(elOptionStyle, &elType, true);
                    if !hasTextConfig {
                        convertedTextConfig = convertResult.textConfig;
                    }
                    if let (false, Some(textContent)) = (hasTextContent, convertResult.textContent) {
                        textContentOption = textContent.into();
                    }
                }
            }
            if sharesStyle && elOption.at("style").as_object().is_some() {
                sharedStyles.insert(id.clone(), elOption.at("style").clone());
            }
            if let Some(textConfig) = convertedTextConfig {
                elOption.set("textConfig", textConfig);
            }

            // Remove unnecessary props to avoid potential problems.
            let elOptionCleaned = getCleanedElOption(&elOption);

            // For simple, do not support parent change, otherwise reorder is needed.
            // (Upstream throws in development: Changing parent is not supported.)

            let action = elOption.at("$action").clone().or_falsy("merge");
            let isMerge = action.is("merge");
            let isReplace = action.is("replace");
            // (Upstream throws an error if there is no element for the parent.)
            let create = || createEl(&id, targetElParent.as_ref()?, &elType, elMap);
            let update = |el: &El, isInit: bool| {
                let opts = ApplyUpdateTransitionOpt { isInit, ..Default::default() };
                applyUpdateTransition(el, &elOptionCleaned, graphicModel, opts);
                updateCommonAttrs(el, &elOption);
            };
            if isMerge {
                let isInit = elExisting.is_none();
                if let Some(el) = &elExisting {
                    inner(el).isNew.set(false);
                    // Stop and restore before update any other attributes.
                    stopPreviousKeyframeAnimationAndRestore(el);
                }
                if let Some(el) = elExisting.or_else(create) {
                    update(&el, isInit);
                }
            } else if isReplace {
                removeEl(elExisting.as_ref(), &elOption, elMap, graphicModel);
                if let Some(el) = create() {
                    update(&el, true);
                }
            } else if action.is("remove") {
                if let Some(elExisting) = &elExisting {
                    updateLeaveTo(elExisting, &elOption);
                }
                removeEl(elExisting.as_ref(), &elOption, elMap, graphicModel);
            }

            let el = elMap.borrow().get(&id).cloned();
            let Some(el) = el else { continue };

            if let Some(textContentOption) = textContentOption.as_object() {
                match el.getTextContent().filter(|_| isMerge) {
                    Some(textContentExisting) => {
                        textContentExisting.attr(&withoutType(textContentOption));
                    }
                    None if isMerge || isReplace => {
                        let textContent = ZRText::new(Object::new());
                        textContent.attr(&withoutType(textContentOption));
                        el.setTextContent(&textContent);
                    }
                    None => {}
                }
            }

            if let Some(clipPathOption) = elOption.at("clipPath").as_object() {
                let clipPathType = clipPathOption.at("type");
                let oldClipPath =
                    el.getClipPath().filter(|old| isMerge && inner(old).type_.borrow().strict_eq(clipPathType));
                let isInit = oldClipPath.is_none();
                let clipPath = oldClipPath.or_else(|| newEl(clipPathType)).filter(|clipPath| clipPath.asPath().is_some());

                if let Some(clipPath) = clipPath {
                    el.setClipPath(&clipPath);

                    let opts = ApplyUpdateTransitionOpt { isInit, ..Default::default() };
                    applyUpdateTransition(&clipPath, clipPathOption, graphicModel, opts);
                    applyKeyframeAnimation(&clipPath, clipPathOption.at("keyframeAnimation"), graphicModel);
                }
            }

            el.setTextConfig(elOption.at("textConfig").as_object().unwrap_or(&Object::new()));

            setEventData(&el, graphicModel, &elOption);

            let itemName = el.name.borrow().clone();
            setTooltipConfig(&el, graphicModel, &itemName, elOption.at("tooltip"), None);

            applyKeyframeAnimation(&el, elOption.at("keyframeAnimation"), graphicModel);

            inner(&el).option.replace(elOption);
        }

        setSharedStyles(graphicModel, sharedStyles);
    }

    /// Locate graphic elements.
    fn _relocate(&self, this: &View, graphicModel: &Rc<ComponentModel>, api: &Api) {
        let elements = graphicModel.option().get("elements").clone();
        let elOptions = elements.as_array().unwrap_or_default();
        let rootGroup = &this.group;
        let elMap = &self._elMap;
        // The size of an element in the root, or in another group
        let containerOf = |el: &El| -> Option<[f64; 2]> {
            let parentEl = el.parent()?;
            if parentEl.is(rootGroup) {
                return Some([api.getWidth(), api.getHeight()]);
            }
            let parentElInner = inner(&parentEl);
            Some([parentElInner.width.get(), parentElInner.height.get()])
        };

        // Top-down to calculate percentage width/height of group
        for elOption in elOptions {
            let Some(el) = getEl(elMap, elOption.get("id")).filter(|el| el.isGroup()) else { continue };
            // Like 'position:absolut' in css, default 0.
            let Some([width, height]) = containerOf(&el) else { continue };
            let elInner = inner(&el);
            let sizeOf = |name: &str, all: f64| {
                let size = parsePercent(elInner.option.borrow().at(name), all, 0.0);
                if size.is_nan() { 0.0 } else { size }
            };
            elInner.width.set(sizeOf("width", width));
            elInner.height.set(sizeOf("height", height));
        }

        // Bottom-up tranvese all elements (consider ec resize) to locate elements.
        for elOption in elOptions.iter().rev() {
            let Some(el) = getEl(elMap, elOption.get("id")) else { continue };
            let Some(elOption) = elOption.as_object() else { continue };
            let Some([width, height]) = containerOf(&el) else { continue };
            let containerInfo = BoundingRect::new(0.0, 0.0, width, height);

            // PENDING
            // Currently, when `bounding: 'all'`, the union bounding rect of the group
            // does not include the rect of [0, 0, group.width, group.height], which
            // is probably weird for users. Should we make a break change for it?
            let hv = [0, 1].map(|index| elOption.at("hv").at(index).truthy());
            let boundingMode = if elOption.at("bounding").is("raw") { BoundingMode::Raw } else { BoundingMode::All };
            let opts = PositionElementOpt { hv, boundingMode };
            let layoutPos = positionElement(&el, elOption, &containerInfo, &Value::Null, opts);
            let layouted = hv[0] || hv[1];

            let mut animatePos = Object::new();
            let mut finalPos = Object::new();
            let isAnimated = !inner(&el).isNew.get() && layouted;
            let transition = elOption.at("transition");
            for (key, val) in ["x", "y"].into_iter().zip(layoutPos) {
                if isAnimated && transition.truthy() && (isTransitionAll(transition) || hasTransition(transition, key)) {
                    animatePos.set(key, val);
                } else {
                    finalPos.set(key, val);
                }
            }
            el.attr(&finalPos);
            if isAnimated {
                updateProps(&el, &animatePos, graphicModel, 0);
            }
        }
    }

    /// Clear all elements.
    fn _clear(&self) {
        let Some(lastGraphicModel) = self._lastGraphicModel.borrow().clone() else { return };
        let mut els: Vec<El> = self._elMap.borrow().values().cloned().collect();
        els.sort_by_key(|el| el.id);
        for el in els {
            let elInner = inner(&el);
            // It is not in the map any more if it has been removed with its group.
            if self._elMap.borrow().contains_key(&*elInner.id.borrow()) {
                let option = elInner.option.borrow().clone();
                removeEl(Some(&el), &option, &self._elMap, &lastGraphicModel);
            }
        }
        self._elMap.borrow_mut().clear();
    }
}

/// @return `None` if there is no such graphic type. Upstream throws.
fn newEl(graphicType: &Value) -> Option<El> {
    let el = match graphicType.as_str()? {
        // Those graphic elements are not shapes. They should not be
        // overwritten by users, so do them first.

        // Reserved but not supported in graphic component.
        "path" | "compoundPath" => return None,

        // Supported in graphic component.
        "group" => Group::new(),
        "image" => ZRImage::new(Object::new()),
        "text" => ZRText::new(Object::new()),

        graphicType => getShapeClass(graphicType)?(),
    };
    inner(&el).type_.replace(graphicType.clone());
    Some(el)
}

fn createEl(id: &Str, targetElParent: &El, graphicType: &Value, elMap: &ElementMap) -> Option<El> {
    let el = newEl(graphicType)?;

    targetElParent.add(&el);
    elMap.borrow_mut().insert(id.clone(), el.clone());
    let elInner = inner(&el);
    elInner.id.replace(id.clone());
    elInner.isNew.set(true);

    Some(el)
}

fn removeEl(elExisting: Option<&El>, elOption: &Object, elMap: &ElementMap, graphicModel: &Rc<ComponentModel>) {
    let Some(elExisting) = elExisting.filter(|el| el.parent().is_some()) else { return };
    if elExisting.isGroup() {
        // (A child that is removed at once moves the others to the front, so that upstream leaves out every second one. They
        // are gone with the group, but stay in the map. So they do not appear again if the user adds the group once more.)
        elExisting.traverse(&mut |el| {
            removeEl(Some(el), elOption, elMap, graphicModel);
            false
        });
    }
    applyLeaveTransition(elExisting, Some(elOption), graphicModel, None);
    elMap.borrow_mut().remove(&*inner(elExisting).id.borrow());
}

/// (Upstream also has the parameters `defaultZ` and `defaultZlevel`, from the component. They would be used if the element
/// did not have a value yet, but the prototype of an element has one.)
fn updateCommonAttrs(el: &El, elOption: &Object) {
    if !el.isGroup() {
        // We should not support configure z and zlevel in the element level.
        // But seems we didn't limit it previously. So here still use it to avoid breaking.
        // z2 must not be null/undefined, otherwise sort error may occur.
        for (prop, default) in [("cursor", "pointer".into()), ("zlevel", 0.0.into()), ("z", 0.0.into()), ("z2", 0.0.into())] {
            let default: Value = default;
            if let Some(value) = elOption.get(prop) {
                el.setProp(prop, value.clone().or(default));
            }
        }
    }

    for (key, val) in elOption.iter() {
        // Assign event handlers.
        // PENDING: should enumerate all event names or use pattern matching?
        if let Some(eventName) = key.strip_prefix("on") {
            setEventHandler(el, key, eventName, val);
        }
    }
    if let Some(draggable) = elOption.get("draggable") {
        el.setProp("draggable", draggable.clone());
    }

    // Other attributes
    if !elOption.at("name").is_nullish() {
        el.name.replace(Str::new(&elOption.at("name").to_js_string()));
    }
    // (upstream: `el.id = elOption.id`, see `elementOfHandler`)
}

/// The function gets the event, and the element, which is `this` in upstream. If it returns something truthy, the event does
/// not bubble.
///
/// @param handler It removes the previous handler if it is no function.
fn setEventHandler(el: &El, key: &Str, eventName: &str, handler: &Value) {
    let elInner = inner(el);
    // (The first time. upstream: `Handler` looks for a member `on…` of the element, and calls it before the others.)
    let isFirst = !elInner.handlers.borrow().contains_key(key);
    let handler = if handler.as_func().is_some() { handler.clone() } else { Value::Null };
    elInner.handlers.borrow_mut().set(key.clone(), handler);

    if isFirst {
        let (key, weak) = (key.clone(), Rc::downgrade(el));
        el.events.on(Str::new(eventName), move |event: &ElementEvent| {
            let Some(el) = weak.upgrade() else { return };
            let handler = inner(&el).handlers.borrow().at(&key).clone();
            if let Some(handler) = handler.as_func() {
                let result = (handler.0)(&[eventOfHandler(event), elementOfHandler(&el)]);
                event.cancelBubble.set(result.truthy());
            }
        });
    }
}

/// The members of an event that a handler can use
pub fn eventOfHandler(event: &ElementEvent) -> Value {
    let zrEvent = event.event.clone();
    let mut result = obj! {
        type: event.type_.clone(),
        offsetX: event.offsetX,
        offsetY: event.offsetY,
        target: event.target.as_ref().map(elementOfHandler),
        topTarget: event.topTarget.as_ref().map(elementOfHandler),
        wheelDelta: event.wheelDelta,
        which: event.event.which,
        // (Upstream has the event of the browser here. These are the members that a host knows.)
        event: obj! {
            which: event.event.which,
            shiftKey: event.event.shiftKey,
            ctrlKey: event.event.ctrlKey,
            altKey: event.event.altKey
        },
        stop: Value::func(move |_| {
            zrEvent.defaultPrevented.set(true);
            Value::Undefined
        }),
    };
    if let Some(gestureEvent) = &event.gestureEvent {
        result.set("gestureEvent", gestureEvent.clone());
        result.set("pinchX", event.pinchX);
        result.set("pinchY", event.pinchY);
        result.set("pinchScale", event.pinchScale);
    }
    result.defaults(&event.data);
    result.into()
}

/// What a handler can read from an element. It is a copy, so the handler changes the element with `setOption`.
fn elementOfHandler(el: &El) -> Value {
    let elInner = inner(el);
    let mut result = obj! {
        type: el.type_.clone(),
        id: elInner.id.borrow().clone(),
        name: el.name.borrow().clone(),
    };
    for key in zrender::core::TRANSFORMABLE_PROPS.into_iter().chain(["ignore", "silent"]) {
        result.set(key, el.getProp(key));
    }
    if !el.isGroup() {
        result.set("style", el.getProp("style"));
    }
    if el.asPath().is_some() {
        result.set("shape", el.shapeObject());
    }
    result.into()
}

/// Remove unnecessary props to avoid potential problems.
fn getCleanedElOption(elOption: &Object) -> Object {
    let mut elOption = elOption.clone();
    let names = ["id", "parentId", "$action", "hv", "bounding", "textContent", "clipPath"];
    for name in names.into_iter().chain(LOCATION_PARAMS) {
        elOption.remove(name);
    }
    elOption
}

/// The option of a text content, which can have a `type`. It is always a text here.
fn withoutType(textContentOption: &Object) -> Object {
    let mut textContentOption = textContentOption.clone();
    textContentOption.remove("type");
    textContentOption
}

fn setEventData(el: &El, graphicModel: &ComponentModel, elOption: &Object) {
    let ecData = getECData(el);
    let mut ecData = ecData.borrow_mut();
    // Simple optimize for large amount of elements that no need event.
    if !el.silent.get() && !el.ignore.get() && ecData.eventData.is_none() {
        ecData.eventData = Some(obj! {
            componentType: "graphic",
            componentIndex: graphicModel.componentIndex,
            name: el.name.borrow().clone()
        });
    }

    // `elOption.info` enables user to mount some info on
    // elements and use them in event handlers.
    if let Some(eventData) = &mut ecData.eventData {
        eventData.set("info", elOption.at("info").clone());
    }
}
