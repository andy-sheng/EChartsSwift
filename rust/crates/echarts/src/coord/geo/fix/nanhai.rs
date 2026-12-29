// Ported from echarts/src/coord/geo/fix/nanhai.ts — keep in sync with upstream
//! Fix for 南海诸岛

use jsvalue::Value;

use crate::coord::geo::region::{GeoJSONGeometry, GeoJSONPolygonGeometry};
use crate::coord::geo::Region;

const geoCoord: [f64; 2] = [126.0, 25.0];
const nanhaiName: &str = "南海诸岛";

const points: [&[[f64; 2]]; 12] = [
    &[
        [0.0, 3.5], [7.0, 11.2], [15.0, 11.9], [30.0, 7.0], [42.0, 0.7], [52.0, 0.7],
        [56.0, 7.7], [59.0, 0.7], [64.0, 0.7], [64.0, 0.0], [5.0, 0.0], [0.0, 3.5],
    ],
    &[[13.0, 16.1], [19.0, 14.7], [16.0, 21.7], [11.0, 23.1], [13.0, 16.1]],
    &[[12.0, 32.2], [14.0, 38.5], [15.0, 38.5], [13.0, 32.2], [12.0, 32.2]],
    &[[16.0, 47.6], [12.0, 53.2], [13.0, 53.2], [18.0, 47.6], [16.0, 47.6]],
    &[[6.0, 64.4], [8.0, 70.0], [9.0, 70.0], [8.0, 64.4], [6.0, 64.4]],
    &[[23.0, 82.6], [29.0, 79.8], [30.0, 79.8], [25.0, 82.6], [23.0, 82.6]],
    &[[37.0, 70.7], [43.0, 62.3], [44.0, 62.3], [39.0, 70.7], [37.0, 70.7]],
    &[[48.0, 51.1], [51.0, 45.5], [53.0, 45.5], [50.0, 51.1], [48.0, 51.1]],
    &[[51.0, 35.0], [51.0, 28.7], [53.0, 28.7], [53.0, 35.0], [51.0, 35.0]],
    &[[52.0, 22.4], [55.0, 17.5], [56.0, 17.5], [53.0, 22.4], [52.0, 22.4]],
    &[[58.0, 12.6], [62.0, 7.0], [63.0, 7.0], [60.0, 12.6], [58.0, 12.6]],
    &[
        [0.0, 3.5], [0.0, 93.1], [64.0, 93.1], [64.0, 0.0], [63.0, 0.0], [63.0, 92.4],
        [1.0, 92.4], [1.0, 3.5], [0.0, 3.5],
    ],
];

pub fn fixNanhai(mapType: &str, regions: &mut Vec<Region>) {
    if mapType == "china" {
        // Already exists.
        if regions.iter().any(|region| region.name == nanhaiName) {
            return;
        }

        let polygon = |exterior: &&[[f64; 2]]| {
            let toCoord = |[x, y]: &[f64; 2]| [x / 10.5 + geoCoord[0], y / (-10.5 / 0.75) + geoCoord[1]];
            let exterior = exterior.iter().map(toCoord).collect();
            GeoJSONGeometry::Polygon(GeoJSONPolygonGeometry { exterior, interiors: Vec::new() })
        };
        let geometries = points.iter().map(polygon).collect();
        regions.push(Region::geoJSON(nanhaiName.into(), geometries, Some(geoCoord), Value::Undefined));
    }
}
