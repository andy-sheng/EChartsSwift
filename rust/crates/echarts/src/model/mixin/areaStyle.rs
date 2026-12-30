// Ported from echarts/src/model/mixin/areaStyle.ts — keep in sync with upstream

use jsvalue::Object;

use super::{makeStyleMapper, StyleKeyMap};
use crate::model::Model;

pub const AREA_STYLE_KEY_MAP: StyleKeyMap = &[
    ("fill", "color"),
    ("shadowBlur", "shadowBlur"),
    ("shadowOffsetX", "shadowOffsetX"),
    ("shadowOffsetY", "shadowOffsetY"),
    ("opacity", "opacity"),
    ("shadowColor", "shadowColor"),
    // Option decal is in `DecalObject` but style.decal is in `PatternObject`.
    // So do not transfer decal directly.
];

impl Model {
    pub fn getAreaStyle(&self, excludes: &[&str], includes: Option<&[&str]>) -> Object {
        makeStyleMapper(AREA_STYLE_KEY_MAP, self, excludes, includes, false)
    }
}
