//! Maps come from files of users. Upstream throws for many of the broken ones, so there is nothing to compare with: here a
//! chart has to live with every map.
#![allow(non_snake_case)]

use echarts::core::{init, registerMap, EChartsInitOpts, SetOptionOpts};
use jsvalue::{parse, Value};
use zrender::storage::Storage;
use zrender::PainterBase;

const GEO_JSON: &str = r#"{"type": "FeatureCollection", "features": [
    {"properties": {"name": "a", "cp": [1, 2]}, "geometry": {"type": "Polygon",
        "coordinates": [[[0, 0], [1, 0], [1, 1], [0, 0]], [[0.2, 0.2], [0.4, 0.2], [0.4, 0.4]]]}},
    {"properties": {"name": "b"}, "geometry": {"type": "MultiPolygon", "coordinates": [[[[2, 2], [3, 2], [3, 3]]], []]}},
    {"properties": {"name": "c"}, "geometry": {"type": "LineString", "coordinates": [[0, 0], [4, 4]]}},
    {"properties": {"name": "d"}, "geometry": {"type": "MultiLineString", "coordinates": [[[0, 0], [4, 4]], []]}}
]}"#;

const COMPRESSED: &str = r#"{"UTF8Encoding": true, "features": [
    {"properties": {"name": "a"}, "geometry": {"type": "Polygon", "coordinates": ["@@@BBB"], "encodeOffsets": [[100, 200]]}}
]}"#;

const SVG: &str = "<svg viewBox='0 0 10 10'><g name='a'><rect width='5' height='5'/><path d='M0 0 L3 3Z' name='b'/></g>\
    <text name='c' x='3'>t</text></svg>";

const OPTIONS: [&str; 3] = [
    r#"{"geo": {"map": "m", "label": {"show": true}}, "series": [
        {"type": "map", "map": "m", "data": [{"name": "a", "value": 1}, 3, null]},
        {"type": "scatter", "coordinateSystem": "geo", "data": [[1, 2], null, "a"]}
    ]}"#,
    r#"{"geo": {"map": "m", "zoom": 0, "center": ["x", null], "regions": [null, 3, {"name": "a"}]}}"#,
    r#"{"geo": {"map": "m", "layoutCenter": [], "layoutSize": "x", "boundingCoords": [[1]], "zoom": 3}}"#,
];

struct Painter;

impl PainterBase for Painter {
    fn resize(&self, _: f64, _: f64, _: f64) {}
    fn refresh(&self, storage: &Storage, _: bool, _: bool) {
        for el in storage.getDisplayList(true, false).iter().filter(|el| el.asPath().is_some()) {
            el.getUpdatedPathProxy();
        }
    }
    fn clear(&self) {}
    fn getWidth(&self) -> f64 {
        300.0
    }
    fn getHeight(&self) -> f64 {
        200.0
    }
    fn setBackgroundColor(&self, _: &Value) {}
}

fn show(map: &Value) {
    registerMap("m", map, &Value::Undefined);
    let chart = init(Box::new(Painter), &Value::Null, EChartsInitOpts::default());
    for option in OPTIONS {
        chart.setOption(parse(option).unwrap(), SetOptionOpts::default());
        chart.getZr().flush();
    }
    chart.dispose();
}

/// Calls `show` with copies of a value in which one of its values is another one.
fn replaceEach(value: &Value, others: &[Value], show: &mut dyn FnMut(Value)) {
    others.iter().for_each(|other| show(other.clone()));
    if let Some(list) = value.as_array() {
        for (i, item) in list.iter().enumerate() {
            replaceEach(item, others, &mut |item| {
                let mut list = list.to_vec();
                list[i] = item;
                show(list.into());
            });
        }
    } else if let Some(object) = value.as_object() {
        for key in object.keys() {
            replaceEach(object.at(key), others, &mut |item| {
                let mut object = object.clone();
                object.set(key.clone(), item);
                show(object.into());
            });
        }
    }
}

#[test]
fn aBrokenGeoJSONDoesNotEndTheChart() {
    let others = ["null", "0", "\"x\"", "[]", "{}", "[[]]", "[null]", "1e308"].map(|json| parse(json).unwrap());
    for source in [GEO_JSON, COMPRESSED] {
        replaceEach(&parse(source).unwrap(), &others, &mut |map| show(&map));
    }
}

#[test]
fn aBrokenSVGDoesNotEndTheChart() {
    for end in 0..=SVG.len() {
        show(&jsvalue::obj! { svg: SVG[..end].to_string() }.into());
    }
    for json in ["null", "0", "[]", "{}"] {
        show(&jsvalue::obj! { svg: parse(json).unwrap() }.into());
    }
}
