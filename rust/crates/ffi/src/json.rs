//! Between the trees of the core and the JSON of the border. Hand-written, not a translation.

use std::rc::Rc;

use jsvalue::{Object, Value};

use crate::platform::call_host;

/// A value as the host gets it: JSON-only. Native values that are plain numbers — the typed arrays of
/// data — become arrays; every other `Native` and every `Func` becomes `Undefined`, which `to_json`
/// leaves out of objects and writes as `null` in arrays, as `JSON.stringify` does.
pub fn presentable(value: &Value) -> Value {
    match value {
        Value::Native(_) => match value.native::<Vec<f64>>() {
            Some(numbers) => Value::Array(Rc::new(numbers.iter().copied().map(Value::Num).collect())),
            None => Value::Undefined,
        },
        Value::Func(_) => Value::Undefined,
        Value::Array(items) => items.iter().map(presentable).collect::<Vec<Value>>().into(),
        Value::Object(object) => {
            let mut copy = Object::new();
            for (key, item) in object.iter() {
                match presentable(item) {
                    Value::Undefined => {}
                    item => copy.set(key.clone(), item),
                }
            }
            copy.into()
        }
        other => other.clone(),
    }
}

/// The JSON the host reads for a value, for example the params of an event.
pub fn to_host_json(value: &Value) -> String {
    presentable(value).to_json()
}

/// A function of an option cannot cross the border as JSON, so the host sends `{"$callback": id}` and
/// keeps the function under the id. This walk turns each one back into a `Func` that calls the host:
/// the arguments go over as a JSON array, the result comes back as JSON.
///
/// `getOption` returns such a function as `null`: the core does not remember the id.
///
/// Likewise the host sends the typed array of a series as `{"$typed": [1, 2, …]}`, where `null` is `NaN`.
///
/// TODO: These numbers go through JSON. A host with many of them can give the series an empty typed array and
/// append the numbers with `ech_chart_append_numbers`, which needs no JSON.
pub fn revive(value: &Value) -> Value {
    match value {
        Value::Object(object) => {
            if let Some(numbers) = object.get("$typed").and_then(Value::as_array) {
                return typed_array(numbers.iter().map(|n| n.as_f64().unwrap_or(f64::NAN)).collect());
            }
            if let Some(id) = object.get("$callback").and_then(Value::as_f64) {
                return Value::func(move |args| {
                    let args: Value = args.iter().map(presentable).collect::<Vec<Value>>().into();
                    call_host(id, &args.to_json())
                });
            }
            let mut copy = Object::new();
            for (key, item) in object.iter() {
                copy.set(key.clone(), revive(item));
            }
            copy.into()
        }
        Value::Array(items) => items.iter().map(revive).collect::<Vec<Value>>().into(),
        other => other.clone(),
    }
}

/// The typed array of an option or of `appendData`
pub fn typed_array(numbers: Vec<f64>) -> Value {
    Value::Native(Rc::new(numbers))
}
