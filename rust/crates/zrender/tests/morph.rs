//! Compares curves, polygons and divided shapes with upstream. `Oracle/dump-zrender.js` writes `fixtures/morph.json`, and
//! `fixtures/morphScenes.json` for `scenes.rs`, which compares the animations.

use jsvalue::{parse, Value};
use zrender::graphic::{shape, Path};
use zrender::tool::convertPath::{pathToBezierCurves, pathToPolygons};
use zrender::tool::dividePath::split;
use zrender::tool::path::{createFromString, createPathProxyFromString};

fn fixture(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/fixtures/morph.json", env!("CARGO_MANIFEST_DIR"));
    parse(&std::fs::read_to_string(path).unwrap()).unwrap().get(name).as_array().unwrap().to_vec()
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        // (The angle of an arc is an arc cosine, which loses half of the digits near 1.)
        (Value::Num(a), Value::Num(b)) => (a - b).abs() <= 1e-6 * a.abs().max(1.0),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(&**b).all(|(a, b)| same(a, b)),
        (Value::Num(a), Value::Str(b)) => jsvalue::num_to_string(*a) == **b,
        _ => a.is_nullish() && b.is_nullish() || a == b,
    }
}

#[track_caller]
fn check(actual: Value, expected: &Value, case: &str) {
    assert!(same(&actual, expected), "{case}\n  actual {}\nexpected {}", actual.to_json(), expected.to_json());
}

fn nested(lists: Vec<Vec<f64>>) -> Value {
    lists.into_iter().map(Value::from).collect::<Vec<_>>().into()
}

#[test]
fn curves() {
    for case in fixture("curves") {
        let string = case.at(0).as_str().unwrap();
        let path = createPathProxyFromString(string);
        check(nested(pathToBezierCurves(&path)), case.at(1), string);
        check(nested(pathToPolygons(&path, case.at(2).to_number())), case.at(3), string);
    }
}

#[test]
fn divided() {
    for case in fixture("divided") {
        let (type_, definition) = (case.at(0).as_str().unwrap(), case.at(1));
        let el = match definition.as_str() {
            Some(string) => createFromString(string),
            None => Path::fromShape(shape::create(type_).unwrap()),
        };
        if let Some(definition) = definition.as_object() {
            el.setShape(definition);
        }
        el.setStyleValue("fill", "red");
        el.setStyleValue("stroke", "blue");
        el.setPosition(50.0, 0.0);
        (el.tfMut().scaleX, el.tfMut().scaleY) = (2.0, 3.0);
        el.z.set(1.0);
        el.z2.set(2.0);
        el.zlevel.set(3.0);

        let count = case.at(2).to_number() as usize;
        let about = format!("{type_} {} {count}", definition.to_json());
        let parts = split(&el, count);
        let expected = case.at(3).as_array().unwrap();
        assert_eq!(parts.len(), expected.len(), "{about}");
        for (part, expected) in parts.iter().zip(expected) {
            check(part.type_.clone().into(), expected.at(0), &about);
            for (key, value) in expected.at(1).as_object().unwrap().iter() {
                check(part.shapeValue(key), value, &format!("{about} {key}"));
            }
            check(part.styleValue("fill"), expected.at(2), &about);
            check(part.styleValue("stroke"), expected.at(3), &about);
            let numbers = [part.z.get(), part.z2.get(), part.zlevel.get(), part.tf().x];
            check(numbers.to_vec().into(), &expected.as_array().unwrap()[4..8].to_vec().into(), &about);
            check(part.getUpdatedPathProxy().data.into(), expected.at(8), &about);
        }
    }
}
