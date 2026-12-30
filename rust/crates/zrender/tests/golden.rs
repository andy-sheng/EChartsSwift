//! Compares with what the real ZRender has recorded in `Oracle/fixtures`. See `Oracle/README.md`.

use jsvalue::{num_to_string, parse, Value};
use zrender::core::{PathProxy, PathRebuilder};
use zrender::graphic::Path;
use zrender::graphic::shape::{self, BuildOptions, Shape};

fn fixture(name: &str) -> Value {
    oracle(&format!("fixtures/{name}"))
}

fn oracle(name: &str) -> Value {
    let path = format!("{}/../../../Oracle/{name}.json", env!("CARGO_MANIFEST_DIR"));
    parse(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap()
}

/// Writes the commands like `rebuiltD` in Oracle/dump-displaylist.js.
#[derive(Default)]
struct Recorder(Vec<String>);

impl Recorder {
    fn push(&mut self, name: &str, numbers: &[f64]) {
        let mut token = name.to_string();
        for n in numbers {
            token.push(' ');
            token.push_str(&num_to_string((n * 1e6).round() / 1e6));
        }
        self.0.push(token);
    }
}

impl PathRebuilder for Recorder {
    fn moveTo(&mut self, x: f64, y: f64) { self.push("M", &[x, y]) }
    fn lineTo(&mut self, x: f64, y: f64) { self.push("L", &[x, y]) }
    fn bezierCurveTo(&mut self, x: f64, y: f64, x2: f64, y2: f64, x3: f64, y3: f64) {
        self.push("C", &[x, y, x2, y2, x3, y3])
    }
    fn quadraticCurveTo(&mut self, x: f64, y: f64, x2: f64, y2: f64) { self.push("Q", &[x, y, x2, y2]) }
    fn arc(&mut self, cx: f64, cy: f64, r: f64, start: f64, end: f64, anticlockwise: bool) {
        self.push("ARC", &[cx, cy, r, start, end, anticlockwise as i32 as f64])
    }
    fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, rotation: f64, start: f64, end: f64, acw: bool) {
        self.push("ELL", &[cx, cy, rx, ry, rotation, start, end, acw as i32 as f64])
    }
    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64) { self.push("RECT", &[x, y, width, height]) }
    fn closePath(&mut self) { self.push("Z", &[]) }
}

/// The recorded `pathData` is rounded to 6 decimals, and an end angle is the sum of two of these numbers.
fn assert_close(actual: &str, expected: &str, name: &str) {
    let (a, e): (Vec<_>, Vec<_>) = (actual.split(' ').collect(), expected.split(' ').collect());
    let same = a.len() == e.len()
        && a.iter().zip(&e).all(|(a, e)| match (a.parse::<f64>(), e.parse::<f64>()) {
            (Ok(a), Ok(e)) => (a - e).abs() < 2e-6,
            _ => a == e,
        });
    assert!(same, "{name}\n  actual {actual}\nexpected {expected}");
}

#[test]
fn rebuild_path_writes_the_commands_of_zrender() {
    let names = ["rect", "circle", "sector", "arc", "bezier-curve", "polygon", "combined", "ellipse", "ring", "line",
                 "polyline"];
    let mut paths = 0;
    for name in names {
        for element in fixture(name).get("elements").as_array().unwrap() {
            let Some(data) = element.get("pathData").as_array() else { continue };
            let mut path = PathProxy::new();
            path.setData(&data.iter().map(|n| n.as_f64().unwrap()).collect::<Vec<_>>());
            let mut recorder = Recorder::default();
            path.rebuildPath(&mut recorder, 1.0);
            assert_close(&recorder.0.join(" "), element.get("rebuiltD").as_str().unwrap(), name);
            paths += 1;
        }
    }
    assert!(paths >= names.len(), "only {paths} paths in the fixtures");
}

/// The shape of an element in a fixture.
fn shape_of(type_name: &str, members: &Value) -> Box<dyn Shape> {
    let mut shape = shape::create(type_name).unwrap_or_else(|| panic!("no shape {type_name}"));
    for (key, value) in members.as_object().unwrap().iter() {
        // A recorded shape may have members that only some of the elements read.
        assert!(shape.set(key, value) || value.is_nullish(), "{type_name}.{key} = {value:?}");
    }
    shape
}

fn path_of(shape: &dyn Shape) -> PathProxy {
    let mut path = PathProxy::new();
    shape.buildPath(&mut path, &BuildOptions::default());
    path
}

#[test]
fn shapes_build_the_paths_of_zrender() {
    let names = ["rect", "circle", "sector", "arc", "bezier-curve", "polygon", "combined", "ellipse", "ring", "line",
                 "polyline"];
    let mut types = std::collections::BTreeSet::new();
    for name in names {
        // The shapes in the fixture are rounded. The input of the generator is not.
        let options = oracle(&format!("options/{name}"));
        let option = if options.get("option").is_object() { options.get("option") } else { &options };
        let inputs = option.get("graphic").as_array().unwrap();
        let elements = fixture(name);
        let elements = elements.get("elements").as_array().unwrap();
        assert_eq!(inputs.len(), elements.len(), "{name}");
        for (input, element) in inputs.iter().zip(elements) {
            let type_name = element.get("type").as_str().unwrap();
            let shape = shape_of(type_name, input.get("shape"));
            assert_eq!(shape.type_name(), type_name);
            let mut recorder = Recorder::default();
            path_of(&*shape).rebuildPath(&mut recorder, 1.0);
            assert_eq!(recorder.0.join(" "), element.get("rebuiltD").as_str().unwrap(), "{name}");
            types.insert(type_name.to_string());
        }
    }
    assert_eq!(types.len(), 10, "{types:?}");
}

#[test]
fn bounding_rects_and_hit_tests_are_those_of_zrender() {
    let mut probes = 0;
    for case in fixture("geometry").get("cases").as_array().unwrap() {
        let name = case.get("name").as_str().unwrap();
        let type_name = match case.get("type").as_str().unwrap() {
            "BezierCurve" => "bezier-curve".to_string(),
            other => other.to_lowercase(),
        };
        let path = path_of(&*shape_of(&type_name, case.get("shape")));

        let el = Path::fromShape(shape_of(&type_name, case.get("shape")));

        for (rect, expected) in [(path.getBoundingRect(), "pathRect"), (el.getBoundingRect(), "styledRect")] {
            for (key, actual) in [("x", rect.x), ("y", rect.y), ("width", rect.width), ("height", rect.height)] {
                let expected = case.get(expected).get(key).as_f64().unwrap();
                assert!((actual - expected).abs() < 1e-6, "{name}.{key}: {actual} instead of {expected}");
            }
        }

        assert_eq!(el.hasStroke(), case.get("hasStroke").truthy(), "{name}");
        assert_eq!(el.hasFill(), case.get("hasFill").truthy(), "{name}");
        for probe in case.get("contain").as_array().unwrap() {
            let (x, y) = (probe.get("x").as_f64().unwrap(), probe.get("y").as_f64().unwrap());
            let inside = el.contain(x, y);
            assert_eq!(Value::Bool(inside), *probe.get("inside"), "{name} at {x}, {y}");
            probes += 1;
        }
    }
    assert!(probes > 2000, "only {probes} probes");
}
