// Ported from echarts/src/model/mixin/itemStyle.ts — keep in sync with upstream

use jsvalue::Object;

use super::{makeStyleMapper, StyleKeyMap};
use crate::model::Model;

pub const ITEM_STYLE_KEY_MAP: StyleKeyMap = &[
    ("fill", "color"),
    ("stroke", "borderColor"),
    ("lineWidth", "borderWidth"),
    ("opacity", "opacity"),
    ("shadowBlur", "shadowBlur"),
    ("shadowOffsetX", "shadowOffsetX"),
    ("shadowOffsetY", "shadowOffsetY"),
    ("shadowColor", "shadowColor"),
    ("lineDash", "borderType"),
    ("lineDashOffset", "borderDashOffset"),
    ("lineCap", "borderCap"),
    ("lineJoin", "borderJoin"),
    ("miterLimit", "borderMiterLimit"),
    // Option decal is in `DecalObject` but style.decal is in `PatternObject`.
    // So do not transfer decal directly.
];

impl Model {
    pub fn getItemStyle(&self, excludes: &[&str], includes: Option<&[&str]>) -> Object {
        makeStyleMapper(ITEM_STYLE_KEY_MAP, self, excludes, includes, false)
    }
}
