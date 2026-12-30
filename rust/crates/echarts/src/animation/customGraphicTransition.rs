// Ported from echarts/src/animation/customGraphicTransition.ts — keep in sync with upstream
//! Helpers for creating transitions in custom series and graphic components.
//!
//! An option of an element can have `transition` (names of members, or 'all'), `enterFrom`, `leaveTo`, `enterAnimation`,
//! `updateAnimation` and `leaveAnimation`, and its `style`, `shape` and `extra` can have the first three as well.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str, Value};
use zrender::core::TRANSFORMABLE_PROPS;
use zrender::graphic::CompoundPathShape;
use zrender::{El, Element, ElementAnimateConfig};

use super::basicTransition::{getAnimationConfig, parseEasing, AnimatableModel, AnimationType};
use crate::util::model::normalizeToArray;

const LEGACY_TRANSFORM_PROPS_MAP: [(&str, [&str; 2]); 3] =
    [("position", ["x", "y"]), ("scale", ["scaleX", "scaleY"]), ("origin", ["originX", "originY"])];

/// "" means root
pub const ELEMENT_ANIMATABLE_PROPS: [&str; 4] = ["", "style", "shape", "extra"];

#[derive(Default)]
struct TransitionInnerStore {
    leaveToProps: RefCell<Option<Object>>,
    /// It gets the object of `transitionDuringAPI`.
    userDuring: RefCell<Value>,
}

fn transitionInnerStore(el: &El) -> Rc<TransitionInnerStore> {
    el.inner()
}

fn getElementAnimationConfig(
    animationType: AnimationType, el: &El, elOption: &Object, parentModel: &dyn AnimatableModel, dataIndex: Option<usize>,
) -> ElementAnimateConfig {
    let mut config = ElementAnimateConfig::default();
    if let Some(animation) = getAnimationConfig(animationType, parentModel, dataIndex, None, || Value::Undefined) {
        config.duration = Some(animation.duration);
        config.delay = Some(animation.delay);
        config.easing = animation.easing;
    }

    let userDuring = transitionInnerStore(el).userDuring.borrow().clone();
    // Only set when duration is > 0 and it's need to be animated.
    if hasDuration(&config) {
        // For simplicity, if during not specified, the previous during will not work any more.
        config.during = userDuring.as_func().is_some().then(|| duringCall(el, userDuring));
        config.setToFinal = true;
        config.scope = Some(animationType.as_str().into());
    }

    let animationProp = format!("{}Animation", animationType.as_str());
    if let Some(ofOption) = elOption.at(&animationProp).as_object() {
        if let Some(duration) = ofOption.get("duration") {
            config.duration = duration.as_f64();
        }
        if let Some(delay) = ofOption.get("delay") {
            config.delay = delay.as_f64();
        }
        if let Some(easing) = ofOption.get("easing") {
            config.easing = parseEasing(easing);
        }
    }
    config
}

fn hasDuration(config: &ElementAnimateConfig) -> bool {
    config.duration.is_some_and(|duration| duration > 0.0)
}

/// The option of the root, or of `style`, `shape` or `extra`
fn optionOf<'a>(elOption: &'a Object, propName: &str) -> Option<&'a Object> {
    if propName.is_empty() { Some(elOption) } else { elOption.at(propName).as_object() }
}

/// Adds the members to `props`, or to an object in it.
fn extendProps(props: &mut Object, propName: &'static str, source: &Object) {
    if propName.is_empty() {
        props.extend(source);
        return;
    }
    if !props.at(propName).is_object() {
        props.set(propName, Object::new());
    }
    if let Some(inner) = props.get_mut(propName).and_then(Value::object_mut) {
        inner.extend(source);
    }
}

#[derive(Clone, Copy, Default)]
pub struct ApplyUpdateTransitionOpt {
    pub dataIndex: Option<usize>,
    pub isInit: bool,
    pub clearStyle: bool,
}

pub fn applyUpdateTransition(
    el: &El, elOption: &Object, animatableModel: &dyn AnimatableModel, opts: ApplyUpdateTransitionOpt,
) {
    let ApplyUpdateTransitionOpt { dataIndex, isInit, clearStyle } = opts;

    let hasAnimation = animatableModel.isAnimationEnabled();
    // Save the meta info for further morphing. Like apply on the sub morphing elements.
    let store = transitionInnerStore(el);
    let styleOpt = elOption.at("style").as_object();
    store.userDuring.replace(elOption.at("during").clone());

    let mut transFromProps = Object::new();
    let mut propsToSet = Object::new();

    prepareTransformAllPropsFinal(elOption, &mut propsToSet);

    let compoundPaths = el.shape::<CompoundPathShape>().map(|shape| shape.paths.clone());
    if let Some(paths) = compoundPaths {
        // We cannot directly clone shape for compoundPath,
        // because it makes the path to be an object instead of a Path instance,
        // and thus missing `buildPath` method.
        // (Without `shape.paths` in an update upstream throws an error.)
        let optionPaths = elOption.at("shape").get("paths").as_array().unwrap_or_default();
        for (path, elPath) in optionPaths.iter().zip(paths) {
            if let Some(shape) = path.get("shape").as_object() {
                elPath.replaceShape(shape);
            }
        }
    } else {
        prepareShapeOrExtraAllPropsFinal("shape", elOption, &mut propsToSet);
        prepareShapeOrExtraAllPropsFinal("extra", elOption, &mut propsToSet);
    }

    if !isInit && hasAnimation {
        prepareTransformTransitionFrom(el, elOption, &mut transFromProps);
        prepareShapeOrExtraTransitionFrom("shape", el, elOption, &mut transFromProps);
        prepareShapeOrExtraTransitionFrom("extra", el, elOption, &mut transFromProps);
        prepareStyleTransitionFrom(el, elOption, styleOpt, &mut transFromProps);
    }

    applyPropsDirectly(el, &propsToSet, styleOpt, clearStyle);
    applyMiscProps(el, elOption);

    if hasAnimation {
        if isInit {
            let mut enterFromProps = Object::new();
            for propName in ELEMENT_ANIMATABLE_PROPS {
                let enterFrom = optionOf(elOption, propName).map(|prop| prop.at("enterFrom"));
                if let Some(enterFrom) = enterFrom.and_then(Value::as_object) {
                    extendProps(&mut enterFromProps, propName, enterFrom);
                }
            }
            let config = getElementAnimationConfig(AnimationType::Enter, el, elOption, animatableModel, dataIndex);
            if hasDuration(&config) {
                el.animateFrom(&enterFromProps, &config, None);
            }
        } else {
            applyPropsTransition(el, elOption, dataIndex.unwrap_or(0), animatableModel, &transFromProps);
        }
    }
    // Store leave to be used in leave transition.
    updateLeaveTo(el, elOption);

    if styleOpt.is_some() {
        el.dirty();
    } else {
        el.markRedraw();
    }
}

pub fn updateLeaveTo(el: &El, elOption: &Object) {
    // Try merge to previous set leaveTo
    for propName in ELEMENT_ANIMATABLE_PROPS {
        let leaveTo = optionOf(elOption, propName).map(|prop| prop.at("leaveTo"));
        if let Some(leaveTo) = leaveTo.and_then(Value::as_object) {
            let store = transitionInnerStore(el);
            extendProps(store.leaveToProps.borrow_mut().get_or_insert_default(), propName, leaveTo);
        }
    }
}

/// @param elOption upstream has an error here: the custom series and the graphic component give an option that they have
///     never stored, so that an element with `leaveTo` throws when it is removed. Without the option there is only no
///     `updateAnimation`.
pub fn applyLeaveTransition(
    el: &El, elOption: Option<&Object>, animatableModel: &dyn AnimatableModel, onRemove: Option<Rc<dyn Fn()>>,
) {
    let parent = el.parent();
    let leaveToProps = transitionInnerStore(el).leaveToProps.borrow().clone();
    let remove = {
        let (parent, el) = (parent.as_ref().map(Rc::downgrade), Rc::downgrade(el));
        move || {
            if let (Some(parent), Some(el)) = (parent.as_ref().and_then(Weak::upgrade), el.upgrade()) {
                parent.remove(&el);
            }
            if let Some(onRemove) = &onRemove {
                onRemove();
            }
        }
    };
    if let Some(leaveToProps) = leaveToProps {
        // TODO TODO use leave after leaveAnimation in series is introduced
        // TODO Data index?
        let empty = Object::new();
        let elOption = elOption.unwrap_or(&empty);
        let mut config = getElementAnimationConfig(AnimationType::Update, el, elOption, animatableModel, Some(0));
        config.done = Some(Rc::new(remove));
        el.animateTo(&leaveToProps, &config, None);
    } else {
        remove();
    }
}

pub fn isTransitionAll(transition: &Value) -> bool {
    transition.is("all")
}

/// `indexOf(transition, name) >= 0`, where `transition` is a name or a list of names
pub fn hasTransition(transition: &Value, name: &str) -> bool {
    match transition {
        Value::Array(names) => names.iter().any(|item| item.is(name)),
        names => names.as_str().is_some_and(|names| names.contains(name)),
    }
}

fn applyPropsDirectly(el: &El, allPropsFinal: &Object, styleOpt: Option<&Object>, clearStyle: bool) {
    if let (false, Some(styleOpt)) = (el.isGroup(), styleOpt) {
        if clearStyle {
            el.useStyle(Object::new());

            // When style object changed, how to trade the existing animation?
            // It is probably complicated and not needed to cover all the cases.
            // But still need consider the case:
            // (1) When using init animation on `style.opacity`, and before the animation
            //     ended users triggers an update by mousewhel. At that time the init
            //     animation should better be continued rather than terminated.
            //     So after `useStyle` called, we should change the animation target manually
            //     to continue the effect of the init animation.
            // (2) PENDING: If the previous animation targeted at a `val1`, and currently we need
            //     to update the value to `val2` and no animation declared, should be terminate
            //     the previous animation or just modify the target of the animation?
            //     Therotically That will happen not only on `style` but also on `shape` and
            //     `transfrom` props. But we haven't handle this case at present yet.
            // (3) PENDING: Is it proper to visit `animators` and `targetName`?
            for animator in el.animators.borrow().iter() {
                // targetName is the "topKey".
                if animator.targetName.borrow().as_deref() == Some("style") {
                    animator.getTarget().updateTarget();
                }
            }
        }
        el.setStyle(styleOpt);
    }

    // Not set style here. (The style is null in upstream, which only makes it dirty.)
    if !el.isGroup() {
        el.dirtyStyle(false);
    }
    // Set el to the final state firstly.
    el.attr(allPropsFinal);
}

fn applyPropsTransition(
    el: &El, elOption: &Object, dataIndex: usize, model: &dyn AnimatableModel, transFromProps: &Object,
) {
    let config = getElementAnimationConfig(AnimationType::Update, el, elOption, model, Some(dataIndex));
    if hasDuration(&config) {
        el.animateFrom(transFromProps, &config, None);
    }
}

fn applyMiscProps(el: &El, elOption: &Object) {
    // Merge by default.
    if let Some(silent) = elOption.get("silent") {
        el.silent.set(silent.truthy());
    }
    if let Some(ignore) = elOption.get("ignore") {
        el.ignore.set(ignore.truthy());
    }
    if let (false, Some(invisible)) = (el.isGroup(), elOption.get("invisible")) {
        el.invisible.set(invisible.truthy());
    }
    if let (Some(path), Some(autoBatch)) = (el.asPath(), elOption.get("autoBatch")) {
        path.autoBatch.set(autoBatch.truthy());
    }
}

thread_local! {
    // Use it to avoid it be exposed to user.
    static tmpDuringScope: RefCell<Weak<Element>> = RefCell::default();
    static transitionDuringAPI: Value = createTransitionDuringAPI();
}

/// What a `during` function gets. Its methods are for the element that the function belongs to.
///
/// (Upstream throws in development if a key is not one of the element.)
fn createTransitionDuringAPI() -> Value {
    // upstream: `return this`
    fn this() -> Value {
        transitionDuringAPI.with(Value::clone)
    }
    let method = |call: fn(&El, &Str, Value) -> Value| {
        Value::func(move |args| {
            let key = match args.first() {
                Some(Value::Str(key)) => key.clone(),
                _ => return Value::Undefined,
            };
            match tmpDuringScope.with_borrow(Weak::upgrade) {
                Some(el) => call(&el, &key, args.get(1).cloned().unwrap_or_default()),
                None => Value::Undefined,
            }
        })
    };
    obj! {
        // Usually other props do not need to be changed in animation during.
        setTransform: method(|el, key, val| {
            el.setProp(key, val);
            this()
        }),
        getTransform: method(|el, key, _| el.getProp(key)),
        setShape: method(|el, key, val| {
            el.setShapeValue(key.clone(), val);
            this()
        }),
        getShape: method(|el, key, _| el.shapeValue(key)),
        setStyle: method(|el, key, val| {
            if !el.isGroup() {
                el.setStyleValue(key.clone(), val);
            }
            this()
        }),
        getStyle: method(|el, key, _| if el.isGroup() { Value::Undefined } else { el.styleValue(key) }),
        setExtra: method(|el, key, val| {
            el.extra.borrow_mut().set(key.clone(), val);
            this()
        }),
        getExtra: method(|el, key, _| el.extra.borrow().at(key).clone()),
    }
    .into()
}

/// upstream: `bind(duringCall, {el, userDuring})`
fn duringCall(el: &El, userDuring: Value) -> Rc<dyn Fn(f64)> {
    // Do not provide "percent" until some requirements come.
    // Because consider thies case:
    // enterFrom: {x: 100, y: 30}, transition: 'x'.
    // And enter duration is different from update duration.
    // Thus it might be confused about the meaning of "percent" in during callback.
    let scope = RefCell::new(Some((Rc::downgrade(el), userDuring)));
    Rc::new(move |_| {
        let Some((el, scopeUserDuring)) = scope.borrow().clone() else { return };
        let Some(el) = el.upgrade() else { return };
        // If el is remove from zr by reason like legend, during still need to called,
        // because el will be added back to zr and the prop value should not be incorrect.

        // Ensured a during is only called once in each animation frame.
        // If a during is called multiple times in one frame, maybe some users' calculation logic
        // might be wrong (not sure whether this usage exists).
        // The case of a during might be called twice can be: by default there is a animator for
        // 'x', 'y' when init. Before the init animation finished, call `setOption` to start
        // another animators for 'style'/'shape'/'extra'.
        let isLatest = transitionInnerStore(&el).userDuring.borrow().strict_eq(&scopeUserDuring);
        if !isLatest {
            // release
            scope.take();
            return;
        }

        tmpDuringScope.replace(Rc::downgrade(&el));

        // Give no `this` to user in "during" calling.
        if let Some(during) = scopeUserDuring.as_func() {
            (during.0)(&[transitionDuringAPI.with(Value::clone)]);
        }

        // FIXME: if in future meet the case that some prop will be both modified in `during` and `state`,
        // consider the issue that the prop might be incorrect when return to "normal" state.
    })
}

fn prepareShapeOrExtraTransitionFrom(
    mainAttr: &'static str, fromEl: &El, elOption: &Object, transFromProps: &mut Object,
) {
    let Some(attrOpt) = elOption.at(mainAttr).as_object() else { return };

    let elPropsInAttr = match mainAttr {
        "shape" => fromEl.asPath().map(|_| fromEl.shapeObject()),
        _ => fromEl.hasExtra().then(|| fromEl.extra.borrow().clone()),
    };
    let Some(elPropsInAttr) = elPropsInAttr else { return };

    let transition = elOption.at("transition");
    let attrTransition = attrOpt.at("transition");
    let transFromPropsInAttr = if attrTransition.truthy() {
        if isTransitionAll(attrTransition) {
            elPropsInAttr
        } else {
            let mut transFromPropsInAttr = Object::new();
            for key in normalizeToArray(attrTransition) {
                let key = key.to_js_string();
                transFromPropsInAttr.set(Str::new(&key), elPropsInAttr.at(&key).clone());
            }
            transFromPropsInAttr
        }
    } else if isTransitionAll(transition) || hasTransition(transition, mainAttr) {
        let mut transFromPropsInAttr = Object::new();
        for (key, elVal) in elPropsInAttr.iter() {
            if isNonStyleTransitionEnabled(attrOpt.at(key)) {
                transFromPropsInAttr.set(key.clone(), elVal.clone());
            }
        }
        transFromPropsInAttr
    } else {
        return;
    };
    transFromProps.set(mainAttr, transFromPropsInAttr);
}

fn prepareShapeOrExtraAllPropsFinal(mainAttr: &'static str, elOption: &Object, allProps: &mut Object) {
    if let Some(attrOpt) = elOption.at(mainAttr).as_object() {
        // To avoid share one object with different element, and
        // to avoid user modify the object inexpectedly, have to clone.
        allProps.set(mainAttr, attrOpt.clone());
    }
}

fn prepareTransformTransitionFrom(el: &El, elOption: &Object, transFromProps: &mut Object) {
    let transition = elOption.at("transition");
    let transitionKeys = if isTransitionAll(transition) {
        TRANSFORMABLE_PROPS.map(Value::from).to_vec()
    } else {
        normalizeToArray(transition)
    };
    for key in transitionKeys {
        let Value::Str(key) = key else { continue };
        if matches!(&*key, "style" | "shape" | "extra") {
            continue;
        }
        // (Upstream warns in development if the key is not one of `TRANSFORMABLE_PROPS`.)
        // Do not clone, animator will perform that clone.
        let elVal = el.getProp(&key);
        transFromProps.set(key, elVal);
    }
}

fn prepareTransformAllPropsFinal(elOption: &Object, allProps: &mut Object) {
    for (legacyName, xyName) in LEGACY_TRANSFORM_PROPS_MAP {
        let legacyArr = elOption.at(legacyName);
        if legacyArr.truthy() {
            allProps.set(xyName[0], legacyArr.at(0).clone());
            allProps.set(xyName[1], legacyArr.at(1).clone());
        }
    }

    for key in TRANSFORMABLE_PROPS {
        if !elOption.at(key).is_nullish() {
            allProps.set(key, elOption.at(key).clone());
        }
    }
}

fn prepareStyleTransitionFrom(fromEl: &El, elOption: &Object, styleOpt: Option<&Object>, transFromProps: &mut Object) {
    let Some(styleOpt) = styleOpt.filter(|_| !fromEl.isGroup()) else { return };

    let styleTransition = styleOpt.at("transition");
    let elTransition = elOption.at("transition");
    let transitionKeys: Vec<Str> = if styleTransition.truthy() && !isTransitionAll(styleTransition) {
        normalizeToArray(styleTransition).iter().map(|key| Str::new(&key.to_js_string())).collect()
    } else if isTransitionAll(elTransition) || isTransitionAll(styleTransition) || hasTransition(elTransition, "style") {
        styleOpt.keys().filter(|key| fromEl.animatesStyle(key)).cloned().collect()
    } else {
        return;
    };
    // Do not clone, see `checkNonStyleTansitionRefer`.
    let transFromStyleProps: Object = transitionKeys.into_iter().map(|key| (key.clone(), fromEl.styleValue(&key))).collect();
    transFromProps.set("style", transFromStyleProps);
}

/// (Two arrays are never the same object here.)
fn isNonStyleTransitionEnabled(optVal: &Value) -> bool {
    // The same as `checkNonStyleTansitionRefer`.
    let isArrayLike = optVal.is_array() || matches!(optVal, Value::Native(_));
    isArrayLike || !optVal.is_nullish() && optVal.to_number().is_finite()
}
