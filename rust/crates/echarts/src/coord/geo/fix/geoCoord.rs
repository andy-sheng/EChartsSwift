// Ported from echarts/src/coord/geo/fix/geoCoord.ts — keep in sync with upstream
//! DEPRECATED
//! Preserved for echarts-gl

use crate::coord::geo::Region;

pub fn fixGeoCoords(mapType: &str, region: &Region) {
    if mapType == "world" {
        let geoCoord = match &*region.name {
            "Russia" => [100.0, 60.0],
            "United States" | "United States of America" => [-99.0, 38.0],
            _ => return,
        };
        region.setCenter(geoCoord);
    }
}
