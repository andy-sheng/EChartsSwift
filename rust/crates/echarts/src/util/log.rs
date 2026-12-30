// Ported from echarts/src/util/log.ts — keep in sync with upstream
// (`warn`, `error` and the logs for deprecated options are only used by the development build of upstream.)

use jsvalue::{num_to_string, Object, Value};
use zrender::core::platform;

const ECHARTS_PREFIX: &str = "[ECharts] ";

pub fn log(str: &str) {
    platform::log(&format!("{ECHARTS_PREFIX}{str}"));
}

/// Get console printable message for users hint.
/// Parameters are separated by ' '.
///
/// @param hintInfo anything about the current execution context to hint users.
pub fn makePrintable(hintInfo: &[Value]) -> String {
    // Fuzzy stringify for print.
    fn makePrintableIfPossible(val: &Value) -> Value {
        match val {
            Value::Undefined => "undefined".into(),
            Value::Num(n) if !n.is_finite() => num_to_string(*n).into(),
            Value::Func(_) => "function () { ... }".into(),
            Value::Array(items) => items.iter().map(makePrintableIfPossible).collect::<Vec<_>>().into(),
            Value::Object(members) => {
                Object::from_iter(members.iter().map(|(key, val)| (key.clone(), makePrintableIfPossible(val)))).into()
            }
            val => val.clone(),
        }
    }
    let print = |arg: &Value| match makePrintableIfPossible(arg) {
        // Print without quotation mark for some statement.
        Value::Str(str) => str.to_string(),
        // In most cases the info object is small, so do not line break.
        arg => arg.to_json(),
    };
    hintInfo.iter().map(print).collect::<Vec<_>>().join(" ")
}
