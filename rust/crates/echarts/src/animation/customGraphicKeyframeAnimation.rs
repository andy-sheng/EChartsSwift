// Ported from echarts/src/animation/customGraphicKeyframeAnimation.ts — keep in sync with upstream
//! Helpers for creating keyframe based animations in custom series and graphic components.

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Object, Str, Value};
use zrender::animation::Animator;
use zrender::El;

use super::basicTransition::{getAnimationConfig, parseEasing, AnimatableModel, AnimationType};
use super::customGraphicTransition::ELEMENT_ANIMATABLE_PROPS;

#[derive(Default)]
struct StateToRestore(RefCell<Object>);

const KEYFRAME_EXCLUDE_KEYS: [&str; 5] = ["percent", "easing", "shape", "style", "extra"];

/// Stop previous keyframe animation and restore the attributes.
/// Avoid new keyframe animation starts with wrong internal state when the percent: 0 is not set.
pub fn stopPreviousKeyframeAnimationAndRestore(el: &El) {
    // Stop previous keyframe animation.
    el.stopAnimation(Some("keyframe"), false);
    // Restore
    let stateToRestore = el.inner::<StateToRestore>().0.borrow().clone();
    el.attr(&stateToRestore);
}

/// @param animationOpts `{duration, delay, easing, loop, keyframes}`, or an array of them. A keyframe is an object with
///     `percent`, `easing` and the members of the element, its `style`, its `shape` and its `extra`.
pub fn applyKeyframeAnimation(el: &El, animationOpts: &Value, animatableModel: &dyn AnimatableModel) {
    if !animatableModel.isAnimationEnabled() || !animationOpts.truthy() {
        return;
    }

    if let Some(animationOpts) = animationOpts.as_array() {
        for singleAnimationOpts in animationOpts {
            applyKeyframeAnimation(el, singleAnimationOpts, animatableModel);
        }
        return;
    }

    let keyframes = animationOpts.get("keyframes").as_array();
    let duration = animationOpts.get("duration").as_f64().or_else(|| {
        // Default to use duration of config.
        // NOTE: animation config from payload will be ignored because they are mainly for transitions.
        getAnimationConfig(AnimationType::Enter, animatableModel, Some(0), None, || Value::Undefined)
            .map(|config| config.duration)
    });

    let Some(duration) = duration.filter(|duration| *duration != 0.0 && !duration.is_nan()) else { return };
    let Some(mut keyframes) = keyframes.map(<[Value]>::to_vec) else { return };
    let percentOf = |kf: &Value| kf.get("percent").to_number();
    // Sort keyframes by percent.
    keyframes.sort_by(|a, b| percentOf(a).total_cmp(&percentOf(b)));

    let stateToRestore = el.inner::<StateToRestore>();

    for targetPropName in ELEMENT_ANIMATABLE_PROPS {
        let exists = match targetPropName {
            "style" => !el.isGroup(),
            "shape" => el.asPath().is_some(),
            "extra" => el.hasExtra(),
            _ => true,
        };
        if !exists {
            continue;
        }

        let mut created: Option<Rc<Animator>> = None;

        // (Upstream warns in development if there is no keyframe with percent: 1.)
        for kf in &keyframes {
            // Stop current animation.
            let kfValues = if targetPropName.is_empty() { kf } else { kf.get(targetPropName) };
            let Some(kfValues) = kfValues.as_object() else { continue };

            let isExcluded = |key: &Str| targetPropName.is_empty() && KEYFRAME_EXCLUDE_KEYS.contains(&&**key);
            let propKeys: Vec<Str> = kfValues.keys().filter(|key| !isExcluded(key)).cloned().collect();
            if propKeys.is_empty() {
                continue;
            }

            let animator = created.get_or_insert_with(|| {
                let animator = el.animate(targetPropName, animationOpts.get("loop").truthy(), true);
                animator.scope.replace(Some("keyframe".into()));
                animator
            });
            let animators = el.animators.borrow().clone();
            for other in animators {
                // Stop all other animation that is not keyframe.
                if !Rc::ptr_eq(&other, animator) && *other.targetName.borrow() == *animator.targetName.borrow() {
                    other.stopTracks(&propKeys, false);
                }
            }

            let mut saved = Object::new();
            for key in &propKeys {
                // Save original value.
                let value = match targetPropName {
                    "style" => el.styleValue(key),
                    "shape" => el.shapeValue(key),
                    "extra" => el.extra.borrow().at(key).clone(),
                    _ => el.getProp(key),
                };
                saved.set(key.clone(), value);
            }
            let mut stateToRestore = stateToRestore.0.borrow_mut();
            if targetPropName.is_empty() {
                stateToRestore.extend(&saved);
            } else {
                let mut savedTarget = stateToRestore.at(targetPropName).as_object().cloned().unwrap_or_default();
                savedTarget.extend(&saved);
                stateToRestore.set(targetPropName, savedTarget);
            }

            let easing = parseEasing(kf.get("easing"));
            animator.whenWithKeys(duration * percentOf(kf), kfValues, &propKeys, easing.as_ref());
        }
        let Some(animator) = created else { continue };

        animator
            .delay(animationOpts.get("delay").clone().or_falsy(0.0).to_number())
            .duration(duration)
            .start(parseEasing(animationOpts.get("easing")).as_ref());
    }
}
