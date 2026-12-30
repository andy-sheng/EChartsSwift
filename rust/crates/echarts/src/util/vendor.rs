// Ported from echarts/src/util/vendor.ts — keep in sync with upstream

/// The value of a number in a `Float32Array`. Numbers are kept as `f64` here, but some layouts of upstream are
/// rounded, because it stores them in such an array.
pub fn float32(value: f64) -> f64 {
    value as f32 as f64
}
