// Ported from echarts/src/coord/geo/fix/diaoyuIsland.ts — keep in sync with upstream

use crate::coord::geo::region::{GeoJSONGeometry, GeoJSONPolygonGeometry};
use crate::coord::geo::Region;

// Fix for 钓鱼岛

// let Region = require('../Region');
// let zrUtil = require('zrender/src/core/util');

// let geoCoord = [126, 25];

#[allow(clippy::excessive_precision)]
const points: [[[f64; 2]; 5]; 1] = [[
    [123.45165252685547, 25.73527164402261],
    [123.49731445312499, 25.73527164402261],
    [123.49731445312499, 25.750734064600884],
    [123.45165252685547, 25.750734064600884],
    [123.45165252685547, 25.73527164402261],
]];

pub fn fixDiaoyuIsland(mapType: &str, region: &mut Region) {
    if mapType == "china" && region.name == "台湾" {
        if let Some(geometries) = region.geometries_mut() {
            let exterior = points[0].to_vec();
            geometries.push(GeoJSONGeometry::Polygon(GeoJSONPolygonGeometry { exterior, interiors: Vec::new() }));
        }
    }
}
