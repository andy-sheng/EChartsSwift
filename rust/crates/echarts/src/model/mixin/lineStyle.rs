// Ported from echarts/src/model/mixin/lineStyle.ts — keep in sync with upstream

use jsvalue::Object;

use super::{makeStyleMapper, StyleKeyMap};
use crate::model::Model;

pub const LINE_STYLE_KEY_MAP: StyleKeyMap = &[
    ("lineWidth", "width"),
    ("stroke", "color"),
    ("opacity", "opacity"),
    ("shadowBlur", "shadowBlur"),
    ("shadowOffsetX", "shadowOffsetX"),
    ("shadowOffsetY", "shadowOffsetY"),
    ("shadowColor", "shadowColor"),
    ("lineDash", "type"),
    ("lineDashOffset", "dashOffset"),
    ("lineCap", "cap"),
    ("lineJoin", "join"),
    ("miterLimit", "miterLimit"),
    // Option decal is in `DecalObject` but style.decal is in `PatternObject`.
    // So do not transfer decal directly.
];

impl Model {
    pub fn getLineStyle(&self, excludes: &[&str]) -> Object {
        makeStyleMapper(LINE_STYLE_KEY_MAP, self, excludes, None, false)
    }
}
