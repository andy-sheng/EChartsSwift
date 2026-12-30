// Ported from echarts/src/util/format.ts — keep in sync with upstream

// (`windowOpen` is `platform::openLink`.)

use super::number::{isNumeric, numericToNumber, parseDate};
use super::time;
use jsvalue::{obj, Object, Str, Value};

pub use zrender::graphic::normalizeCssArray;

/// Add a comma each three digit.
pub fn addCommas(x: &Value) -> String {
    if !isNumeric(x) {
        return x.as_str().unwrap_or("-").to_string();
    }
    let x = x.to_js_string();
    let (whole, fraction) = x.split_once('.').map_or((&*x, None), |(whole, fraction)| (whole, Some(fraction)));
    // Only digits are grouped, not a sign.
    let digits = whole.bytes().rev().take_while(u8::is_ascii_digit).count();
    let start = whole.len() - digits;
    let mut result = String::with_capacity(x.len() + digits / 3);
    for (i, c) in whole.char_indices() {
        if i > start && (whole.len() - i) % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    if let Some(fraction) = fraction {
        result.push('.');
        // `split('.')[1]`
        result.push_str(fraction.split('.').next().unwrap_or(""));
    }
    result
}

pub fn toCamelCase(str: &str, upperCaseFirst: bool) -> String {
    let mut result = String::with_capacity(str.len());
    let lower = str.to_lowercase();
    let mut chars = lower.chars();
    while let Some(c) = chars.next() {
        match chars.as_str().chars().next() {
            Some(next) if c == '-' => {
                chars.next();
                result.extend(next.to_uppercase());
            }
            _ => result.push(c),
        }
    }
    if upperCaseFirst { capitalFirst(&result) } else { result }
}

/// upstream: zrender/src/core/dom.ts
pub fn encodeHTML(source: &str) -> String {
    let mut result = String::with_capacity(source.len());
    for c in source.chars() {
        match c {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            '\'' => result.push_str("&#39;"),
            _ => result.push(c),
        }
    }
    result
}

/// Make value user readable for tooltip and label.
/// "User readable":
///     Try to not print programmer-specific text like NaN, Infinity, null, undefined.
///     Avoid to display an empty string, which users can not recognize there is
///     a value and it might look like a bug.
pub fn makeValueReadable(value: &Value, valueType: &str, useUTC: bool) -> String {
    const USER_READABLE_DEFUALT_TIME_PATTERN: &str = "{yyyy}-{MM}-{dd} {HH}:{mm}:{ss}";

    let stringToUserReadable = |str: &str| if str.trim().is_empty() { "-".into() } else { str.to_string() };

    if valueType == "time" {
        let date = parseDate(value);
        if !date.0.is_nan() {
            return time::format(date, USER_READABLE_DEFUALT_TIME_PATTERN, useUTC, None);
        }
        // In other cases, continue to try to display the value in the following code.
    }

    if valueType == "ordinal" {
        return match value {
            Value::Str(s) => stringToUserReadable(s),
            Value::Num(n) if n.is_finite() => value.to_js_string(),
            _ => "-".into(),
        };
    }
    // By default.
    let numericResult = numericToNumber(value);
    if numericResult.is_finite() {
        return addCommas(&numericResult.into());
    }
    match value {
        Value::Str(s) => stringToUserReadable(s),
        Value::Bool(_) => value.to_js_string(),
        _ => "-".into(),
    }
}

const TPL_VAR_ALIAS: [&str; 7] = ["a", "b", "c", "d", "e", "f", "g"];

/// Template formatter
///
/// Each of `paramsList` has `$vars`: the names of the members for `{a}`, `{b}`, `{c}` and so on.
pub fn formatTpl(tpl: &str, paramsList: &[Object], encode: bool) -> String {
    let Some(first) = paramsList.first() else { return String::new() };
    let mut tpl = tpl.to_string();

    let vars = first.at("$vars").as_array().unwrap_or(&[]);
    for (alias, _) in TPL_VAR_ALIAS.iter().zip(vars) {
        tpl = tpl.replacen(&format!("{{{alias}}}"), &format!("{{{alias}0}}"), 1);
    }
    for (seriesIdx, params) in paramsList.iter().enumerate() {
        for (alias, var) in TPL_VAR_ALIAS.iter().zip(vars) {
            let val = toText(params.at(var.as_str().unwrap_or("")), encode);
            tpl = tpl.replacen(&format!("{{{alias}{seriesIdx}}}"), &val, 1);
        }
    }

    tpl
}

/// simple Template formatter
pub fn formatTplSimple(tpl: &str, param: &Object, encode: bool) -> String {
    param.iter().fold(tpl.to_string(), |tpl, (key, value)| {
        tpl.replacen(&format!("{{{key}}}"), &toText(value, encode), 1)
    })
}

fn toText(value: &Value, encode: bool) -> String {
    match encode {
        true if value.is_nullish() => String::new(),
        true => encodeHTML(&value.to_js_string()),
        false => value.to_js_string(),
    }
}

/// upstream: `GetTooltipMarkerOpt`
#[derive(Default)]
pub struct TooltipMarkerOpt<'a> {
    // Only support color string
    pub color: &'a str,
    pub extraCssText: &'a str,
    /// Whether the type is `subItem`. By default: 'item'
    pub subItem: bool,
    /// Whether the render mode is `richText`. By default: 'html'
    pub richText: bool,
    // id name for marker. If only one marker is in a rich text, this can be omitted.
    // By default: 'markerX'
    pub markerId: Option<&'a str>,
}

/// A HTML text, or `{renderMode, content, style}` for a rich text
pub fn getTooltipMarker(opt: &TooltipMarkerOpt) -> Value {
    let color = opt.color;
    if color.is_empty() {
        return "".into();
    }

    if !opt.richText {
        let style = if opt.subItem {
            "vertical-align:middle;margin-right:8px;margin-left:3px;border-radius:4px;width:4px;height:4px;"
        } else {
            "margin-right:4px;border-radius:10px;width:10px;height:10px;"
        };
        // Only support string
        let (color, extraCssText) = (encodeHTML(color), opt.extraCssText);
        return format!("<span style=\"display:inline-block;{style}background-color:{color};{extraCssText}\"></span>").into();
    }
    // Should better not to auto generate style name by auto-increment number here.
    // Because this util is usually called in tooltip formatter, which is probably
    // called repeatedly when mouse move and the auto-increment number increases fast.
    // Users can make their own style name by theirselves, make it unique and readable.
    let markerId = opt.markerId.unwrap_or("markerX");
    let size = if opt.subItem { 4 } else { 10 };
    obj! {
        renderMode: "richText",
        content: format!("{{{markerId}|}}  "),
        style: obj! { width: size, height: size, borderRadius: size / 2, backgroundColor: Value::str(color) }
    }
    .into()
}

/// ISO Date format, deprecated: use `time::format`
///
/// Each part is replaced once. The one of a single letter also finds a letter of `tpl` that is not a part.
pub fn formatTime(tpl: &str, value: &Value, isUTC: bool) -> String {
    let tpl = match tpl {
        "week" | "month" | "quarter" | "half-year" | "year" => "MM-dd\nyyyy",
        _ => tpl,
    };

    let [y, M, d, h, m, s, S] = parseDate(value).fields(isUTC);
    let M = M + 1.0;
    let text = |n: f64| Value::Num(n).to_js_string();

    [
        ("MM", time::pad(M, 2)),
        ("M", text(M)),
        ("yyyy", text(y)),
        ("yy", time::pad(y % 100.0, 2)),
        ("dd", time::pad(d, 2)),
        ("d", text(d)),
        ("hh", time::pad(h, 2)),
        ("h", text(h)),
        ("mm", time::pad(m, 2)),
        ("m", text(m)),
        ("ss", time::pad(s, 2)),
        ("s", text(s)),
        ("SSS", time::pad(S, 3)),
    ]
    .iter()
    .fold(tpl.to_string(), |tpl, (part, value)| tpl.replacen(part, value, 1))
}

/// Capital first
pub fn capitalFirst(str: &str) -> String {
    let mut chars = str.chars();
    chars.next().map_or(String::new(), |first| first.to_uppercase().chain(chars).collect())
}

pub fn convertToColorString(color: &Value, defaultColor: Option<&Str>) -> Str {
    let default = || defaultColor.filter(|c| !c.is_empty()).cloned().unwrap_or("transparent".into());
    match color {
        Value::Str(color) => color.clone(),
        _ => match color.get("colorStops").at(0).get("color") {
            Value::Str(color) if !color.is_empty() => color.clone(),
            _ => default(),
        },
    }
}
