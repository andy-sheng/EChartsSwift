//! Runs charts and compares every frame with the real ECharts. `Oracle/dump-charts.js` writes the cases.
//!
//! `CASES=/tmp/x.jsonl` takes another file, `ONLY=name` the cases whose name contains it, `SHOW=10` prints more.

mod common;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use echarts::chart::custom::registerCustomSeries;
use echarts::core::{
    connect, connectCharts, disconnect, init, registerLocale, registerMap, DispatchActionOpt, ECharts, EChartsInitOpts, ResizeOpts,
    SetOptionOpts,
};
use echarts::data::helper::transform::registerExternalTransform;
use echarts::data::indexToValue;
use echarts::util::innerStore::getECData;
use common::natives::native;
use jsvalue::{num_to_string, obj, parse, Object, Str, Value};
use zrender::core::platform::{self, ChartOfImage, DataView, DataViewContent};
use zrender::core::BoundingRect;
use zrender::graphic::{Path, PixelImage, SceneImage, TSpan, ZRImage};
use zrender::handler::ZRRawEvent;
use zrender::storage::Storage;
use zrender::{El, PainterBase};

/// What a transform can read from its parameter with the functions of the sources, as `dump-charts.js` has it
fn recorded(params: &Value) -> Value {
    let read = |source: &Value| -> Value {
        let call = |method: &str, args: &[Value]| (source.get(method).as_func().unwrap().0)(args);
        let data = call("cloneRawData", &[]);
        let startIndex = data.as_array().unwrap().len() - call("count", &[]).to_number() as usize;
        let dimensions = call("cloneAllDimensionInfo", &[]);
        for dimension in dimensions.as_array().unwrap() {
            assert_eq!(&call("getDimensionInfo", &[dimension.get("index").clone()]), dimension);
            // (Without a name, upstream has nothing for it.)
            if let name @ Value::Str(_) = dimension.get("name") {
                assert_eq!(&call("getDimensionInfo", std::slice::from_ref(name)), dimension);
            }
        }
        let sourceFormat = source.get("sourceFormat").clone();
        obj! { sourceFormat: sourceFormat, startIndex: startIndex, data: data, dimensions: dimensions }.into()
    };
    let upstreamList: Vec<Value> = params.get("upstreamList").as_array().unwrap().iter().map(read).collect();
    assert_eq!(read(params.get("upstream")), upstreamList[0]);
    obj! { upstreamList: upstreamList, config: params.get("config").clone() }.into()
}

#[derive(Default)]
struct Painted {
    /// `left` and `top` on the page
    place: [f64; 2],
    size: Cell<[f64; 2]>,
    list: RefCell<Vec<(El, bool)>>,
    background: RefCell<Value>,
    layers: RefCell<Vec<Value>>,
}

impl Painted {
    fn layerChanged(&self, zlevel: f64, change: Value) {
        // A series without a `zlevel` has the layer `undefined` in upstream.
        let zlevel = Some(zlevel).filter(|zlevel| !zlevel.is_nan());
        self.layers.borrow_mut().push(vec![zlevel.into(), change].into());
    }
}

struct RecordingPainter(Rc<Painted>);

impl PainterBase for RecordingPainter {
    fn resize(&self, width: f64, height: f64, _: f64) {
        self.0.size.set([width, height]);
    }
    fn refresh(&self, storage: &Storage, _: bool, _: bool) {
        let [width, height] = self.0.size.get();
        let painted = |el: &El| {
            let visible = el.shouldBePainted(width, height, true, true);
            if visible {
                el.afterBrush();
            }
            el.__dirty.set(0);
            (el.clone(), visible)
        };
        let list = storage.getDisplayList(true, false).iter().map(painted).collect();
        self.0.list.replace(list);
    }
    fn clear(&self) {}
    fn getWidth(&self) -> f64 {
        self.0.size.get()[0]
    }
    fn getHeight(&self) -> f64 {
        self.0.size.get()[1]
    }
    fn getBoundingClientRect(&self) -> BoundingRect {
        let ([left, top], [width, height]) = (self.0.place, self.0.size.get());
        BoundingRect::new(left, top, width, height)
    }
    fn setBackgroundColor(&self, color: &Value) {
        self.0.background.replace(color.clone());
    }
    fn configLayer(&self, zlevel: f64, config: &Value) {
        self.0.layerChanged(zlevel, config.clone());
    }
    fn clearLayer(&self, zlevel: f64) {
        self.0.layerChanged(zlevel, "clear".into());
    }
}

/// The rich-text styles of the tooltip markers are named `__EC_aUTo_<n>`, counted from `Math.random()` so that nobody
/// can depend on the names. Both sides are renumbered by their first appearance before comparing, which checks
/// everything but the deliberately random start.
fn canonicalMarkerIds(text: &str) -> String {
    const NAME: &str = "__EC_aUTo_";
    let mut result = String::with_capacity(text.len());
    let mut ids: Vec<&str> = Vec::new();
    let mut rest = text;
    while let Some(found) = rest.find(NAME) {
        let start = found + NAME.len();
        let digits = rest[start..].find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len() - start);
        result.push_str(&rest[..start]);
        let id = &rest[start..start + digits];
        let index = ids.iter().position(|known| known == &id).unwrap_or_else(|| {
            ids.push(id);
            ids.len() - 1
        });
        result.push_str(&index.to_string());
        rest = &rest[start + digits..];
    }
    result.push_str(rest);
    result
}

/// Whether two values are the same, with a small tolerance for numbers, also for those in a color.
fn same(actual: &Value, expected: &Value) -> bool {
    sameWithin(1e-7, actual, expected)
}

/// `tolerance`: the part of a number that it can differ by
fn sameWithin(tolerance: f64, actual: &Value, expected: &Value) -> bool {
    let same = |a: &Value, b: &Value| sameWithin(tolerance, a, b);
    let close = |a: f64, b: f64| (a - b).abs() <= 2e-5 + tolerance * b.abs();
    let sameStr = |a: &str, b: &str| {
        a == b || {
            let (a, b): (Vec<_>, Vec<_>) = (a.split([',', '(']).collect(), b.split([',', '(']).collect());
            a.len() == b.len()
                && a.iter().zip(&b).all(|(a, b)| {
                    let number = |s: &str| s.trim_end_matches(')').parse::<f64>();
                    a == b || matches!((number(a), number(b)), (Ok(a), Ok(b)) if close(a, b))
                })
        }
    };
    match (actual, expected) {
        (Value::Num(a), Value::Num(b)) => close(*a, *b),
        // The fixture has a string for a number that JSON does not have.
        // (A number that is `undefined` there is NaN here.)
        (Value::Num(a), Value::Str(b)) => num_to_string(*a) == **b || a.is_nan() && **b == *"undefined",
        (Value::Str(a), Value::Str(b)) => {
            if a.contains("__EC_aUTo_") || b.contains("__EC_aUTo_") {
                sameStr(&canonicalMarkerIds(a), &canonicalMarkerIds(b))
            } else {
                sameStr(a, b)
            }
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(&**b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => {
            let has = |a: &Object, b: &Object, same: &dyn Fn(&Value, &Value) -> bool| {
                a.iter().all(|(k, v)| same(v, b.at(k)))
            };
            has(a, b, &same) && has(b, a, &|b, a| same(a, b))
        }
        _ => actual.is_nullish() && expected.is_nullish() || actual == expected,
    }
}

fn numbers(values: impl IntoIterator<Item = f64>) -> Value {
    values.into_iter().collect::<Vec<f64>>().into()
}

const ARGUMENT_KEYS: [&str; 28] = [
    "componentType", "seriesType", "seriesIndex", "seriesName", "name", "dataIndex", "data", "value", "color",
    "dimensionNames", "percent", "axisValue", "axisDim", "axisIndex", "level", "current", "total", "index",
    "count", "nameMap", "yyyy", "yy", "MM", "M", "coord", "time", "upperTimeUnit",
    "lowerTimeUnit",
];

/// What the fixture has of the parameters of an event in addition to `argument`, `EVENT_KEYS` in `dump-charts.js`
fn eventKeys(event: &str) -> &'static [&'static str] {
    match event {
        "click" => &["info", "break"],
        "datazoom" => &["start", "end", "startValue", "endValue", "dataZoomId", "batch"],
        "globalcursortaken" => &["key", "brushOption", "dataZoomSelectActive"],
        "magictypechanged" => &["currentType", "newTitle", "featureName"],
        "brush" => &["brushId", "command", "areas"],
        "brushend" => &["brushId", "areas"],
        "brushselected" => &["batch"],
        "timelinechanged" => &["currentIndex"],
        "timelineplaychanged" => &["playState"],
        "axisbreakchanged" => &["fromAction", "breaks"],
        "geoselectchanged" | "geoselected" | "geounselected" => &["selected", "allSelected"],
        "georoam" => &["geoId", "seriesId", "dx", "dy", "zoom", "originX", "originY"],
        _ => &[],
    }
}

/// What the fixture has of an argument of a callback
fn argument(value: &Value, depth: usize) -> Value {
    match value {
        Value::Array(_) | Value::Object(_) if depth > 3 => Value::Null,
        Value::Array(items) => items.iter().map(|item| argument(item, depth + 1)).collect::<Vec<_>>().into(),
        Value::Object(object) => {
            let member = |key: &&'static str| Some((Str::from(*key), argument(object.get(key)?, depth + 1)));
            Value::from(Object::from_iter(ARGUMENT_KEYS.iter().filter_map(member)))
        }
        Value::Func(_) | Value::Native(_) | Value::Undefined => Value::Null,
        value => value.clone(),
    }
}

/// The functions of the options of a case
#[derive(Default)]
struct Callbacks {
    /// `calls` of the fixture
    calls: Value,
    /// Those that are a `SESSION` in `dump-charts.js`, and how often they have been called
    sessions: RefCell<HashMap<usize, (Value, Rc<Cell<usize>>)>>,
    /// Those that are handlers of events of an element, and how often they have been called
    handlers: RefCell<HashMap<usize, usize>>,
    /// The same for those of `chart.on`
    listeners: RefCell<HashMap<usize, usize>>,
    /// The number of frames until now
    frame: Cell<usize>,
    /// Takes a step like `setOption`, which a handler can do as well.
    takeStep: RefCell<Option<Rc<dyn Fn(&Value)>>>,
    errors: RefCell<Vec<String>>,
}

impl Callbacks {
    fn error(&self, error: String) {
        self.errors.borrow_mut().push(error);
    }

    /// The function gets an object with methods. It calls the same ones as in upstream, compares what they return, and
    /// returns the same value.
    fn session(self: &Rc<Self>, id: usize) -> Value {
        if let Some((func, _)) = self.sessions.borrow().get(&id) {
            return func.clone();
        }
        let list = self.calls.at(id).get("session").clone();
        let count = Rc::new(Cell::new(0));
        let (this, counter) = (Rc::downgrade(self), count.clone());
        let func = Value::func(move |args| {
            let Some(this) = this.upgrade() else { return Value::Undefined };
            let index = counter.replace(counter.get() + 1);
            let call = list.at(index);
            let Some((api, params)) = args.split_last().filter(|_| !call.is_nullish()) else {
                this.error(format!("function {id} called {} times, but upstream {index}", index + 1));
                return Value::Undefined;
            };
            let check = |what: &str, actual: &Value, expected: &Value| {
                let actual = plain(actual);
                if !same(&actual, expected) {
                    let (actual, expected) = (actual.to_json(), expected.to_json());
                    this.error(format!("function {id}, call {index}: {what} {actual}\n    instead of {expected}"));
                }
            };
            check("parameters", &params.to_vec().into(), call.at(0));
            for method in call.at(1).as_array().unwrap() {
                let name = method.at(0).as_str().unwrap();
                let given = option(method.at(1), &this);
                match api.get(name).as_func() {
                    Some(func) => {
                        let result = (func.0)(given.as_array().unwrap());
                        // A setter returns the object, so that calls can be chained.
                        let result = if result.strict_eq(api) { Object::from_iter([("$this", true)]).into() } else { result };
                        check(name, &result, method.at(2));
                    }
                    None => this.error(format!("function {id}, call {index}: no method {name}")),
                }
            }
            option(call.at(2), &this)
        });
        self.sessions.borrow_mut().insert(id, (func.clone(), count));
        func
    }

    /// The function gets an event and the element. It does the same with the chart as in upstream, and returns the same.
    fn handler(self: &Rc<Self>, id: usize) -> Value {
        self.handlers.borrow_mut().entry(id).or_default();
        let this = Rc::downgrade(self);
        Value::func(move |args| {
            let Some(this) = this.upgrade() else { return Value::Undefined };
            let index = this.handlers.borrow()[&id];
            this.handlers.borrow_mut().insert(id, index + 1);
            let call = this.calls.at(id).get("handler").at(index).clone();
            if call.is_nullish() {
                this.error(format!("handler {id} called {} times, but upstream {index}: {}", index + 1, args[0].to_json()));
                return Value::Undefined;
            }
            for (actual, expected) in args.iter().zip(call.as_array().unwrap()) {
                for (key, expected) in expected.as_object().unwrap().iter() {
                    let mut actual = plain(actual.get(key));
                    if key == "target" && actual.is_object() {
                        actual = obj! { type: actual.get("type").clone(), name: actual.get("name").clone() }.into();
                    }
                    if !same(&actual, expected) {
                        let (actual, expected) = (actual.to_json(), expected.to_json());
                        this.error(format!("handler {id}, call {index}: {key} {actual}\n    instead of {expected}"));
                    }
                }
            }
            let takeStep = this.takeStep.borrow().clone().unwrap();
            call.at(2).as_array().unwrap().iter().for_each(|step| takeStep(step));
            option(call.at(3), &this)
        })
    }

    /// A handler of `chart.on` does the same with the chart as in upstream.
    fn listen(&self, id: usize) {
        let index = self.listeners.borrow()[&id];
        self.listeners.borrow_mut().insert(id, index + 1);
        let steps = self.calls.at(id).get("listener").at(index).clone();
        if steps.is_nullish() {
            self.error(format!("listener {id} called {} times, but upstream {index}", index + 1));
        }
        let takeStep = self.takeStep.borrow().clone().unwrap();
        steps.as_array().unwrap_or(&[]).iter().for_each(|step| takeStep(step));
    }

    /// Whether the functions have been called as often as in upstream
    fn finish(&self) -> Result<(), String> {
        for (kind, counts) in [("handler", &self.handlers), ("listener", &self.listeners)] {
            for (id, count) in counts.borrow().iter() {
                let expected = self.calls.at(*id).get(kind).as_array().map_or(0, <[Value]>::len);
                if *count != expected {
                    return Err(format!("{kind} {id} called {count} times instead of {expected}"));
                }
            }
        }
        for (id, (_, count)) in self.sessions.borrow().iter() {
            let expected = self.calls.at(*id).get("session").as_array().map_or(0, <[Value]>::len);
            if count.get() != expected {
                return Err(format!("function {id} called {} times instead of {expected}", count.get()));
            }
        }
        Ok(())
    }
}

/// What the fixture has of a parameter or a result of a function: no functions and no native objects
fn plain(value: &Value) -> Value {
    match value {
        Value::Array(items) => items.iter().map(plain).collect::<Vec<_>>().into(),
        Value::Object(object) => Value::from(Object::from_iter(object.iter().map(|(k, v)| (k.clone(), plain(v))))),
        // A typed array
        Value::Native(_) if value.native::<Vec<f64>>().is_some() => numbers(value.native::<Vec<f64>>().unwrap().iter().copied()),
        Value::Func(_) | Value::Native(_) => Value::Null,
        value => value.clone(),
    }
}

/// The option of the fixture, with callbacks that return what they returned there
fn option(value: &Value, callbacks: &Rc<Callbacks>) -> Value {
    match value {
        Value::Array(items) => items.iter().map(|item| option(item, callbacks)).collect::<Vec<_>>().into(),
        Value::Object(object) => {
            let number = |value: &Value| value.as_f64().unwrap_or_else(|| value.as_str().unwrap().parse().unwrap());
            if let Some(date) = object.get("$date") {
                return date.clone();
            }
            if let Some(special) = object.get("$number") {
                return number(special).into();
            }
            if object.contains_key("$undefined") {
                return Value::Undefined;
            }
            if let Some(name) = object.get("$native") {
                return native(name.as_str().unwrap());
            }
            if let Some(typed) = object.get("$typed") {
                let values: Vec<f64> = typed.as_array().unwrap().iter().map(number).collect();
                return Value::Native(Rc::new(values));
            }
            if let Some(id) = object.get("$callback") {
                let id = id.as_f64().unwrap() as usize;
                let table = callbacks.calls.at(id).clone();
                if table.get("handler").is_array() {
                    return callbacks.handler(id);
                }
                if table.is_object() {
                    return callbacks.session(id);
                }
                let callbacks = callbacks.clone();
                return Value::func(move |args| {
                    let trimmed = |args: &[Value]| -> Vec<Value> {
                        let end = args.iter().rposition(|arg| !arg.is_nullish()).map_or(0, |last| last + 1);
                        args[..end].to_vec()
                    };
                    let args = trimmed(args.iter().map(|arg| argument(arg, 1)).collect::<Vec<_>>().as_slice());
                    let table = table.as_array().unwrap_or(&[]);
                    let args = Value::from(args);
                    // The same arguments can have another result from a frame on, so the last one is valid. Times that are
                    // near to each other are not the same arguments, therefore first without a tolerance.
                    let find = |tolerance: f64| {
                        table.iter().rfind(|call| {
                            let isValid = call.at(2).as_f64().is_none_or(|frame| frame as usize <= callbacks.frame.get());
                            let expected = trimmed(call.at(0).as_array().unwrap_or(&[]));
                            isValid && sameWithin(tolerance, &args, &expected.into())
                        })
                    };
                    let known = find(1e-13).or_else(|| find(1e-7));
                    match known {
                        Some(call) => option(call.at(1), &callbacks),
                        None => {
                            let first = table.first().map_or("".into(), |call| call.at(0).to_json());
                            let args = args.to_json();
                            callbacks.error(format!("callback called with {args}, but upstream e.g. {first}"));
                            Value::Undefined
                        }
                    }
                });
            }
            Value::from(Object::from_iter(object.iter().map(|(k, v)| (k.clone(), option(v, callbacks)))))
        }
        value => value.clone(),
    }
}

const STYLE_KEYS: [&str; 27] = [
    "fill", "stroke", "lineWidth", "opacity", "fillOpacity", "strokeOpacity", "shadowBlur", "shadowColor", "shadowOffsetX",
    "shadowOffsetY", "lineDash", "lineDashOffset", "lineCap", "lineJoin", "miterLimit", "strokeFirst", "strokeNoScale",
    "text", "x", "y", "font", "textAlign", "textBaseline", "image", "width", "height", "blend",
];

fn describe(el: &El) -> String {
    let text = el.styleValue("text");
    let text = if text.is_nullish() { String::new() } else { format!(" {}", text.to_json()) };
    format!("{}{text}", el.type_)
}

/// What the fixture has of an element of the tile of a decal
fn tileElement(el: &El) -> Value {
    let style = |key: &str| el.styleValue(key);
    if el.asPath().is_none() {
        return obj! { path: [style("x"), style("y"), style("width"), style("height")].to_vec(), fill: style("image") }.into();
    }
    let path = el.getUpdatedPathProxy();
    let lineWidth = if style("stroke").truthy() { style("lineWidth") } else { Value::Null };
    let path = numbers(path.data[..path.len()].iter().copied());
    obj! { path: path, fill: style("fill"), stroke: style("stroke"), lineWidth: lineWidth }.into()
}

/// The pattern that an element is filled with for its decal, with the tile as the fixture has it. `None` if it is no decal.
fn decal(fill: &Value) -> Option<Object> {
    let image = fill.get("image").native::<SceneImage>()?;
    let tile = obj! {
        width: image.width * image.dpr,
        height: image.height * image.dpr,
        scene: image.scene.children().iter().map(tileElement).collect::<Vec<_>>()
    };
    let mut decal = fill.as_object()?.clone();
    decal.remove("image");
    decal.set("tile", tile);
    Some(decal)
}

/// `PixelCanvas.summary` of `dump-charts.js`
fn pixelSummary(image: &PixelImage) -> Value {
    let rgba = || image.pixels.iter().map(|pixel| pixel.rotate_left(8));
    let hash = rgba().fold(0_u32, |hash, pixel| hash.wrapping_mul(31).wrapping_add(pixel));
    let samples: Vec<String> = rgba().step_by(1009).map(|pixel| format!("{pixel:08x}")).collect();
    obj! {
        width: image.width,
        height: image.height,
        hash: format!("{hash:x}"),
        samples: samples.join(" ")
    }
    .into()
}

fn compare((el, visible): &(El, bool), expected: &Value, tiles: &Value) -> Result<(), String> {
    let check = |what: &str, actual: Value, expected: &Value| {
        if same(&actual, expected) {
            return Ok(());
        }
        // Of long lists, like paths, the part where the difference begins
        let (own, other) = (actual.as_array().unwrap_or_default(), expected.as_array().unwrap_or_default());
        let first = own.iter().zip(other).position(|(own, other)| !same(own, other));
        let first = first.unwrap_or(own.len().min(other.len())).saturating_sub(4);
        let short = |value: &Value| {
            let text = format!("{value:?}");
            let (len, text) = match value.as_array().filter(|_| text.len() > 600) {
                Some(list) => (list.len(), format!("[{first} of {} skipped] {:?}", list.len(), &list[first..])),
                None => (0, text),
            };
            if len > 0 || text.len() > 600 { text.chars().take(600).chain(['…']).collect() } else { text }
        };
        Err(format!("{what}: {}\n    instead of {}", short(&actual), short(expected)))
    };
    let isPath = el.asPath().is_some();
    check("type", if isPath { "path".into() } else { el.type_.clone().into() }, expected.get("type"))?;
    let default = match &*el.type_ {
        "tspan" => TSpan::new(Object::new()),
        "image" => ZRImage::new(Object::new()),
        // Not the style that a line gets when it is created
        _ => Path::new(zrender::graphic::shape::RectShape::default()),
    };
    // First what tells most about the element
    let style = expected.get("style").as_object().unwrap();
    check("text", el.styleValue("text"), style.at("text"))?;
    check("painted", (*visible as u32 as f64).into(), expected.get("painted"))?;
    check("z", numbers([el.zlevel.get(), el.z.get(), el.z2.get()]), expected.get("z"))?;
    check("transform", el.transform().map(numbers).into(), expected.get("transform"))?;
    if isPath {
        let path = el.getUpdatedPathProxy();
        check("path", numbers(path.data[..path.len()].iter().copied()), expected.get("path"))?;
    }
    for key in STYLE_KEYS {
        let expected = style.get(key).cloned().unwrap_or_else(|| default.styleValue(key));
        // `null` after `updateBlend`, which is drawn like the default
        let expected = if key == "blend" { expected.or(default.styleValue(key)) } else { expected };
        let own = el.styleValue(key);
        if let Some(own) = decal(&own) {
            let mut expected = expected.as_object().cloned().unwrap_or_default();
            expected.set("tile", tiles.at(expected.at("tile").as_f64().map_or(usize::MAX, |tile| tile as usize)).clone());
            check(key, own.into(), &expected.into())?;
            continue;
        }
        let own = match own.native::<PixelImage>() {
            Some(image) => pixelSummary(&image),
            None if key == "image" && !own.is_nullish() => "image".into(),
            None => own,
        };
        check(key, own, &expected)?;
    }
    let own = |yes: bool| if yes { Value::Num(1.0) } else { Value::Null };
    check("silent", own(el.silent.get()), expected.get("silent"))?;
    let incremental = Some(el.incremental.get() as f64).filter(|id| *id != 0.0);
    check("incremental", incremental.into(), expected.get("incremental"))?;
    let list = |values: Vec<Value>| if values.is_empty() { Value::Null } else { values.into() };
    let states = el.currentStates.borrow().iter().cloned().map(Value::from).collect::<Vec<_>>();
    check("states", list(states), expected.get("states"))?;
    let clip = |clip: &El| {
        let rect = clip.getBoundingRect();
        numbers([rect.x, rect.y, rect.width, rect.height])
    };
    check("clips", list(el.__clipPaths.borrow().iter().map(clip).collect()), expected.get("clips"))?;
    let ecData = getECData(el);
    let ecData = ecData.borrow();
    // (An index that is no integer, NaN here, is the largest integer.)
    let expectsNaN = expected.get("data").is_array() && expected.get("data").at(1).is_nullish();
    let indexToValue = |index| if expectsNaN && index == usize::MAX { Value::Null } else { indexToValue(index) };
    let data = ecData.dataIndex.map(|dataIndex| vec![Value::from(ecData.seriesIndex), indexToValue(dataIndex)]);
    check("data", data.map(Value::from).into(), expected.get("data"))
}

/// Logs what the chart asks from the host, like `Page` in `dump-charts.js`.
///
/// @return The data view that is open
fn installHost(events: &Rc<RefCell<Vec<Value>>>) -> Rc<RefCell<Option<Rc<DataView>>>> {
    let current: Rc<RefCell<Option<Rc<DataView>>>> = Rc::default();
    let report = |events: &Rc<RefCell<Vec<Value>>>| {
        let events = events.clone();
        move |what: &str, about: Object| events.borrow_mut().push(vec![Value::str(what), about.into()].into())
    };
    let (save, show, hide, open) = (report(events), report(events), report(events), report(events));
    let (shown, hidden) = (current.clone(), current.clone());
    platform::setPlatformAPI(|p| {
        p.saveAsImage = Rc::new(move |name, image| {
            let chart = |chart: &ChartOfImage| {
                Value::from(obj! {
                    x: chart.x,
                    y: chart.y,
                    backgroundColor: chart.backgroundColor.clone(),
                    pixelRatio: chart.pixelRatio,
                    elements: chart.zr.storage.getDisplayList(true, false).len()
                })
            };
            let about = obj! {
                name: name.to_string(),
                type: format!("image/{}", image.type_),
                width: image.width,
                height: image.height,
                connectedBackgroundColor: image.connectedBackgroundColor.clone(),
                charts: image.charts.iter().map(chart).collect::<Vec<_>>()
            };
            save("saveAsImage", about);
        });
        p.showDataView = Rc::new(move |view| {
            let (text, html) = match &view.content {
                DataViewContent::Text(text) => (Some(text.clone()), None),
                DataViewContent::Html(html) => (None, Some(html.clone())),
            };
            let textarea = [&view.textareaColor, &view.textareaBorderColor].into_iter().filter(|_| text.is_some());
            let colors = [&view.backgroundColor, &view.textColor].into_iter().chain(textarea);
            let colors = colors.chain([&view.buttonColor, &view.buttonTextColor]).cloned().collect::<Vec<Value>>();
            let about = obj! {
                title: view.title.clone(),
                text: text,
                html: html,
                closeText: view.closeText.clone(),
                refreshText: (!view.readOnly).then(|| view.refreshText.clone()),
                colors: colors
            };
            show("showDataView", about);
            shown.replace(Some(view.clone()));
        });
        p.hideDataView = Rc::new(move |_| {
            hide("hideDataView", Object::new());
            hidden.take();
        });
        // In a page, both are the same.
        let target = |target: &str| if target == "blank" { "_blank".into() } else { target.to_string() };
        p.openLink = Rc::new(move |link, to| open("openLink", obj! { link: link.to_string(), target: target(to) }));
    });
    current
}

/// A chart of a case with what it has painted, and what it has told since the last frame
struct Shown {
    chart: Rc<ECharts>,
    painted: Rc<Painted>,
    events: Rc<RefCell<Vec<Value>>>,
}

impl Shown {
    /// `about`: the case, or one of its further `charts`
    fn new(about: &Value, case: &Value) -> Shown {
        let number = |key: &str, default: f64| about.get(key).as_f64().unwrap_or(default);
        let size = Cell::new([number("width", 600.0), number("height", 400.0)]);
        let painted = Rc::new(Painted { place: [number("left", 0.0), number("top", 0.0)], size, ..Default::default() });
        let opts = EChartsInitOpts { locale: about.get("locale").clone(), ..Default::default() };
        let chart = init(Box::new(RecordingPainter(painted.clone())), about.get("theme"), opts);
        let events: Rc<RefCell<Vec<Value>>> = Rc::default();

        for event in [
            "click", "mouseover", "mouseout", "highlight", "downplay", "selectchanged", "legendselectchanged", "legendselected",
            "legendunselected", "legendselectall", "legendinverseselect", "datazoom", "showtip", "hidetip", "updated", "finished",
            "globalcursortaken", "restore", "magictypechanged", "dataviewchanged", "brush", "brushselected", "brushend",
            "timelinechanged", "timelineplaychanged", "axisbreakchanged",
            "geoselectchanged", "geoselected", "geounselected", "georoam",
        ]
        .into_iter()
        .chain(case.get("events").as_array().unwrap_or_default().iter().filter_map(Value::as_str))
        {
            let name = event.to_string();
            let events = events.clone();
            chart.on(event, Value::Undefined, move |params| {
                let mut about = argument(params, 1).as_object().cloned().unwrap_or_default();
                about.remove("data");
                for key in eventKeys(&name) {
                    let mut value = params.get(key).clone();
                    // The number in the id of a sender counts the objects that have been created.
                    for item in value.array_mut().into_iter().flatten().filter_map(Value::object_mut) {
                        if let Some(from) = item.at("from").as_str() {
                            let from = Value::str(from.trim_end_matches(|c: char| c.is_ascii_digit()));
                            item.set("from", from);
                        }
                    }
                    about.set(*key, value);
                }
                events.borrow_mut().push(vec![Value::str(&name), Value::from(about)].into());
            });
        }

        for query in case.get("queries").as_array().unwrap_or_default() {
            let events = events.clone();
            let about = query.clone();
            chart.on(query.at(0).as_str().unwrap(), query.at(1).clone(), move |params| {
                let event = vec![about.at(0).clone(), about.at(1).clone(), params.get("dataIndex").clone()];
                events.borrow_mut().push(event.into());
            });
        }
        Shown { chart, painted, events }
    }

    /// Compares what is painted, and what has happened since the last frame.
    fn compareFrame(&self, expected: &Value, tiles: &Value) -> Result<(), String> {
        let background = self.painted.background.borrow().clone();
        if !same(&background, expected.get("background")) {
            return Err(format!("background {background:?}"));
        }
        let list = expected.get("list").as_array().unwrap();
        let painted = self.painted.list.borrow();
        for (i, (painted, expected)) in painted.iter().zip(list).enumerate() {
            compare(painted, expected, tiles).map_err(|error| format!("element {i} ({}): {error}", describe(&painted.0)))?;
        }
        if painted.len() != list.len() {
            let more = painted.get(list.len()).map(|(el, _)| describe(el));
            let more = more.or_else(|| list.get(painted.len()).map(Value::to_json)).unwrap();
            let more = more.chars().take(500).collect::<String>();
            return Err(format!("{} elements instead of {}: {more}", painted.len(), list.len()));
        }
        let orNull = |list: Vec<Value>| if list.is_empty() { Value::Null } else { list.into() };
        let attributes = self.chart.getZr().attributes.borrow().clone();
        let attributes = if attributes.is_empty() { Value::Null } else { attributes.into() };
        let compareWhole = |what: &str, own: Value, expected: &Value| {
            if same(&own, expected) {
                return Ok(());
            }
            let (own_, expected_) = (own.to_json(), expected.to_json());
            // The result of `getOption` is too long to be read.
            if own_.len() + expected_.len() > 3000 {
                let mut found = Vec::new();
                differences(&own, expected, what, &mut found);
                return Err(format!("{} differences:\n    {}", found.len(), found[..found.len().min(12)].join("\n    ")));
            }
            Err(format!("{what} {own_}\n    instead of {expected_}"))
        };
        compareWhole("layers", orNull(self.painted.layers.take()), expected.get("layers"))?;
        compareWhole("attributes", attributes, expected.get("attributes"))?;
        compareWhole("events", self.events.take().into(), expected.get("log"))
    }
}

/// The parts of two values that differ
fn differences(own: &Value, expected: &Value, path: &str, found: &mut Vec<String>) {
    match (own, expected) {
        _ if same(own, expected) => {}
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (own, expected)) in a.iter().zip(&**b).enumerate() {
                differences(own, expected, &format!("{path}[{i}]"), found);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, own) in a.iter() {
                differences(own, b.at(key), &format!("{path}.{key}"), found);
            }
            for (key, expected) in b.iter().filter(|(key, _)| a.get(key).is_none()) {
                differences(&Value::Undefined, expected, &format!("{path}.{key}"), found);
            }
        }
        _ => {
            let short = |value: &Value| value.to_json().chars().take(200).collect::<String>();
            found.push(format!("{path}: {} instead of {}", short(own), short(expected)));
        }
    }
}

fn run(case: &Value) -> Result<(), String> {
    let now = Rc::new(Cell::new(1_000_000.0));
    // How far each reading of the time moves it, and by how much it has been moved since the last step of the case
    let (tick, ahead) = (Rc::new(Cell::new(0.0)), Rc::new(Cell::new(0.0)));
    let (clock, clockTick, clockAhead) = (now.clone(), tick.clone(), ahead.clone());
    // The generator of `dump-charts.js`
    let seed = Cell::new(1_u64);
    let random = move || {
        seed.set(seed.get() * 48271 % 2147483647);
        seed.get() as f64 / 2147483647.0
    };
    // `(time, id)` of what `setTimeout` has scheduled. Only the step `timers` fires them.
    let timers: Rc<RefCell<Vec<(f64, f64)>>> = Rc::default();
    let (scheduled, cancelled, scheduleClock) = (timers.clone(), timers.clone(), now.clone());
    platform::setPlatformAPI(|p| {
        p.getTime = Rc::new(move || clock.get() + clockAhead.replace(clockAhead.get() + clockTick.get()));
        p.random = Rc::new(random);
        p.scheduleTimer = Rc::new(move |id, delay| scheduled.borrow_mut().push((scheduleClock.get() + delay, id)));
        p.cancelTimer = Rc::new(move |id| cancelled.borrow_mut().retain(|timer| timer.1 != id));
    });

    for (name, locale) in case.get("locales").as_object().into_iter().flat_map(Object::iter) {
        registerLocale(name, locale.clone());
    }
    let others = case.get("charts").as_array().unwrap_or_default();
    let charts: Vec<Shown> = [case].into_iter().chain(others).map(|about| Shown::new(about, case)).collect();
    let mut shown = &charts[0];
    let mut dataView = installHost(&shown.events);
    let callbacks = Rc::new(Callbacks { calls: case.get("calls").clone(), ..Default::default() });
    for (name, renderItem) in case.get("customSeries").as_object().into_iter().flat_map(Object::iter) {
        registerCustomSeries(name, option(renderItem, &callbacks));
    }

    for (name, transformCalls) in case.get("transforms").as_object().into_iter().flat_map(Object::iter) {
        let transformCalls = transformCalls.as_array().unwrap().to_vec();
        let rest = RefCell::new(transformCalls.into_iter());
        let callbacks = callbacks.clone();
        registerExternalTransform(name, move |params| {
            let call = rest.borrow_mut().next().ok_or("called more often than in upstream")?;
            let params = recorded(&params.toValue());
            if !same(&params, call.at(0)) {
                let expected = call.at(0).to_json();
                callbacks.error(format!("transform with {}\n    instead of {expected}", params.to_json()));
            }
            Ok(option(call.at(1), &callbacks))
        });
    }

    // (Not all steps, because the others are not taken by a handler.)
    let takeStep = {
        let callbacks = Rc::downgrade(&callbacks);
        move |chart: &ECharts, step: &Value| match step.at(0).as_str().unwrap() {
            "setOption" => {
                let Some(callbacks) = callbacks.upgrade() else { return };
                let opts = step.at(2);
                let names = |value: &Value| value.as_array().map_or(vec![value.clone()], <[Value]>::to_vec);
                let replaceMerge = names(opts.get("replaceMerge")).iter().filter_map(|v| v.as_str().map(Str::new)).collect();
                let opts = SetOptionOpts {
                    // (`true` alone means `{notMerge: true}`.)
                    notMerge: opts.as_bool().unwrap_or_else(|| opts.get("notMerge").truthy()),
                    lazyUpdate: opts.get("lazyUpdate").truthy(),
                    silent: opts.get("silent").truthy(),
                    replaceMerge,
                    transition: opts.get("transition").clone(),
                };
                chart.setOption(option(step.at(1), &callbacks), opts);
            }
            "dispatchAction" => {
                let opt = step.at(2);
                // (`true` alone means `{silent: true}`.)
                let silent = opt.as_bool().unwrap_or_else(|| opt.get("silent").truthy());
                chart.dispatchAction(step.at(1).clone(), DispatchActionOpt { silent, flush: opt.get("flush").truthy() });
            }
            other => panic!("a handler cannot do {other}"),
        }
    };
    let (takeStepOfHandler, chart) = (takeStep.clone(), charts[0].chart.clone());
    callbacks.takeStep.replace(Some(Rc::new(move |step| takeStepOfHandler(&chart, step))));

    let mut frames = case.get("frames").as_array().unwrap_or_default().iter();
    for (index, step) in case.get("steps").as_array().unwrap().iter().enumerate() {
        ahead.set(0.0);
        let Shown { chart, events, .. } = shown;
        let name = |i: usize| step.at(i).to_js_string();
        let silent = |opts: &Value| Some(opts.get("silent")).filter(|silent| !silent.is_nullish()).map(Value::truthy);
        match step.at(0).as_str().unwrap() {
            "on" => {
                let id = step.at(3).to_number() as usize;
                callbacks.listeners.borrow_mut().insert(id, 0);
                let callbacks = Rc::downgrade(&callbacks);
                chart.on(&step.at(1).to_js_string(), step.at(2).clone(), move |_| {
                    if let Some(callbacks) = callbacks.upgrade() {
                        callbacks.listen(id);
                    }
                });
            }
            "chart" => {
                shown = &charts[step.at(1).to_number() as usize];
                dataView = installHost(&shown.events);
            }
            "group" => {
                chart.group.replace(step.at(1).as_str().map(Str::new));
            }
            "connect" => connect(&name(1)),
            "connectCharts" => {
                let indices = step.at(1).as_array().unwrap().iter();
                connectCharts(&indices.map(|index| charts[index.to_number() as usize].chart.clone()).collect::<Vec<_>>());
            }
            "disconnect" => disconnect(&name(1)),
            "setOption" | "dispatchAction" => takeStep(chart, step),
            "showLoading" => chart.showLoading(step.at(1), step.at(2)),
            "hideLoading" => chart.hideLoading(),
            "clear" => chart.clear(),
            "dispose" => chart.dispose(),
            "resize" => {
                let (width, height) = (step.at(1).to_number(), step.at(2).to_number());
                let (animation, silent) = (step.at(3).get("animation").clone(), silent(step.at(3)));
                chart.resize(ResizeOpts { width, height, devicePixelRatio: 1.0, animation, silent });
            }
            "setTheme" => chart.setTheme(step.at(1), silent(step.at(2))),
            "mouse" => {
                let names = ["mousemove", "mousedown", "mouseup", "click", "mouseout", "mousewheel", "dblclick"];
                let name = names.into_iter().find(|name| step.at(1).is(name)).unwrap();
                let more = step.at(4);
                let event = ZRRawEvent {
                    zrX: step.at(2).to_number(),
                    zrY: step.at(3).to_number(),
                    zrDelta: more.get("zrDelta").clone().or(0.0).to_number(),
                    shiftKey: more.get("shiftKey").truthy(),
                    ctrlKey: more.get("ctrlKey").truthy(),
                    altKey: more.get("altKey").truthy(),
                    which: more.get("which").clone().or(0.0).to_number() as u32,
                    ..Default::default()
                };
                chart.getZr().handler.dispatch(name, &event);
            }
            "pinch" => {
                let event = ZRRawEvent { zrX: step.at(1).to_number(), zrY: step.at(2).to_number(), ..Default::default() };
                chart.getZr().handler.pinch(&event, step.at(3).to_number());
            }
            "appendData" => chart.appendData(&option(step.at(1), &callbacks)),
            "clock" => tick.set(step.at(1).to_number()),
            "timers" => {
                let end = now.get() + step.at(1).to_number();
                loop {
                    let due: Vec<_> = timers.borrow().iter().copied().filter(|timer| timer.0 <= end).collect();
                    let Some(next) = due.into_iter().min_by(|a, b| a.partial_cmp(b).unwrap()) else { break };
                    timers.borrow_mut().retain(|timer| timer.1 != next.1);
                    now.set(now.get().max(next.0));
                    platform::fireTimer(next.1);
                }
                now.set(end);
            }
            "dataView" => {
                let view = dataView.borrow().clone().expect("a data view is open");
                let content = match &view.content {
                    DataViewContent::Text(content) | DataViewContent::Html(content) => content,
                };
                match step.at(1).as_str() {
                    Some("refresh") => view.refresh(step.at(2).as_str().unwrap_or(content)),
                    _ => view.close(),
                }
            }
            "convert" => {
                let (finder, value, opt) = (step.at(2), step.at(3), step.at(4));
                let method = step.at(1);
                let result = match method.as_str().unwrap() {
                    "convertToPixel" => chart.convertToPixel(finder, value, opt),
                    "convertToLayout" => chart.convertToLayout(finder, value, opt),
                    "convertFromPixel" => chart.convertFromPixel(finder, value, opt),
                    "containPixel" => chart.containPixel(finder, [0, 1].map(|i| value.at(i).to_number())).into(),
                    "getVisual" => chart.getVisual(finder, &value.to_js_string()),
                    "getOption" => plain(&chart.getOption()),
                    "getWidth" => chart.getWidth().into(),
                    "getHeight" => chart.getHeight().into(),
                    "isDisposed" => chart.isDisposed().into(),
                    other => panic!("unknown method {other}"),
                };
                events.borrow_mut().push(vec![method.clone(), result].into());
            }
            "registerMap" => registerMap(&step.at(1).to_js_string(), step.at(2), step.at(3)),
            "frame" => {
                now.set(now.get() + step.at(1).to_number());
                let isShown = |shown: &&Shown| !shown.chart.isDisposed();
                charts.iter().filter(isShown).for_each(|shown| shown.chart.getZr().animation.update(false));

                if case.get("throws").as_str().is_some() {
                    continue;
                }
                let expected = frames.next().unwrap();
                callbacks.frame.set(callbacks.frame.get() + 1);
                let context = |error: String| format!("after step {index} {}: {error}", step.at(0).to_js_string());
                if let Some(error) = callbacks.errors.borrow().first() {
                    return Err(context(error.clone()));
                }
                for (i, shown) in charts.iter().enumerate().filter(|(_, shown)| isShown(shown)) {
                    let expected = if i == 0 { expected } else { expected.get("others").at(i - 1) };
                    let context = |error| context(if i == 0 { error } else { format!("chart {i}: {error}") });
                    shown.compareFrame(expected, case.get("tiles")).map_err(context)?;
                }
            }
            other => panic!("unknown step {other}"),
        }
    }
    if case.get("throws").as_str().is_some() {
        survived(shown, case)?;
    }
    charts.iter().filter(|shown| !shown.chart.isDisposed()).for_each(|shown| shown.chart.dispose());
    if case.get("throws").as_str().is_some() { Ok(()) } else { callbacks.finish() }
}

/// Upstream has no picture of such a case. Here the pies that are next to the broken part have to be in the last frame, and
/// the chart has to show another option.
fn survived(shown: &Shown, case: &Value) -> Result<(), String> {
    let sectors = || shown.painted.list.borrow().iter().filter(|(el, visible)| *visible && &*el.type_ == "sector").count();
    let pies = |option: &Value| -> usize {
        let series = option.get("series").as_array().unwrap_or_default().iter();
        let data = series.filter(|series| series.get("type").is("pie")).map(|series| series.get("data"));
        data.map(|data| data.as_array().map_or(0, <[Value]>::len)).sum()
    };
    // The last options, the later ones of which may be merged into one with pies
    let expected = case.get("steps").as_array().unwrap().iter().filter(|step| step.at(0).is("setOption")).fold(0, |count, step| {
        let isMerged = !step.at(2).get("notMerge").truthy();
        if isMerged { count.max(pies(step.at(1))) } else { pies(step.at(1)) }
    });
    if sectors() < expected {
        return Err(format!("{} sectors instead of {expected}", sectors()));
    }
    let next = parse(r#"{"animation": false, "series": [{"type": "pie", "data": [1, 2, 3]}]}"#).unwrap();
    shown.chart.setOption(next, SetOptionOpts { notMerge: true, ..Default::default() });
    shown.chart.getZr().animation.update(false);
    if sectors() != 3 { Err(format!("the next option has {} sectors", sectors())) } else { Ok(()) }
}

/// Cases that need something that has not been ported yet. Each of them has to differ, so that it is removed from here
/// as soon as it does not any more.
const PENDING: [(&str, &str); 0] = [];

/// The recorded cases: the files of `CASES`, or all fixtures
fn readCases() -> String {
    let read = |path: &std::path::Path| std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    if let Ok(path) = std::env::var("CASES") {
        return read(path.as_ref());
    }
    let folder = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/charts")).unwrap();
    let mut files: Vec<_> = folder.map(|entry| entry.unwrap().path()).collect();
    files.sort();
    files.iter().map(|path| read(path)).collect()
}

#[test]
fn charts() {
    echarts::installAll();
    // As in Node.js, where the recordings are from. (`tooltipHTML.rs` compares the tooltip with the one of a browser.)
    zrender::core::env::setDomSupported(false);
    let text = readCases();
    let only = std::env::var("ONLY").unwrap_or_default();
    let show = std::env::var("SHOW").map_or(5, |show| show.parse().unwrap());
    let mut count = 0;
    let mut errors = Vec::new();
    for line in text.lines() {
        let case = parse(line).unwrap();
        let name = case.get("name").to_js_string();
        if !name.contains(&only) {
            continue;
        }
        count += 1;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&case)));
        let result = result.unwrap_or_else(|_| Err("panic, see above".into()));
        match (result, PENDING.iter().find(|pending| name == pending.0)) {
            (Err(error), None) => errors.push(format!("{name}: {error}")),
            (Ok(_), Some((_, missing))) => errors.push(format!("{name}: is the same now, no longer PENDING ({missing})")),
            _ => {}
        }
    }
    let shown = errors[..errors.len().min(show)].join("\n\n");
    assert!(errors.is_empty(), "{} of {count} cases differ\n\n{shown}", errors.len());
}
