// Ported from echarts/src/util/states.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::element::StateProxy;
use zrender::tool::color::liftColor;
use zrender::{El, Element, ElementEvent};

use super::innerStore::getECData;
use super::model::queryDataIndex;
use super::types::{getECElement, ECElement};
use crate::coord::CoordinateSystem;
use crate::core::Api;
use crate::data::SeriesData;
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};

thread_local! {
    // Reserve 0 as default.
    static _highlightNextDigit: Cell<u32> = const { Cell::new(1) };
    static _highlightKeyMap: RefCell<HashMap<String, u32>> = RefCell::default();
}

#[derive(Default)]
struct SavedStates {
    normalFill: Value,
    normalStroke: Value,
    selectFill: Value,
    selectStroke: Value,
}

fn getSavedStates(el: &El) -> Rc<RefCell<SavedStates>> {
    el.inner()
}

#[derive(Default)]
struct ComponentStates {
    isBlured: Cell<bool>,
}

fn getComponentStates(model: &ComponentModel) -> Rc<ComponentStates> {
    model.inner()
}

pub const HOVER_STATE_NORMAL: u8 = 0;
pub const HOVER_STATE_BLUR: u8 = 1;
pub const HOVER_STATE_EMPHASIS: u8 = 2;

pub const SPECIAL_STATES: [&str; 3] = ["emphasis", "blur", "select"];
pub const DISPLAY_STATES: [&str; 4] = ["normal", "emphasis", "blur", "select"];

pub const Z2_EMPHASIS_LIFT: f64 = 10.0;
pub const Z2_SELECT_LIFT: f64 = 9.0;

pub const HIGHLIGHT_ACTION_TYPE: &str = "highlight";
pub const DOWNPLAY_ACTION_TYPE: &str = "downplay";

pub const SELECT_ACTION_TYPE: &str = "select";
pub const UNSELECT_ACTION_TYPE: &str = "unselect";
pub const TOGGLE_SELECT_ACTION_TYPE: &str = "toggleSelect";
pub const SELECT_CHANGED_EVENT_TYPE: &str = "selectchanged";

fn hasFillOrStroke(fillOrStroke: &Value) -> bool {
    !fillOrStroke.is_nullish() && !fillOrStroke.is("none")
}

fn doChangeHoverState(el: &El, ecEl: &ECElement, stateName: &'static str, hoverStateEnum: u8) {
    let onHoverStateChange = ecEl.onHoverStateChange.borrow().clone();
    if let Some(onHoverStateChange) = onHoverStateChange.filter(|_| ecEl.hoverState.get() != hoverStateEnum) {
        onHoverStateChange(el, stateName);
    }
    ecEl.hoverState.set(hoverStateEnum);
}

fn singleEnterEmphasis(el: &El) {
    // Only mark the flag.
    // States will be applied in the echarts.ts in next frame.
    doChangeHoverState(el, &getECElement(el), "emphasis", HOVER_STATE_EMPHASIS);
}

fn singleLeaveEmphasis(el: &El) {
    // Only mark the flag.
    // States will be applied in the echarts.ts in next frame.
    let ecEl = getECElement(el);
    if ecEl.hoverState.get() == HOVER_STATE_EMPHASIS {
        doChangeHoverState(el, &ecEl, "normal", HOVER_STATE_NORMAL);
    }
}

fn singleEnterBlur(el: &El) {
    doChangeHoverState(el, &getECElement(el), "blur", HOVER_STATE_BLUR);
}

fn singleLeaveBlur(el: &El) {
    let ecEl = getECElement(el);
    if ecEl.hoverState.get() == HOVER_STATE_BLUR {
        doChangeHoverState(el, &ecEl, "normal", HOVER_STATE_NORMAL);
    }
}

fn singleEnterSelect(el: &El) {
    getECElement(el).selected.set(true);
}
fn singleLeaveSelect(el: &El) {
    getECElement(el).selected.set(false);
}

fn traverseUpdateState(el: &El, updater: impl Fn(&El)) {
    updater(el);
    if el.isGroup() {
        el.traverse(&mut |child| {
            updater(child);
            false
        });
    }
}

pub fn setStatesFlag(el: &El, stateName: &str) {
    let ecEl = getECElement(el);
    match stateName {
        "emphasis" => ecEl.hoverState.set(HOVER_STATE_EMPHASIS),
        "normal" => ecEl.hoverState.set(HOVER_STATE_NORMAL),
        "blur" => ecEl.hoverState.set(HOVER_STATE_BLUR),
        "select" => ecEl.selected.set(true),
        _ => {}
    }
}

/// If we reuse elements when rerender.
/// DON'T forget to clearStates before we update the style and shape.
/// Or we may update on the wrong state instead of normal state.
pub fn clearStates(el: &El) {
    // Of an element that is no group, `traverse` visits only the element.
    el.traverse(&mut |child| {
        child.clearStates(false);
        false
    });
}

fn getFromStateStyle(el: &El, props: &[&'static str], toStateName: &str, defaultValue: &Object) -> Object {
    let mut fromState = Object::new();
    for propName in props {
        let val = el.styleValue(propName);
        fromState.set(*propName, if val.is_nullish() { defaultValue.at(propName).clone() } else { val });
    }
    for animator in el.animators.borrow().iter() {
        let fromStateTransition = animator.__fromStateTransition.borrow();
        if fromStateTransition.as_ref().is_some_and(|from| {
            // Don't consider the animation to emphasis state.
            !from.is_empty() && !from.contains(toStateName)
        }) && animator.targetName.borrow().as_deref() == Some("style")
        {
            animator.saveTo(&mut fromState, Some(props), false);
        }
    }
    fromState
}

fn createEmphasisDefaultState(el: &El, targetStates: Option<&[Str]>, state: Option<Rc<Object>>) -> Option<Rc<Object>> {
    let hasSelect = targetStates.is_some_and(|states| states.iter().any(|state| *state == "select"));
    let mut state = state;
    if el.asPath().is_some() {
        let store = getSavedStates(el);
        let store = store.borrow();
        let from = |select: &Value, normal: &Value| if hasSelect { select.or_falsy_ref(normal) } else { normal }.clone();
        let fromFill = from(&store.selectFill, &store.normalFill);
        let fromStroke = from(&store.selectStroke, &store.normalStroke);
        if hasFillOrStroke(&fromFill) || hasFillOrStroke(&fromStroke) {
            // Not modify the original value.
            let mut cloned = state.as_deref().cloned().unwrap_or_default();
            let mut emphasisStyle = cloned.at("style").as_object().cloned().unwrap_or_default();

            // inherit case
            if emphasisStyle.at("fill").is("inherit") {
                emphasisStyle.set("fill", fromFill);
            }
            // Apply default color lift
            else if !hasFillOrStroke(emphasisStyle.at("fill")) && hasFillOrStroke(&fromFill) {
                // Already being applied 'emphasis'. DON'T lift color multiple times.
                emphasisStyle.set("fill", liftColor(&fromFill));
            }
            // Not highlight stroke if fill has been highlighted.
            else if !hasFillOrStroke(emphasisStyle.at("stroke")) && hasFillOrStroke(&fromStroke) {
                emphasisStyle.set("stroke", liftColor(&fromStroke));
            }
            cloned.set("style", emphasisStyle);
            state = Some(Rc::new(cloned));
        }
    }
    liftZ2(el, state, getECElement(el).z2EmphasisLift.get().unwrap_or(Z2_EMPHASIS_LIFT))
}

// TODO Share with textContent?
fn liftZ2(el: &El, state: Option<Rc<Object>>, lift: f64) -> Option<Rc<Object>> {
    let mut state = state?;
    if state.at("z2").is_nullish() {
        Rc::make_mut(&mut state).set("z2", el.z2.get() + lift);
    }
    Some(state)
}

fn createSelectDefaultState(el: &El, state: Option<Rc<Object>>) -> Option<Rc<Object>> {
    liftZ2(el, state, getECElement(el).z2SelectLift.get().unwrap_or(Z2_SELECT_LIFT))
}

fn createBlurDefaultState(el: &El, stateName: &str, state: Option<Rc<Object>>) -> Option<Rc<Object>> {
    let hasBlur = el.currentStates.borrow().iter().any(|state| **state == *stateName);
    let mut state = state.unwrap_or_default();
    if state.at("style").get("opacity").is_nullish() {
        // Already being applied 'emphasis'. DON'T mul opacity multiple times.
        let opacity = if hasBlur {
            el.styleValue("opacity")
        } else {
            let fromState = getFromStateStyle(el, &["opacity"], stateName, &obj! { opacity: 1.0 });
            (fromState.at("opacity").to_number() * 0.1).into()
        };
        // clone state
        let mut blurStyle = obj! { opacity: opacity };
        // As in upstream, an `undefined` of the state wins.
        if let Some(style) = state.at("style").as_object() {
            blurStyle.extend(style);
        }
        Rc::make_mut(&mut state).set("style", blurStyle);
    }

    Some(state)
}

fn elementStateProxy(el: &El, stateName: &str, targetStates: Option<&[Str]>) -> Option<Rc<Object>> {
    let state = el.getState(stateName);
    if !el.isGroup() {
        match stateName {
            "emphasis" => return createEmphasisDefaultState(el, targetStates, state),
            "blur" => return createBlurDefaultState(el, stateName, state),
            "select" => return createSelectDefaultState(el, state),
            _ => {}
        }
    }
    state
}

thread_local!(static ELEMENT_STATE_PROXY: StateProxy = Rc::new(elementStateProxy));

/// Set hover style (namely "emphasis style") of element.
/// @param el Should not be `zrender/graphic/Group`.
pub fn setDefaultStateProxy(el: &El) {
    let proxy = ELEMENT_STATE_PROXY.with(Rc::clone);
    for el in [Some(el.clone()), el.getTextContent(), el.getTextGuideLine()].into_iter().flatten() {
        *el.stateProxy.borrow_mut() = Some(proxy.clone());
    }
}

pub fn enterEmphasisWhenMouseOver(el: &El, e: &ElementEvent) {
    // "emphasis" event highlight has higher priority than mouse highlight.
    if !shouldSilent(el, e) && getECElement(el).__highByOuter.get() == 0 {
        traverseUpdateState(el, singleEnterEmphasis);
    }
}

pub fn leaveEmphasisWhenMouseOut(el: &El, e: &ElementEvent) {
    // "emphasis" event highlight has higher priority than mouse highlight.
    if !shouldSilent(el, e) && getECElement(el).__highByOuter.get() == 0 {
        traverseUpdateState(el, singleLeaveEmphasis);
    }
}

pub fn enterEmphasis(el: &El, highlightDigit: Option<u32>) {
    let ecEl = getECElement(el);
    ecEl.__highByOuter.set(ecEl.__highByOuter.get() | 1u32.wrapping_shl(highlightDigit.unwrap_or(0)));
    traverseUpdateState(el, singleEnterEmphasis);
}

pub fn leaveEmphasis(el: &El, highlightDigit: Option<u32>) {
    let ecEl = getECElement(el);
    ecEl.__highByOuter.set(ecEl.__highByOuter.get() & !1u32.wrapping_shl(highlightDigit.unwrap_or(0)));
    if ecEl.__highByOuter.get() == 0 {
        traverseUpdateState(el, singleLeaveEmphasis);
    }
}

pub fn enterBlur(el: &El) {
    traverseUpdateState(el, singleEnterBlur);
}

pub fn leaveBlur(el: &El) {
    traverseUpdateState(el, singleLeaveBlur);
}

pub fn enterSelect(el: &El) {
    traverseUpdateState(el, singleEnterSelect);
}

pub fn leaveSelect(el: &El) {
    traverseUpdateState(el, singleLeaveSelect);
}

fn shouldSilent(el: &El, e: &ElementEvent) -> bool {
    getECElement(el).__highDownSilentOnTouch.get() && e.event.zrByTouch
}

pub fn allLeaveBlur(api: &Api) {
    let model = api.getModel();
    let mut leaveBlurredSeries = Vec::new();
    let mut allComponentViews = Vec::new();
    model.eachComponentOfAll(|componentType, componentModel, _| {
        let componentStates = getComponentStates(componentModel);
        let Some(view) = api.getViewOfModel(componentModel) else { return };
        let isSeries = *componentType == "series";
        if componentStates.isBlured.replace(false) {
            // Leave blur anyway
            view.group.traverse(&mut |child| {
                singleLeaveBlur(child);
                false
            });
            if isSeries {
                leaveBlurredSeries.push(componentModel.clone());
            }
        }
        if !isSeries {
            allComponentViews.push(view);
        }
    });
    for view in allComponentViews {
        view.hooks.toggleBlurSeries(&view, &leaveBlurredSeries, false, &model);
    }
}

/// Of a coordinate system the master, if there is one
fn masterOf(coordSys: &Rc<dyn CoordinateSystem>) -> *const () {
    match coordSys.master() {
        Some(master) => Rc::as_ptr(&master).cast(),
        None => Rc::as_ptr(coordSys).cast(),
    }
}

/// @param focus `InnerFocus`: a name, a list of data indices, or such a list for each data type
pub fn blurSeries(targetSeriesIndex: Option<usize>, focus: &Value, blurScope: &Value, api: &Api) {
    let ecModel = api.getModel();
    let blurScope = blurScope.as_str().filter(|scope| !scope.is_empty()).unwrap_or("coordinateSystem");

    let leaveBlurOfIndices = |data: &SeriesData, dataIndices: &Value| {
        for dataIndex in dataIndices.as_array().into_iter().flatten().filter_map(Value::as_f64) {
            if let Some(itemEl) = data.getItemGraphicEl(dataIndex as usize) {
                leaveBlur(&itemEl);
            }
        }
    };

    if !focus.truthy() || focus.is("none") {
        return;
    }

    let Some(targetSeriesModel) = targetSeriesIndex.and_then(|index| ecModel.getSeriesByIndex(index)) else { return };
    let targetCoordSys = targetSeriesModel.coordinateSystem().map(|coordSys| masterOf(&coordSys));

    let mut blurredSeries = Vec::new();

    ecModel.eachSeries(|seriesModel, _| {
        let sameSeries = Rc::ptr_eq(&targetSeriesModel, seriesModel);
        let coordSys = seriesModel.coordinateSystem().map(|coordSys| masterOf(&coordSys));
        let sameCoordSys = match (coordSys, targetCoordSys) {
            (Some(coordSys), Some(targetCoordSys)) => coordSys == targetCoordSys,
            // If there is no coordinate system. use sameSeries instead.
            _ => sameSeries,
        };
        if !(
            // Not blur other series if blurScope series
            blurScope == "series" && !sameSeries
            // Not blur other coordinate system if blurScope is coordinateSystem
            || blurScope == "coordinateSystem" && !sameCoordSys
            // Not blur self series if focus is series.
            || focus.is("series") && sameSeries
            // TODO blurScope: coordinate system
        ) {
            if let Some(view) = api.getViewOfModel(seriesModel) {
                view.group.traverse(&mut |child| {
                    // For the elements that have been triggered by other components,
                    // and are still required to be highlighted,
                    // because the current is directly forced to blur the element,
                    // it will cause the focus self to be unable to highlight, so skip the blur of this element.
                    if !(getECElement(child).__highByOuter.get() != 0 && sameSeries && focus.is("self")) {
                        singleEnterBlur(child);
                    }
                    false
                });
            }

            if focus.is_array() {
                leaveBlurOfIndices(&seriesModel.getData(), focus);
            } else if let Some(focus) = focus.as_object() {
                for (dataType, dataIndices) in focus.iter() {
                    leaveBlurOfIndices(&seriesModel.getDataOf(Some(dataType)), dataIndices);
                }
            }

            blurredSeries.push(seriesModel.clone());

            getComponentStates(seriesModel).isBlured.set(true);
        }
    });

    ecModel.eachComponentOfAll(|componentType, componentModel, _| {
        if *componentType == "series" {
            return;
        }
        if let Some(view) = api.getViewOfModel(componentModel) {
            view.hooks.toggleBlurSeries(&view, &blurredSeries, true, &ecModel);
        }
    });
}

pub fn blurComponent(componentMainType: Option<&str>, componentIndex: Option<usize>, api: &Api) {
    let (Some(componentMainType), Some(_)) = (componentMainType, componentIndex) else { return };
    let Some(componentModel) = api.getModel().getComponent(componentMainType, componentIndex) else { return };

    getComponentStates(&componentModel).isBlured.set(true);

    let Some(view) = api.getViewOfModel(&componentModel).filter(|view| view.hooks.focusBlurEnabled()) else { return };

    view.group.traverse(&mut |child| {
        singleEnterBlur(child);
        false
    });
}

pub fn blurSeriesFromHighlightPayload(seriesModel: &SeriesModel, payload: &Value, api: &Api) {
    let seriesIndex = seriesModel.seriesIndex();
    let data = seriesModel.getDataOf(payload.get("dataType").as_str());
    // Pick the first one if there is multiple/none exists.
    let dataIndex = queryDataIndex(&data, payload).first().copied().flatten().unwrap_or(0);
    let el = data
        .getItemGraphicEl(dataIndex)
        // If data on dataIndex is NaN.
        .or_else(|| (0..data.count()).find_map(|current| data.getItemGraphicEl(current)));

    if let Some(el) = el {
        let ecData = getECData(&el).borrow().clone();
        blurSeries(Some(seriesIndex), &ecData.focus, &ecData.blurScope, api);
    } else {
        // If there is no element put on the data. Try getting it from raw option
        // TODO Should put it on seriesModel?
        let focus = seriesModel.get(["emphasis", "focus"]);
        let blurScope = seriesModel.get(["emphasis", "blurScope"]);
        blurSeries(Some(seriesIndex), &focus, &blurScope, api);
    }
}

#[derive(Default)]
pub struct ComponentHighDownDispatchers {
    pub focusSelf: bool,
    // If return null/undefined, do not support this feature.
    pub dispatchers: Option<Vec<El>>,
}

pub fn findComponentHighDownDispatchers(
    componentMainType: Option<&str>,
    componentIndex: Option<usize>,
    name: Option<&str>,
    api: &Api,
) -> ComponentHighDownDispatchers {
    let find = || {
        let componentMainType = componentMainType.filter(|mainType| *mainType != "series")?;
        let name = name?;
        componentIndex?;
        let componentModel = api.getModel().getComponent(componentMainType, componentIndex)?;
        let view = api.getViewOfModel(&componentModel)?;
        view.hooks.findHighDownDispatchers(&view, name)
    };
    let dispatchers = find();
    // At presnet, the component (like Geo) only blur inside itself.
    // So we do not use `blurScope` in component.
    let focusSelf = dispatchers.iter().flatten().any(|dispatcher| getECData(dispatcher).borrow().focus.is("self"));
    ComponentHighDownDispatchers { focusSelf, dispatchers }
}

pub fn handleGlobalMouseOverForHighDown(dispatcher: &El, e: &ElementEvent, api: &Api) {
    let ecData = getECData(dispatcher).borrow().clone();
    let componentMainType = ecData.componentMainType.as_deref();

    let ComponentHighDownDispatchers { dispatchers, focusSelf } = findComponentHighDownDispatchers(
        componentMainType,
        ecData.componentIndex,
        ecData.componentHighDownName.as_deref(),
        api,
    );
    // If `findHighDownDispatchers` is supported on the component,
    // highlight/downplay elements with the same name.
    if let Some(dispatchers) = dispatchers {
        if focusSelf {
            blurComponent(componentMainType, ecData.componentIndex, api);
        }
        for dispatcher in &dispatchers {
            enterEmphasisWhenMouseOver(dispatcher, e);
        }
    } else {
        // Try blur all in the related series. Then emphasis the hoverred.
        // TODO. progressive mode.
        blurSeries(ecData.seriesIndex, &ecData.focus, &ecData.blurScope, api);
        if ecData.focus.is("self") {
            blurComponent(componentMainType, ecData.componentIndex, api);
        }
        // Other than series, component that not support `findHighDownDispatcher` will
        // also use it. But in this case, highlight/downplay are only supported in
        // mouse hover but not in dispatchAction.
        enterEmphasisWhenMouseOver(dispatcher, e);
    }
}

pub fn handleGlobalMouseOutForHighDown(dispatcher: &El, e: &ElementEvent, api: &Api) {
    allLeaveBlur(api);

    let ecData = getECData(dispatcher).borrow().clone();
    let dispatchers = findComponentHighDownDispatchers(
        ecData.componentMainType.as_deref(),
        ecData.componentIndex,
        ecData.componentHighDownName.as_deref(),
        api,
    )
    .dispatchers;
    for dispatcher in dispatchers.as_deref().unwrap_or(std::slice::from_ref(dispatcher)) {
        leaveEmphasisWhenMouseOut(dispatcher, e);
    }
}

pub fn toggleSelectionFromPayload(seriesModel: &SeriesModel, payload: &Value) {
    if !isSelectChangePayload(payload) {
        return;
    }
    let dataType = payload.get("dataType").as_str();
    let data = seriesModel.getDataOf(dataType);
    let dataIndex: Vec<usize> = queryDataIndex(&data, payload).into_iter().flatten().collect();

    match payload.get("type").as_str() {
        Some(TOGGLE_SELECT_ACTION_TYPE) => seriesModel.toggleSelect(&dataIndex, dataType),
        Some(SELECT_ACTION_TYPE) => seriesModel.select(&dataIndex, dataType),
        _ => seriesModel.unselect(&dataIndex, dataType),
    }
}

pub fn updateSeriesElementSelection(seriesModel: &SeriesModel) {
    let allData = seriesModel.getAllData();
    // (`isSelected` looks for it as well. Not each time: this can be a series with much data.)
    let hasSelected = seriesModel.option().get("selectedMap").truthy();
    for (dataType, data) in &allData {
        data.eachItemGraphicEl(|el, idx| {
            if hasSelected && seriesModel.isSelected(idx, dataType.as_deref()) {
                enterSelect(el);
            } else {
                leaveSelect(el);
            }
        });
    }
}

pub fn getAllSelectedIndices(ecModel: &GlobalModel) -> Vec<Value> {
    let mut ret = Vec::new();
    ecModel.eachSeries(|seriesModel, _| {
        let allData = seriesModel.getAllData();
        for (dataType, _) in &allData {
            let dataIndices = seriesModel.getSelectedDataIndices();
            if !dataIndices.is_empty() {
                let dataIndices: Vec<Value> = dataIndices.into_iter().map(Value::from).collect();
                let mut item = obj! { dataIndex: dataIndices, seriesIndex: seriesModel.seriesIndex() };
                if let Some(dataType) = dataType {
                    item.set("dataType", dataType.clone());
                }
                ret.push(item.into());
            }
        }
    });
    ret
}

/// Enable the function that mouseover will trigger the emphasis state.
///
/// NOTE:
/// This function should be used on the element with dataIndex, seriesIndex.
pub fn enableHoverEmphasis(el: &El, focus: &Value, blurScope: &Value) {
    setAsHighDownDispatcher(el, true);
    traverseUpdateState(el, setDefaultStateProxy);

    enableHoverFocus(el, focus, blurScope);
}

pub fn disableHoverEmphasis(el: &El) {
    setAsHighDownDispatcher(el, false);
}

pub fn toggleHoverEmphasis(el: &El, focus: &Value, blurScope: &Value, isDisabled: bool) {
    if isDisabled {
        disableHoverEmphasis(el);
    } else {
        enableHoverEmphasis(el, focus, blurScope);
    }
}

pub fn enableHoverFocus(el: &El, focus: &Value, blurScope: &Value) {
    let ecData = getECData(el);
    let mut ecData = ecData.borrow_mut();
    if !focus.is_nullish() {
        // TODO dataIndex may be set after this function. This check is not useful.
        ecData.focus = focus.clone();
        ecData.blurScope = blurScope.clone();
    } else if ecData.focus.truthy() {
        ecData.focus = Value::Null;
    }
}

const OTHER_STATES: [&str; 3] = ["emphasis", "blur", "select"];

/// Set emphasis/blur/selected states of element.
///
/// @param styleType `itemStyle`, `lineStyle` or `areaStyle`, if there is no `getter`
pub fn setStatesStylesFromModel(el: &Element, itemModel: &Model, styleType: &str, getter: Option<&dyn Fn(&Model) -> Object>) {
    for stateName in OTHER_STATES {
        let model = itemModel.getModel([stateName, styleType]);
        let style = match (getter, styleType) {
            (Some(getter), _) => getter(&model),
            (None, "lineStyle") => model.getLineStyle(&[]),
            (None, "areaStyle") => model.getAreaStyle(&[], None),
            (None, _) => model.getItemStyle(&[], None),
        };
        el.ensureState(stateName, |state| state.set("style", style));
    }
}

/// Set element as highlight / downplay dispatcher.
/// It will be checked when element received mouseover event or from highlight action.
/// It's in change of all highlight/downplay behavior of it's children.
///
/// @param el
/// @param el.highDownSilentOnTouch
///        In touch device, mouseover event will be trigger on touchstart event
///        (see module:zrender/dom/HandlerProxy). By this mechanism, we can
///        conveniently use hoverStyle when tap on touch screen without additional
///        code for compatibility.
///        But if the chart/component has select feature, which usually also use
///        hoverStyle, there might be conflict between 'select-highlight' and
///        'hover-highlight' especially when roam is enabled (see geo for example).
///        In this case, `highDownSilentOnTouch` should be used to disable
///        hover-highlight on touch device.
/// @param asDispatcher If `false`, do not set as "highDownDispatcher".
pub fn setAsHighDownDispatcher(el: &El, asDispatcher: bool) {
    let extendedEl = getECElement(el);
    // Make `highDownSilentOnTouch` and `onStateChange` only work after
    // `setAsHighDownDispatcher` called. Avoid it is modified by user unexpectedly.
    if extendedEl.highDownSilentOnTouch.get() {
        extendedEl.__highDownSilentOnTouch.set(true);
    }
    // Simple optimize, since this method might be
    // called for each elements of a group in some cases.
    // Emphasis, normal can be triggered manually by API or other components like hover link.
    // Also keep previous record.
    extendedEl.__highDownDispatcher.set(asDispatcher);
}

pub fn isHighDownDispatcher(el: &El) -> bool {
    el.tryInner::<ECElement>().is_some_and(|el| el.__highDownDispatcher.get())
}

/// Enable component highlight/downplay features:
/// + hover link (within the same name)
/// + focus blur in component
pub fn enableComponentHighDownFeatures(el: &El, componentModel: &ComponentModel, componentHighDownName: &Str) {
    let ecData = getECData(el);
    let mut ecData = ecData.borrow_mut();
    ecData.componentMainType = Some(componentModel.mainType.clone());
    ecData.componentIndex = Some(componentModel.componentIndex);
    ecData.componentHighDownName = Some(componentHighDownName.clone());
}

/// Support highlight/downplay record on each elements.
/// For the case: hover highlight/downplay (legend, visualMap, ...) and
/// user triggered highlight/downplay should not conflict.
/// Only all of the highlightDigit cleared, return to normal.
/// @return highlightDigit
pub fn getHighlightDigit(highlightKey: &str) -> Option<u32> {
    _highlightKeyMap.with_borrow_mut(|map| {
        if let Some(digit) = map.get(highlightKey) {
            return Some(*digit);
        }
        let digit = _highlightNextDigit.get();
        (digit <= 32).then(|| {
            _highlightNextDigit.set(digit + 1);
            map.insert(highlightKey.to_string(), digit);
            digit
        })
    })
}

pub fn isSelectChangePayload(payload: &Value) -> bool {
    let payloadType = payload.get("type");
    payloadType.is(SELECT_ACTION_TYPE) || payloadType.is(UNSELECT_ACTION_TYPE) || payloadType.is(TOGGLE_SELECT_ACTION_TYPE)
}

pub fn isHighDownPayload(payload: &Value) -> bool {
    let payloadType = payload.get("type");
    payloadType.is(HIGHLIGHT_ACTION_TYPE) || payloadType.is(DOWNPLAY_ACTION_TYPE)
}

pub fn savePathStates(el: &El) {
    let store = getSavedStates(el);
    let mut store = store.borrow_mut();
    store.normalFill = el.styleValue("fill");
    store.normalStroke = el.styleValue("stroke");

    let states = el.states.borrow();
    let selectStyle = states.at("select").get("style");
    store.selectFill = selectStyle.get("fill").clone();
    store.selectStroke = selectStyle.get("stroke").clone();
}
