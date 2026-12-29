// Ported from echarts/src/coord/geo/parseGeoJson.ts — keep in sync with upstream
//! Parse and decode geo json

use jsvalue::{Str, Value};

use super::region::{GeoJSONGeometry, GeoJSONLineStringGeometry, GeoJSONPolygonGeometry, Points};
use super::Region;

/// Decodes the compressed encoding in place.
fn decode(json: &mut Value) {
    if !json.get("UTF8Encoding").truthy() {
        return;
    }
    let encodeScale = json.get("UTF8Scale").clone().or(1024.0).to_number();

    let Some(json) = json.object_mut() else { return };
    for feature in json.get_mut("features").and_then(Value::array_mut).into_iter().flatten() {
        let Some(geometry) = feature.object_mut().and_then(|feature| feature.get_mut("geometry")?.object_mut()) else {
            continue;
        };
        let encodeOffsets = geometry.at("encodeOffsets").clone();

        // Geometry may be appeded manually in the script after json loaded.
        // In this case this geometry is usually not encoded.
        if !encodeOffsets.truthy() {
            continue;
        }

        let type_ = geometry.at("type").clone();
        let Some(coordinates) = geometry.get_mut("coordinates") else { continue };
        match type_.as_str() {
            Some("LineString") => *coordinates = decodeRing(coordinates, &encodeOffsets, encodeScale),
            Some("Polygon" | "MultiLineString") => decodeRings(coordinates, &encodeOffsets, encodeScale),
            Some("MultiPolygon") => {
                for (idx, rings) in coordinates.array_mut().into_iter().flatten().enumerate() {
                    decodeRings(rings, encodeOffsets.at(idx), encodeScale);
                }
            }
            _ => {}
        }
    }
    // Has been decoded
    json.set("UTF8Encoding", false);
}

fn decodeRings(rings: &mut Value, encodeOffsets: &Value, encodeScale: f64) {
    for (c, ring) in rings.array_mut().into_iter().flatten().enumerate() {
        *ring = decodeRing(ring, encodeOffsets.at(c), encodeScale);
    }
}

fn decodeRing(coordinate: &Value, encodeOffsets: &Value, encodeScale: f64) -> Value {
    let units: Vec<u16> = coordinate.as_str().unwrap_or_default().encode_utf16().collect();
    let mut prevX = encodeOffsets.at(0).to_number();
    let mut prevY = encodeOffsets.at(1).to_number();

    let decodeUnit = |unit: Option<&u16>| {
        // (`NaN` is 0 for the operators.)
        let value = unit.map_or(0, |unit| i32::from(*unit) - 64);
        // ZigZag decoding
        f64::from((value >> 1) ^ (-(value & 1)))
    };
    let decodePoint = |pair: &[u16]| {
        // Delta deocding
        let x = decodeUnit(pair.first()) + prevX;
        let y = decodeUnit(pair.get(1)) + prevY;

        prevX = x;
        prevY = y;
        // Dequantize
        Value::from(vec![Value::Num(x / encodeScale), Value::Num(y / encodeScale)])
    };
    units.chunks(2).map(decodePoint).collect::<Vec<Value>>().into()
}

fn toPoints(ring: &Value) -> Points {
    ring.as_array().unwrap_or(&[]).iter().map(|point| [point.at(0).to_number(), point.at(1).to_number()]).collect()
}

fn toRings(rings: &[Value]) -> Vec<Points> {
    rings.iter().map(toPoints).collect()
}

/// `geoJson` is decoded in place if it is compressed.
pub fn parseGeoJSON(geoJson: &mut Value, nameProperty: &str) -> Vec<Region> {
    decode(geoJson);

    let features = geoJson.get("features").as_array().unwrap_or(&[]).iter();
    features
        .filter(|featureObj| {
            // Output of mapshaper may have geometry null
            // (Upstream fails for a geometry without coordinates, like a `GeometryCollection`.)
            featureObj.get("properties").truthy()
                && featureObj.get("geometry").get("coordinates").as_array().is_some_and(|coords| !coords.is_empty())
        })
        .map(|featureObj| {
            let properties = featureObj.get("properties");
            let geo = featureObj.get("geometry");
            let coordinates = geo.get("coordinates").as_array().unwrap_or(&[]);

            // According to the GeoJSON specification.
            // First must be exterior, and the rest are all interior(holes).
            let polygon = |coordinates: &[Value]| {
                let (exterior, interiors) = coordinates.split_first()?;
                let (exterior, interiors) = (toPoints(exterior), toRings(interiors));
                Some(GeoJSONGeometry::Polygon(GeoJSONPolygonGeometry { exterior, interiors }))
            };
            let lineString = |points: Vec<Points>| GeoJSONGeometry::LineString(GeoJSONLineStringGeometry { points });
            let geometries = match geo.get("type").as_str() {
                Some("Polygon") => polygon(coordinates).into_iter().collect(),
                Some("MultiPolygon") => coordinates.iter().filter_map(|item| polygon(item.as_array()?)).collect(),
                Some("LineString") => vec![lineString(vec![toPoints(geo.get("coordinates"))])],
                Some("MultiLineString") => vec![lineString(toRings(coordinates))],
                _ => Vec::new(),
            };

            let name = properties.get(if nameProperty.is_empty() { "name" } else { nameProperty });
            let name = if name.is_nullish() { Str::default() } else { Str::new(&name.to_js_string()) };
            let cp = properties.get("cp");
            let cp = cp.truthy().then(|| [cp.at(0).to_number(), cp.at(1).to_number()]);
            Region::geoJSON(name, geometries, cp, properties.clone())
        })
        .collect()
}
