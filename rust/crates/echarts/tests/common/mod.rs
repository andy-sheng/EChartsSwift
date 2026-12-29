//! Shared by the tests that compare with the real ECharts.
#![allow(dead_code)]

pub mod natives;

use jsvalue::{num_to_string, parse, Value};

pub fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    parse(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap()
}

/// Whether two values are the same, with a small tolerance for numbers.
pub fn same(actual: &Value, expected: &Value, tolerance: f64) -> bool {
    match (actual, expected) {
        (Value::Num(a), Value::Num(b)) => (a - b).abs() <= tolerance * a.abs().max(b.abs()).max(1e-300),
        // The fixture has a string for a number that JSON does not have.
        (Value::Num(a), Value::Str(b)) => num_to_string(*a) == **b,
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(&**b).all(|(a, b)| same(a, b, tolerance))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|other| same(v, other, tolerance)))
        }
        _ => actual.is_nullish() && expected.is_nullish() || actual == expected,
    }
}
