//! Compares with what upstream computes. `Oracle/dump-zrender.js` writes `fixtures/core.json`.

use jsvalue::{parse, Object, Str, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use zrender::animation::{Animation, AnimationEasing, AnimationTarget, Animator};
use zrender::core::{matrix, platform, Transformable, TRANSFORMABLE_PROPS};
use zrender::tool::color::{self, HSLValue};

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/core.json", env!("CARGO_MANIFEST_DIR"));
    parse(&std::fs::read_to_string(path).unwrap()).unwrap().get(name).clone()
}

/// Whether two values are the same, with a small tolerance for numbers, also for those in a color.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Num(a), Value::Num(b)) => (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0),
        // The fixture has a string for a number that JSON does not have.
        (Value::Num(a), Value::Str(b)) => jsvalue::num_to_string(*a) == **b,
        (Value::Str(a), Value::Str(b)) => {
            a == b || {
                let parts = |s: &str| s.split([',', '(', ')']).map(str::to_string).collect::<Vec<_>>();
                let (a, b) = (parts(a), parts(b));
                a.len() == b.len()
                    && a.iter().zip(&b).all(|(a, b)| match (a.parse::<f64>(), b.parse::<f64>()) {
                        (Ok(a), Ok(b)) => (a - b).abs() < 1e-9,
                        _ => a == b,
                    })
            }
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(&**b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|other| same(v, other)))
        }
        _ => a.is_nullish() && b.is_nullish() || a == b,
    }
}

#[track_caller]
fn check(actual: impl Into<Value>, expected: &Value, what: &Value) {
    let actual = actual.into();
    assert!(same(&actual, expected), "{what:?}\n  actual {actual:?}\nexpected {expected:?}");
}

fn numbers(values: &[f64]) -> Value {
    values.iter().map(|v| Value::Num(*v)).collect::<Vec<_>>().into()
}

fn array(value: &Value) -> Vec<f64> {
    value.as_array().unwrap().iter().map(Value::to_number).collect()
}

#[test]
fn easings() {
    for (name, expected) in fixture("easing").as_object().unwrap().iter() {
        let func = AnimationEasing::from(&**name).func().unwrap_or_else(|| panic!("no {name}"));
        let actual: Vec<f64> = (0..=40).map(|i| func(i as f64 / 40.0)).collect();
        check(numbers(&actual), expected, &Value::from(name.to_string()));
    }
    assert!(AnimationEasing::from("other").func().is_none());
}

#[test]
fn colors() {
    let cases = fixture("color");
    let each = |name: &str, f: &dyn Fn(&[Value]) -> Value| {
        for case in cases.get(name).as_array().unwrap() {
            let (expected, arguments) = case.as_array().unwrap().split_last().unwrap();
            check(f(arguments), expected, case);
        }
    };
    fn str(value: &Value) -> &str {
        value.as_str().unwrap()
    }
    fn hsl(value: &Value) -> Option<HSLValue<'_>> {
        value.as_str().map(HSLValue::Str).or_else(|| value.as_f64().map(HSLValue::Num))
    }
    each("parse", &|a| color::parse(str(&a[0])).map(|c| numbers(&c)).into());
    each("lift", &|a| color::lift(str(&a[0]), a[1].to_number()).into());
    each("toHex", &|a| color::toHex(str(&a[0])).into());
    each("modifyHSL", &|a| color::modifyHSL(str(&a[0]), hsl(&a[1]), hsl(&a[2]), hsl(&a[3])).into());
    each("modifyAlpha", &|a| color::modifyAlpha(str(&a[0]), 0.3).into());
    each("lum", &|a| color::lum(str(&a[0]), 0.7).into());
    each("lerp", &|a| {
        let colors: Vec<&str> = a[0].as_array().unwrap().iter().map(str).collect();
        color::lerp(a[1].to_number(), &colors).into()
    });
    each("liftColor", &|a| color::liftColor(&a[0]));
}

#[test]
fn transforms() {
    for case in fixture("transform").as_array().unwrap() {
        let make = |name: &str| {
            let mut t = Transformable::default();
            for (key, value) in TRANSFORMABLE_PROPS.iter().zip(array(case.get(name))) {
                *t.propMut(key).unwrap() = value;
            }
            t
        };
        let mut parent = make("parent");
        parent.updateTransform(None);
        let mut child = make("child");
        child.globalScaleRatio = case.get("globalScaleRatio").to_number();
        child.updateTransform(parent.transform.as_ref());
        let matrix = |m: Option<matrix::MatrixArray>| Value::from(m.map(|m| numbers(&m)));
        check(matrix(child.transform), case.get("transform"), case);
        check(matrix(child.invTransform), case.get("invTransform"), case);
        check(numbers(&child.transformCoordToGlobal(10.0, 20.0)), case.get("global"), case);
        check(numbers(&child.transformCoordToLocal(10.0, 20.0)), case.get("local"), case);
        check(child.getLineScale(), case.get("lineScale"), case);
        check(numbers(&child.getGlobalScale()), case.get("globalScale"), case);
        child.decomposeTransform(parent.transform.and(parent.invTransform).as_ref());
        let decomposed: Vec<f64> = TRANSFORMABLE_PROPS.iter().map(|k| child.prop(k).unwrap()).collect();
        check(numbers(&decomposed), case.get("decomposed"), case);
    }
}

#[test]
fn matrix_rotates_around_a_pivot() {
    let m = [
        0.9659258262890683, 0.25881904510252074, -0.25881904510252074, 0.9659258262890683,
        40.213201392710246, -26.96358986452364,
    ];
    let result = matrix::rotate(&m, -0.2617993877991494, [122.511, 139.243]);
    let expected = [
        0.8660254037844387, 0.49999999999999994, -0.49999999999999994, 0.8660254037844387,
        86.03486175696463, -42.600475299156585,
    ];
    for (a, e) in result.iter().zip(expected) {
        assert!((a - e).abs() < 1e-5);
    }
}

struct Target(RefCell<Object>);

impl AnimationTarget for Target {
    fn getProp(&self, key: &str) -> Value {
        self.0.borrow().get(key).cloned().unwrap_or_default()
    }
    fn setProp(&self, key: &str, value: Value) {
        self.0.borrow_mut().set(key.to_string(), value);
    }
}

#[test]
fn animators() {
    let now = Rc::new(Cell::new(0.0));
    let clock = now.clone();
    platform::setPlatformAPI(|p| p.getTime = Rc::new(move || clock.get()));

    for case in fixture("animator").as_array().unwrap() {
        let spec = case.get("spec");
        now.set(1000.0);
        let animation = Animation::new();
        animation.start();
        let target = Rc::new(Target(RefCell::new(spec.get("target").as_object().unwrap().clone())));
        let log = Rc::new(RefCell::new(Vec::<Value>::new()));
        let easing = |v: &Value| v.as_str().map(AnimationEasing::from);

        let start = |spec: &Value, additiveTo: Option<Vec<Rc<Animator>>>| {
            let animator = Animator::new(target.clone(), spec.get("loop").truthy(), true, additiveTo);
            animation.addAnimator(&animator);
            if spec.get("delay").truthy() {
                animator.delay(spec.get("delay").to_number());
            }
            for when in spec.get("when").as_array().unwrap() {
                animator.when(when.at(0).to_number(), when.at(1).as_object().unwrap(), easing(when.at(2)).as_ref());
            }
            if spec.get("duration").truthy() {
                animator.duration(spec.get("duration").to_number());
            }
            let (done, aborted) = (log.clone(), log.clone());
            animator.done(move || done.borrow_mut().push("done".into()));
            animator.aborted(move || aborted.borrow_mut().push("aborted".into()));
            animator.start(easing(spec.get("easing")).as_ref());
            animator
        };

        let animator = start(spec, None);
        let mut others = Vec::new();
        for (i, expected) in case.get("frames").as_array().unwrap().iter().enumerate() {
            let t = i as f64 * 100.0;
            let is = |name: &str| spec.get(name).as_f64() == Some(t);
            now.set(1000.0 + t);
            if is("stopAt") {
                animator.stop(spec.get("forwardToLast").truthy());
            }
            if is("stopTracksAt") {
                let tracks = spec.get("tracks").as_array().unwrap();
                let tracks: Vec<Str> = tracks.iter().map(|t| Str::new(t.as_str().unwrap())).collect();
                animator.stopTracks(&tracks, false);
            }
            if is("pauseAt") {
                animator.pause();
            }
            if is("resumeAt") {
                animator.resume();
            }
            if is("changeAt") {
                animator.__changeFinalValue(spec.get("final").as_object().unwrap());
            }
            if spec.get("second").get("at").as_f64() == Some(t) {
                others.push(start(spec.get("second"), Some(vec![animator.clone()])));
            }
            animation.update(false);
            let actual: Vec<Value> = vec![
                target.0.borrow().clone().into(),
                log.borrow_mut().drain(..).collect::<Vec<_>>().into(),
                animation.isFinished().into(),
            ];
            assert!(
                same(&actual.clone().into(), expected),
                "{}\nat {t}\n  actual {actual:?}\nexpected {expected:?}",
                spec.to_json(),
            );
        }
    }
}
