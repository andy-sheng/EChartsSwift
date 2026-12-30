//! Compares with what upstream computes. `Oracle/dump-zrender.js` writes `fixtures/geometry.json`.

use jsvalue::{parse, Value};
use zrender::core::matrix::MatrixArray;
use zrender::core::{BoundingRect, BoundingRectIntersectOpt, OrientedBoundingRect, PathProxy, Point};
use zrender::graphic::shape::create;
use zrender::tool::{path::createPathProxyFromString, transformPath};

fn fixture(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/fixtures/geometry.json", env!("CARGO_MANIFEST_DIR"));
    parse(&std::fs::read_to_string(path).unwrap()).unwrap().get(name).as_array().unwrap().to_vec()
}

fn numbers(value: &Value) -> Vec<f64> {
    value.as_array().unwrap().iter().map(Value::to_number).collect()
}

fn matrix(value: &Value) -> Option<MatrixArray> {
    value.is_array().then(|| numbers(value).try_into().unwrap())
}

#[track_caller]
fn check(actual: &[f64], expected: &Value, case: &Value) {
    let expected = numbers(expected);
    let same = |(a, b): (&f64, &f64)| a.is_nan() && b.is_nan() || (a - b).abs() < 1e-9 * a.abs().max(1.0);
    let equal = actual.len() == expected.len() && actual.iter().zip(&expected).all(same);
    assert!(equal, "{}\n  actual {actual:?}\nexpected {expected:?}", case.to_json());
}

#[test]
fn paths() {
    for case in fixture("paths") {
        let mut path = createPathProxyFromString(case.at(0).as_str().unwrap());
        check(&path.data, case.at(1), &case);
        transformPath(&mut path, &matrix(case.at(2)).unwrap());
        check(&path.data, case.at(3), &case);
    }
}

#[test]
fn orientedRects() {
    for case in fixture("rects") {
        let rect = |value: &Value| {
            let r = numbers(value.at(0));
            OrientedBoundingRect::new(&BoundingRect::new(r[0], r[1], r[2], r[3]), matrix(value.at(1)).as_ref())
        };
        let (a, b, opt) = (rect(case.at(0)), rect(case.at(1)), case.at(2));
        let opt = BoundingRectIntersectOpt {
            direction: opt.get("direction").as_f64(),
            bidirectional: opt.get("bidirectional").as_bool(),
            touchThreshold: opt.get("touchThreshold").as_f64(),
            clamp: false,
        };
        assert_eq!(a.intersect(&b, None, &opt), case.at(3).truthy(), "{}", case.to_json());
        let mut mtv = Point::new(1.0, 2.0);
        assert_eq!(a.intersect(&b, Some(&mut mtv), &opt), case.at(4).truthy(), "{}", case.to_json());
        check(&mtv.toArray(), case.at(5), &case);
    }
}

#[test]
fn shapes() {
    for case in fixture("shapes") {
        let mut shape = create(case.at(0).as_str().unwrap()).unwrap();
        for (key, value) in case.at(1).as_object().unwrap().iter() {
            assert!(shape.set(key, value));
        }
        let mut path = PathProxy::new();
        shape.buildPath(&mut path, &Default::default());
        check(&path.data, case.at(2), &case);
    }
}
