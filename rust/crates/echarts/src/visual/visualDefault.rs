// Ported from echarts/src/visual/visualDefault.ts — keep in sync with upstream

//! Visual mapping.

use jsvalue::Value;

/// upstream: `visualDefault.get`
pub fn get(visualType: &str, key: &str, isCategory: bool) -> Value {
    let value = defaultOption(visualType, key);

    if isCategory {
        match value.as_array() {
            Some(items) => items.last().cloned().unwrap_or_default(),
            None => value,
        }
    } else {
        value
    }
}

fn defaultOption(visualType: &str, key: &str) -> Value {
    let active = key == "active";
    let pair = |a: f64, b: f64| Value::from(vec![Value::Num(a), Value::Num(b)]);
    match visualType {
        "color" => {
            if active {
                vec![Value::from("#006edd"), Value::from("#e0ffff")].into()
            } else {
                vec![Value::from("rgba(0,0,0,0)")].into()
            }
        }
        "colorHue" => {
            if active {
                pair(0.0, 360.0)
            } else {
                pair(0.0, 0.0)
            }
        }
        "colorSaturation" => {
            if active {
                pair(0.3, 1.0)
            } else {
                pair(0.0, 0.0)
            }
        }
        "colorLightness" => {
            if active {
                pair(0.9, 0.5)
            } else {
                pair(0.0, 0.0)
            }
        }
        "colorAlpha" | "opacity" => {
            if active {
                pair(0.3, 1.0)
            } else {
                pair(0.0, 0.0)
            }
        }
        "symbol" => {
            if active {
                vec![Value::from("circle"), Value::from("roundRect"), Value::from("diamond")].into()
            } else {
                vec![Value::from("none")].into()
            }
        }
        "symbolSize" => {
            if active {
                pair(10.0, 50.0)
            } else {
                pair(0.0, 0.0)
            }
        }
        _ => Value::Undefined,
    }
}
