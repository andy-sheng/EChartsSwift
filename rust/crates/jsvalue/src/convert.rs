use crate::Value;

/// `n + ''`
pub fn num_to_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if n == 0.0 {
        return "0".into();
    }
    // The shortest digits that give the same number again, like JavaScript: "1.234e-7".
    let text = format!("{:e}", n.abs());
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let count = digits.len() as i32;
    // The place of the decimal point, counted from the first digit.
    let point = exponent.parse::<i32>().unwrap_or(0) + 1;
    let sign = if n < 0.0 { "-" } else { "" };
    if count <= point && point <= 21 {
        format!("{sign}{digits}{}", "0".repeat((point - count) as usize))
    } else if 0 < point && point <= 21 {
        let (whole, fraction) = digits.split_at(point as usize);
        format!("{sign}{whole}.{fraction}")
    } else if -6 < point && point <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat(-point as usize))
    } else {
        let (first, rest) = digits.split_at(1);
        let dot = if rest.is_empty() { "" } else { "." };
        format!("{sign}{first}{dot}{rest}e{}{}", if point > 0 { "+" } else { "-" }, (point - 1).abs())
    }
}

/// `+text`
pub fn str_to_number(text: &str) -> f64 {
    let text = text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if text.is_empty() {
        return 0.0;
    }
    let bytes = text.as_bytes();
    if bytes.len() > 2 && bytes[0] == b'0' {
        let radix = match bytes[1] | 0x20 {
            b'x' => 16,
            b'o' => 8,
            b'b' => 2,
            _ => 0,
        };
        if radix != 0 {
            return text[2..].chars().try_fold(0.0, |sum, c| Some(sum * radix as f64 + c.to_digit(radix)? as f64))
                .unwrap_or(f64::NAN);
        }
    }
    match text {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    // `parse` also takes "inf" and "nan".
    if bytes.iter().any(|b| !matches!(b, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E')) {
        return f64::NAN;
    }
    text.parse().unwrap_or(f64::NAN)
}

/// `parseFloat(text)`: the number at the beginning of the text
pub fn parse_float(text: &str) -> f64 {
    let text = text.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if unsigned.starts_with("Infinity") {
        return if text.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let whole = digits(unsigned);
    let mut end = whole;
    let mut fraction = 0;
    if unsigned[end..].starts_with('.') {
        fraction = digits(&unsigned[end + 1..]);
        end += 1 + fraction;
    }
    if whole + fraction == 0 {
        return f64::NAN;
    }
    let mut number = &text[..text.len() - unsigned.len() + end];
    if unsigned[end..].starts_with(['e', 'E']) {
        let exponent = &unsigned[end + 1..];
        let sign = exponent.starts_with(['+', '-']) as usize;
        let count = digits(&exponent[sign..]);
        if count > 0 {
            number = &text[..text.len() - unsigned.len() + end + 1 + sign + count];
        }
    }
    number.parse().unwrap_or(f64::NAN)
}

/// `x.toFixed(precision)`
pub fn to_fixed(x: f64, precision: usize) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return num_to_string(x);
    }
    let abs = x.abs();
    let mut text = format!("{abs:.precision$}");
    // Rust rounds a tie to even, JavaScript up. There is one only if the number has exactly one digit more.
    let scaled = abs * 2f64.powi(precision as i32 + 1);
    if scaled.fract() == 0.0 && scaled < 9e15 {
        let exact = format!("{:.1$}", abs, precision + 1);
        if let Some(down) = exact.strip_suffix('5') {
            text = increment(down.strip_suffix('.').unwrap_or(down));
        }
    }
    if x < 0.0 { format!("-{text}") } else { text }
}

/// Adds one to the last digit of a decimal number.
fn increment(number: &str) -> String {
    let mut digits: Vec<u8> = number.bytes().collect();
    for digit in digits.iter_mut().rev() {
        match digit {
            b'9' => *digit = b'0',
            b'0'..=b'8' => {
                *digit += 1;
                return digits.iter().map(|b| *b as char).collect();
            }
            _ => {}
        }
    }
    format!("1{}", digits.iter().map(|b| *b as char).collect::<String>())
}

impl Value {
    /// `+value`
    pub fn to_number(&self) -> f64 {
        match self {
            Value::Undefined | Value::Object(_) | Value::Func(_) | Value::Native(_) => f64::NAN,
            Value::Null => 0.0,
            Value::Bool(b) => *b as i32 as f64,
            Value::Num(n) => *n,
            Value::Str(s) => str_to_number(s),
            Value::Array(_) => str_to_number(&self.to_js_string()),
        }
    }

    /// `value + ''`
    pub fn to_js_string(&self) -> String {
        match self {
            Value::Undefined => "undefined".into(),
            Value::Null => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::Num(n) => num_to_string(*n),
            Value::Str(s) => s.to_string(),
            Value::Array(a) => {
                let parts: Vec<String> =
                    a.iter().map(|v| if v.is_nullish() { String::new() } else { v.to_js_string() }).collect();
                parts.join(",")
            }
            Value::Object(_) => "[object Object]".into(),
            Value::Func(_) => "function".into(),
            Value::Native(_) => "[object Object]".into(),
        }
    }
}
