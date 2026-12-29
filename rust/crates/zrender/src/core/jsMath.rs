//! `Math` of JavaScript where it differs from `f64`. Hand-written, not a translation.

/// `Math.min`: NaN if one of them is NaN. `f64::min` ignores it.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

/// `Math.max`: NaN if one of them is NaN.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// `Math.round`: halves go up, also for negative numbers.
pub fn round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `Math.pow`: a power of ten with an integer is exact.
pub fn pow(base: f64, exponent: f64) -> f64 {
    if base == 10.0 && exponent.fract() == 0.0 && exponent.abs() < 400.0 {
        // Not `powi`, which multiplies and is off by the last bit for some.
        return format!("1e{exponent}").parse().unwrap_or(f64::NAN);
    }
    base.powf(exponent)
}

/// The order of two numbers for a sort. NaN comes last, and not at a random place as in JavaScript.
pub fn compare(a: f64, b: f64) -> std::cmp::Ordering {
    if a == b { std::cmp::Ordering::Equal } else { a.total_cmp(&b) }
}
