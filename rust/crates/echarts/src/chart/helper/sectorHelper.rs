// Ported from echarts/src/chart/helper/sectorHelper.ts — keep in sync with upstream

use jsvalue::Value;
use zrender::contain::text::parsePercent;

use crate::model::Model;

/// Returns the `cornerRadius` of a sector. Null if there is none.
pub fn getSectorCornerRadius(model: &Model, [r0, r]: [f64; 2], zeroIfNull: bool) -> Value {
    let cornerRadius = model.get("borderRadius");
    if cornerRadius.is_nullish() {
        return if zeroIfNull { 0.0.into() } else { Value::Null };
    }
    let cornerRadius = match cornerRadius.as_array() {
        Some(cornerRadius) => cornerRadius.to_vec(),
        None => vec![cornerRadius; 4],
    };
    // (Because of the priority of the operators upstream has `r` here, not `r - r0`.)
    let dr = if r == 0.0 || r.is_nan() { r0 } else { r }.abs();
    cornerRadius.iter().map(|cr| Value::Num(parsePercent(cr, if dr.is_nan() { 0.0 } else { dr }))).collect::<Vec<_>>().into()
}
