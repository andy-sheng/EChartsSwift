// Ported from echarts/src/coord/geo/fix/textCoord.ts — keep in sync with upstream

use crate::coord::geo::Region;

const coordsOffsetMap: [(&str, [f64; 2]); 5] = [
    ("南海诸岛", [32.0, 80.0]),
    // 全国
    ("广东", [0.0, -10.0]),
    ("香港", [10.0, 5.0]),
    ("澳门", [-10.0, 10.0]),
    // '北京': [-10, 0],
    ("天津", [5.0, 5.0]),
];

pub fn fixTextCoords(mapType: &str, region: &Region) {
    if mapType == "china" {
        if let Some((_, coordFix)) = coordsOffsetMap.iter().find(|(name, _)| region.name == *name) {
            let mut cp = region.getCenter();
            cp[0] += coordFix[0] / 10.5;
            cp[1] += -coordFix[1] / (10.5 / 0.75);
            region.setCenter(cp);
        }
    }
}
