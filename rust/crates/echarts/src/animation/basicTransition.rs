// Ported from echarts/src/animation/basicTransition.ts — keep in sync with upstream
//! Basic transitions in the same series when shapes are the same.

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::animation::AnimationEasing;
use zrender::{El, Element, ElementAnimateConfig};

use crate::model::{ComponentModel, Model};

// Stored properties for further transition.
#[derive(Default)]
struct TransitionStore {
    oldStyle: RefCell<Option<Object>>,
}

/// A model that says whether and how to animate.
pub trait AnimatableModel {
    fn model(&self) -> &Model;
    fn isAnimationEnabled(&self) -> bool {
        self.model().isAnimationEnabled()
    }
    /// What the `animationDelay` callback gets as the second argument. Only pictorial bar has this method.
    fn getAnimationDelayParams(&self, _el: &El, _dataIndex: Option<usize>) -> Value {
        Value::Undefined
    }
}

impl AnimatableModel for Model {
    fn model(&self) -> &Model {
        self
    }
}

// TODO: `getAnimationDelayParams` of pictorial bar
impl AnimatableModel for ComponentModel {
    fn model(&self) -> &Model {
        self
    }
    fn isAnimationEnabled(&self) -> bool {
        self.isAnimationEnabled()
    }
}

impl<T: AnimatableModel> AnimatableModel for Rc<T> {
    fn model(&self) -> &Model {
        (**self).model()
    }
    fn isAnimationEnabled(&self) -> bool {
        AnimatableModel::isAnimationEnabled(&**self)
    }
    fn getAnimationDelayParams(&self, el: &El, dataIndex: Option<usize>) -> Value {
        (**self).getAnimationDelayParams(el, dataIndex)
    }
}

#[derive(Clone, Default)]
pub struct AnimateOrSetPropsOption {
    pub dataIndex: Option<usize>,
    pub cb: Option<Rc<dyn Fn()>>,
    pub during: Option<Rc<dyn Fn(f64)>>,
    /// `AnimationOption`
    pub removeOpt: Option<Object>,
    pub isFrom: bool,
}

impl From<usize> for AnimateOrSetPropsOption {
    fn from(dataIndex: usize) -> Self {
        AnimateOrSetPropsOption { dataIndex: Some(dataIndex), ..Default::default() }
    }
}

impl From<Option<usize>> for AnimateOrSetPropsOption {
    fn from(dataIndex: Option<usize>) -> Self {
        AnimateOrSetPropsOption { dataIndex, ..Default::default() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AnimationType {
    Enter,
    Update,
    Leave,
}

impl AnimationType {
    fn as_str(self) -> &'static str {
        match self {
            AnimationType::Enter => "enter",
            AnimationType::Update => "update",
            AnimationType::Leave => "leave",
        }
    }
}

pub struct AnimationConfig {
    pub duration: f64,
    pub delay: f64,
    pub easing: Option<AnimationEasing>,
}

/// A name or a function
pub fn parseEasing(easing: &Value) -> Option<AnimationEasing> {
    match easing {
        Value::Str(name) if !name.is_empty() => Some(AnimationEasing::from(&**name)),
        Value::Func(func) => {
            let func = func.clone();
            Some(AnimationEasing::Func(Rc::new(move |percent| (func.0)(&[percent.into()]).to_number())))
        }
        _ => None,
    }
}

/// Return null if animation is disabled.
pub fn getAnimationConfig(
    animationType: AnimationType,
    animatableModel: &dyn AnimatableModel,
    dataIndex: Option<usize>,
    // Extra opts can override the option in animatable model.
    extraOpts: Option<&Object>,
    // TODO It's only for pictorial bar now.
    extraDelayParams: impl Fn() -> Value,
) -> Option<AnimationConfig> {
    // Check if there is global animation configuration from dataZoom/resize can override the config in option.
    // If animation is enabled. Will use this animation config in payload.
    // If animation is disabled. Just ignore it.
    let model = animatableModel.model();
    let animationPayload =
        model.ecModel().map_or(Value::Undefined, |ecModel| ecModel.getUpdatePayload().get("animation").clone());

    if !animatableModel.isAnimationEnabled() {
        return None;
    }

    let isUpdate = animationType == AnimationType::Update;
    let [mut duration, mut easing, mut delay] = match extraOpts {
        Some(extraOpts) => {
            [extraOpts.at("duration").clone().or(200.0), extraOpts.at("easing").clone().or("cubicOut"), 0.0.into()]
        }
        None if isUpdate => {
            ["animationDurationUpdate", "animationEasingUpdate", "animationDelayUpdate"].map(|key| model.getShallow(key))
        }
        None => ["animationDuration", "animationEasing", "animationDelay"].map(|key| model.getShallow(key)),
    };
    // animation from payload has highest priority.
    for (value, key) in [(&mut duration, "duration"), (&mut easing, "easing"), (&mut delay, "delay")] {
        let ofPayload = animationPayload.get(key);
        if !ofPayload.is_nullish() {
            *value = ofPayload.clone();
        }
    }
    if let Value::Func(func) = &delay {
        delay = (func.0)(&[dataIndex.into(), extraDelayParams()]);
    }
    if let Value::Func(func) = &duration {
        duration = (func.0)(&[dataIndex.into()]);
    }
    Some(AnimationConfig {
        duration: duration.or_falsy(0.0).to_number(),
        delay: delay.or_falsy(0.0).to_number(),
        easing: parseEasing(&easing),
    })
}

fn animateOrSetProps(
    animationType: AnimationType,
    el: &El,
    props: &Object,
    animatableModel: &dyn AnimatableModel,
    opt: AnimateOrSetPropsOption,
) {
    let AnimateOrSetPropsOption { dataIndex, cb, during, removeOpt, isFrom } = opt;
    let isRemove = animationType == AnimationType::Leave;

    if !isRemove {
        // Must stop the remove animation.
        el.stopAnimation(Some("leave"), false);
    }

    let animationConfig = getAnimationConfig(
        animationType,
        animatableModel,
        dataIndex,
        isRemove.then(|| removeOpt.unwrap_or_default()).as_ref(),
        || animatableModel.getAnimationDelayParams(el, dataIndex),
    );
    if let Some(animationConfig) = animationConfig.filter(|config| config.duration > 0.0) {
        let animateConfig = ElementAnimateConfig {
            duration: Some(animationConfig.duration),
            delay: Some(animationConfig.delay),
            easing: animationConfig.easing,
            force: cb.is_some() || during.is_some(),
            done: cb,
            // Set to final state in update/init animation.
            // So the post processing based on the path shape can be done correctly.
            setToFinal: !isRemove,
            scope: Some(animationType.as_str().into()),
            during,
            ..Default::default()
        };

        if isFrom {
            el.animateFrom(props, &animateConfig, None);
        } else {
            el.animateTo(props, &animateConfig, None);
        }
    } else {
        el.stopAnimation(None, false);
        // If `isFrom`, the props is the "from" props.
        if !isFrom {
            el.attr(props);
        }
        // Call during at least once.
        if let Some(during) = during {
            during(1.0);
        }
        if let Some(cb) = cb {
            cb();
        }
    }
}

/// Update graphic element properties with or without animation according to the
/// configuration in series.
///
/// Caution: this method will stop previous animation.
/// So do not use this method to one element twice before
/// animation starts, unless you know what you are doing.
///
/// @param opt can be only a dataIndex
pub fn updateProps(
    el: &El,
    props: &Object,
    animatableModel: &dyn AnimatableModel,
    opt: impl Into<AnimateOrSetPropsOption>,
) {
    animateOrSetProps(AnimationType::Update, el, props, animatableModel, opt.into());
}

/// Init graphic element properties with or without animation according to the
/// configuration in series.
///
/// Caution: this method will stop previous animation.
/// So do not use this method to one element twice before
/// animation starts, unless you know what you are doing.
///
/// @param opt can be only a dataIndex
pub fn initProps(
    el: &El,
    props: &Object,
    animatableModel: &dyn AnimatableModel,
    opt: impl Into<AnimateOrSetPropsOption>,
) {
    animateOrSetProps(AnimationType::Enter, el, props, animatableModel, opt.into());
}

/// If element is removed.
/// It can determine if element is having remove animation.
pub fn isElementRemoved(el: &Element) -> bool {
    el.zr().is_none() || el.animators.borrow().iter().any(|animator| animator.scope.borrow().as_deref() == Some("leave"))
}

/// Remove graphic element
///
/// @param opt can be only a dataIndex
pub fn removeElement(
    el: &El,
    props: &Object,
    animatableModel: &dyn AnimatableModel,
    opt: impl Into<AnimateOrSetPropsOption>,
) {
    // Don't do remove animation twice.
    if isElementRemoved(el) {
        return;
    }

    animateOrSetProps(AnimationType::Leave, el, props, animatableModel, opt.into());
}

fn fadeOutDisplayable(el: &El, animatableModel: &dyn AnimatableModel, dataIndex: Option<usize>, done: Rc<dyn Fn()>) {
    el.removeTextContent();
    el.removeTextGuideLine();
    let opt = AnimateOrSetPropsOption { dataIndex, cb: Some(done), ..Default::default() };
    removeElement(el, &obj! { style: obj! { opacity: 0.0 } }, animatableModel, opt);
}

pub fn removeElementWithFadeOut(el: &El, animatableModel: &dyn AnimatableModel, dataIndex: Option<usize>) {
    let removed = Rc::downgrade(el);
    let doRemove: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(el) = removed.upgrade() {
            if let Some(parent) = el.parent() {
                parent.remove(&el);
            }
        }
    });
    // Hide label and labelLine first
    // TODO Also use fade out animation?
    el.traverse(&mut |disp| {
        if !disp.isGroup() {
            // Can invoke doRemove multiple times.
            fadeOutDisplayable(disp, animatableModel, dataIndex, doRemove.clone());
        }
        false
    });
}

/// Save old style for style transition in universalTransition module.
/// It's used when element will be reused in each render.
/// For chart like map, heatmap, which will always create new element.
/// We don't need to save this because universalTransition can get old style from the old element
pub fn saveOldStyle(el: &El) {
    *el.inner::<TransitionStore>().oldStyle.borrow_mut() = Some(el.style().clone());
}

pub fn getOldStyle(el: &El) -> Option<Object> {
    el.tryInner::<TransitionStore>().and_then(|store| store.oldStyle.borrow().clone())
}
