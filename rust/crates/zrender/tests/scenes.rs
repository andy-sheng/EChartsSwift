//! Runs the same operations as upstream and compares what is painted. `Oracle/dump-zrender.js` writes
//! `fixtures/scenes.json`.

use jsvalue::{parse, Object, Str, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use zrender::animation::AnimationEasing;
use zrender::core::{platform, BoundingRect};
use zrender::graphic::shape::{self, Points, PolygonShape, PolylineShape};
use zrender::graphic::{Group, Path, TSpan, ZRImage, ZRText};
use zrender::handler::ZRRawEvent;
use zrender::storage::Storage;
use zrender::tool::morphPath::{combineMorph, morphPath, separateMorph, CombineConfig, MorphIndividuals};
use zrender::tool::path::{clonePath, createFromString};
use zrender::{El, ElementAnimateConfig, ElementEvent, PainterBase, ZRender, ZRenderInitOpt};

type Painted = Rc<RefCell<Vec<(El, bool, BoundingRect)>>>;

struct RecordingPainter(Painted);

impl PainterBase for RecordingPainter {
    fn resize(&self, _: f64, _: f64, _: f64) {}
    fn refresh(&self, storage: &Storage, _: bool, _: bool) {
        let painted = |el: &El| {
            let result = (el.clone(), el.shouldBePainted(400.0, 300.0, true, true), el.getPaintRect());
            el.__dirty.set(0);
            result
        };
        *self.0.borrow_mut() = storage.getDisplayList(true, false).iter().map(painted).collect();
    }
    fn clear(&self) {}
    fn getWidth(&self) -> f64 {
        400.0
    }
    fn getHeight(&self) -> f64 {
        300.0
    }
    fn setBackgroundColor(&self, _: &Value) {}
}

/// Whether two values are the same, with a small tolerance for numbers, also for those in a color.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Num(a), Value::Num(b)) => (a - b).abs() <= 1e-7 * a.abs().max(b.abs()).max(1.0),
        // The fixture has a string for a number that JSON does not have.
        (Value::Num(a), Value::Str(b)) => jsvalue::num_to_string(*a) == **b,
        (Value::Str(a), Value::Str(b)) => {
            a == b || {
                let (a, b): (Vec<_>, Vec<_>) = (a.split([',', '(']).collect(), b.split([',', '(']).collect());
                a.len() == b.len()
                    && a.iter().zip(&b).all(|(a, b)| {
                        let number = |s: &str| s.trim_end_matches(')').parse::<f64>();
                        a == b || matches!((number(a), number(b)), (Ok(a), Ok(b)) if (a - b).abs() < 1e-7)
                    })
            }
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(&**b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|other| same(v, other)))
        }
        _ => a.is_nullish() && b.is_nullish() || a == b,
    }
}

fn numbers(values: impl IntoIterator<Item = f64>) -> Value {
    values.into_iter().collect::<Vec<f64>>().into()
}

fn rectArray(rect: BoundingRect) -> Value {
    numbers([rect.x, rect.y, rect.width, rect.height])
}

#[derive(Default)]
struct Scene {
    els: HashMap<String, El>,
    /// In the order in which they were created
    ids: Vec<String>,
    log: Rc<RefCell<Vec<String>>>,
}

const EVENTS: [&str; 13] = [
    "click", "mousedown", "mouseup", "mousemove", "mouseover", "mouseout", "dragstart", "drag", "dragend", "dragenter",
    "dragleave", "drop", "globalout",
];

fn create(type_name: &str, props: &Object) -> El {
    let el = match type_name {
        "group" => Group::new(),
        "text" => ZRText::new(Object::new()),
        "image" => ZRImage::new(Object::new()),
        "tspan" => TSpan::new(Object::new()),
        "path" => createFromString(props.at("d").as_str().unwrap()),
        _ => Path::fromShape(shape::create(type_name).unwrap()),
    };
    el.attr(props);
    el
}

impl Scene {
    fn listen(&self, events: &zrender::core::Eventful<ElementEvent>, name: &str) {
        for event in EVENTS {
            let (log, name) = (self.log.clone(), name.to_string());
            events.on(event, move |e| {
                let name_of = |el: &Option<El>| {
                    let id = el.as_ref().and_then(|el| el.extra.borrow().at("id").as_str().map(str::to_string));
                    id.unwrap_or("-".into())
                };
                log.borrow_mut().push(format!("{name} {event} {} {}", name_of(&e.target), name_of(&e.topTarget)));
            });
        }
    }

    fn animation(&self, cfg: &Value, id: &str) -> ElementAnimateConfig {
        let push = |text: String| {
            let log = self.log.clone();
            Some(Rc::new(move || log.borrow_mut().push(text.clone())) as Rc<dyn Fn()>)
        };
        ElementAnimateConfig {
            duration: cfg.get("duration").as_f64(),
            delay: cfg.get("delay").as_f64(),
            easing: cfg.get("easing").as_str().map(AnimationEasing::from),
            setToFinal: cfg.get("setToFinal").truthy(),
            additive: cfg.get("additive").truthy(),
            force: cfg.get("force").truthy(),
            done: push(format!("{id} done")),
            aborted: push(format!("{id} aborted")),
            ..Default::default()
        }
    }

    /// The options of `combineMorph` and `separateMorph`
    fn morphing(&self, cfg: &Value, id: &str) -> CombineConfig {
        let mut opts = CombineConfig { animation: self.animation(cfg, id), ..Default::default() };
        if let Some(each) = cfg.get("each").as_f64() {
            opts.individualDelay = Some(Rc::new(move |index, count, _, _| (count - index) as f64 * each));
        }
        if cfg.get("clone").truthy() {
            opts.dividePath = Some(Rc::new(|params| (0..params.count).map(|_| clonePath(params.path, false)).collect()));
        }
        opts
    }

    fn morphed(&self, individuals: MorphIndividuals, cfg: &Value, id: &str) {
        let names = |els: &[El]| {
            let name = |el: &El| el.extra.borrow().at("id").as_str().unwrap_or("-").to_string();
            els.iter().map(name).collect::<Vec<_>>().join(",")
        };
        let MorphIndividuals { fromIndividuals, toIndividuals, count } = individuals;
        self.log.borrow_mut().push(format!("{id} {count} {} {}", names(&fromIndividuals), names(&toIndividuals)));
        if cfg.get("style").truthy() {
            let cfg = ElementAnimateConfig { done: None, aborted: None, ..self.animation(cfg, id) };
            for (from, to) in fromIndividuals.iter().zip(&toIndividuals) {
                let mut target = Object::new();
                target.set("style", from.style().clone());
                to.animateFrom(&target, &cfg, None);
            }
        }
    }
}

const STYLE_KEYS: [&str; 23] = [
    "fill", "stroke", "lineWidth", "opacity", "fillOpacity", "strokeOpacity", "shadowBlur", "shadowColor", "shadowOffsetX",
    "shadowOffsetY", "lineDash", "lineDashOffset", "strokeFirst", "decal", "text", "x", "y", "font", "textAlign",
    "textBaseline", "image", "width", "height",
];

fn compare(painted: &(El, bool, BoundingRect), expected: &Value) -> Result<(), String> {
    let (el, visible, paintRect) = painted;
    let check = |what: &str, actual: Value, expected: &Value| {
        if same(&actual, expected) { Ok(()) } else { Err(format!("{what}: {actual:?} instead of {expected:?}")) }
    };
    check("type", el.type_.clone().into(), expected.get("type"))?;
    check("name", el.extra.borrow().at("id").clone().or(""), expected.get("name"))?;
    check("painted", (*visible).into(), expected.get("painted"))?;
    check("z", numbers([el.zlevel.get(), el.z.get(), el.z2.get()]), expected.get("z"))?;
    check("transform", el.transform().map(numbers).into(), expected.get("transform"))?;
    let default = match &*el.type_ {
        "tspan" => TSpan::new(Object::new()),
        "text" => ZRText::new(Object::new()),
        "image" => ZRImage::new(Object::new()),
        // Not the style that a line gets when it is created
        _ => Path::fromShape(shape::create("rect").unwrap()),
    };
    for key in STYLE_KEYS {
        let expected = expected.get("style").as_object().unwrap().get(key).cloned();
        check(key, el.styleValue(key), &expected.unwrap_or_else(|| default.styleValue(key)))?;
    }
    if !expected.get("path").is_nullish() {
        check("path", numbers(el.getUpdatedPathProxy().data.iter().copied()), expected.get("path"))?;
    }
    if let Some(shape) = expected.get("shape").as_object() {
        for (key, value) in shape.iter() {
            check(key, el.shapeValue(key), value)?;
        }
    }
    check("rect", rectArray(el.getBoundingRect()), expected.get("rect"))?;
    check("paintRect", rectArray(*paintRect), expected.get("paintRect"))?;
    check("clips", el.__clipPaths.borrow().len().into(), expected.get("clips"))
}

fn run(scene: &Value) -> Result<(), String> {
    let now = Rc::new(Cell::new(1000.0));
    let clock = now.clone();
    platform::setPlatformAPI(|p| p.getTime = Rc::new(move || clock.get()));

    let painted = Painted::default();
    let zr = ZRender::new(Box::new(RecordingPainter(painted.clone())), ZRenderInitOpt { ssr: true, ..Default::default() });
    let mut s = Scene::default();
    s.listen(&zr.handler.events, "zr");
    let mut frames = scene.get("frames").as_array().unwrap().iter();

    for (index, op) in scene.get("ops").as_array().unwrap().iter().enumerate() {
        let string = |i: usize| Str::new(op.at(i).as_str().unwrap_or(""));
        let id = string(1);
        let el = || s.els.get(&*id).unwrap_or_else(|| panic!("no {id}")).clone();
        let object = |i: usize| op.at(i).as_object().cloned().unwrap_or_default();
        let flag = |i: usize| op.at(i).truthy();
        match op.at(0).as_str().unwrap() {
            "new" => {
                let el = create(&string(2), &object(3));
                el.extra.borrow_mut().set("id", id.clone());
                s.listen(&el.events, &id);
                s.els.insert(id.to_string(), el);
                s.ids.push(id.to_string());
            }
            "add" if id.is_empty() => zr.add(&s.els[&*string(2)]),
            "add" => {
                el().add(&s.els[&*string(2)]);
            }
            "remove" if id.is_empty() => zr.remove(&s.els[&*string(2)]),
            "remove" => {
                el().remove(&s.els[&*string(2)]);
            }
            "attr" => {
                el().attr(&object(2));
            }
            "textContent" => el().setTextContent(&s.els[&*string(2)]),
            "removeTextContent" => el().removeTextContent(),
            "textGuide" => el().setTextGuideLine(&s.els[&*string(2)]),
            "clipPath" => el().setClipPath(&s.els[&*string(2)]),
            "state" => el().ensureState(&string(2), |state| *state = object(3)),
            "stateTransition" => {
                let cfg = ElementAnimateConfig { done: None, aborted: None, ..s.animation(op.at(2), &id) };
                *el().stateTransition.borrow_mut() = Some(cfg);
            }
            "useState" => el().useState(&string(2), flag(3), flag(4), false),
            "useStates" => {
                let states = op.at(2).as_array().unwrap().iter().map(|s| Str::new(s.as_str().unwrap()));
                el().useStates(&states.collect::<Vec<_>>(), flag(3), false);
            }
            "removeState" => el().removeState(&string(2)),
            "clearStates" => el().clearStates(flag(2)),
            "animateTo" => el().animateTo(&object(2), &s.animation(op.at(3), &id), None),
            "animateFrom" => el().animateFrom(&object(2), &s.animation(op.at(3), &id), None),
            "stopAnimation" => {
                el().stopAnimation(None, flag(2));
            }
            "morph" => morphPath(&el(), &s.els[&*string(2)], &s.animation(op.at(3), &string(2))),
            "combine" => {
                let from: Vec<El> =
                    op.at(1).as_array().unwrap().iter().map(|id| s.els[id.as_str().unwrap()].clone()).collect();
                let (id, cfg) = (string(2), op.at(3));
                s.morphed(combineMorph(&from, &s.els[&*id], &s.morphing(cfg, &id)), cfg, &id);
            }
            "separate" => {
                let to = op.at(2).as_array().unwrap().iter().map(|id| s.els[id.as_str().unwrap()].clone()).collect();
                let cfg = op.at(3);
                s.morphed(separateMorph(&el(), to, &s.morphing(cfg, &id)), cfg, &id);
            }
            "background" => zr.setBackgroundColor(op.at(1).clone()),
            "mouse" => {
                let name = ["mousemove", "mousedown", "mouseup", "click", "mouseout"].into_iter().find(|n| id == *n);
                let event = ZRRawEvent { zrX: op.at(2).to_number(), zrY: op.at(3).to_number(), ..Default::default() };
                zr.handler.dispatch(name.unwrap(), &event);
            }
            "frame" => {
                now.set(now.get() + op.at(1).to_number());
                zr.animation.update(false);
                zr.refreshImmediately(true);

                let expected = frames.next().unwrap();
                let context = |error: String| {
                    let before: Vec<_> =
                        scene.get("ops").as_array().unwrap()[..=index].iter().map(Value::to_json).collect();
                    format!("{}\n{error}", before.join("\n"))
                };
                let list = expected.get("list").as_array().unwrap();
                let painted = painted.borrow();
                if painted.len() != list.len() {
                    return Err(context(format!("{} elements instead of {}", painted.len(), list.len())));
                }
                for (i, (painted, expected)) in painted.iter().zip(list).enumerate() {
                    compare(painted, expected).map_err(|error| {
                        context(format!("element {i} {}: {error}", expected.get("name").to_js_string()))
                    })?;
                }
                for (id, rect) in expected.get("groups").as_object().unwrap().iter() {
                    let actual = rectArray(s.els[&**id].getBoundingRect());
                    if !same(&actual, rect) {
                        return Err(context(format!("group {id}: {actual:?} instead of {rect:?}")));
                    }
                }
                let log: Vec<Value> = s.log.borrow_mut().drain(..).map(Value::from).collect();
                if !same(&log.clone().into(), expected.get("log")) {
                    return Err(context(format!("log: {log:?}\ninstead of {:?}", expected.get("log"))));
                }
                for id in &s.ids {
                    let states = s.els[id].currentStates.borrow().iter().cloned().map(Value::from).collect::<Vec<_>>();
                    if !same(&states.clone().into(), expected.get("states").get(id)) {
                        return Err(context(format!("states of {id}: {states:?}")));
                    }
                }
            }
            other => panic!("unknown operation {other}"),
        }
    }
    Ok(())
}

/// `variable` can name the output of a run with other scenes, for example `SCENES=3000 OUT=/tmp node Oracle/dump-zrender.js`.
fn runScenes(file: &str, variable: &str) {
    let path = format!("{}/tests/fixtures/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(std::env::var(variable).unwrap_or(path)).unwrap();
    let mut errors: Vec<_> = text
        .lines()
        .enumerate()
        .filter(|(i, _)| std::env::var("ONLY").map_or(true, |only| only == i.to_string()))
        .filter_map(|(i, line)| run(&parse(line).unwrap()).err().map(|error| format!("scene {i}\n{error}")))
        .collect();
    // The simplest ones first
    errors.sort_by_key(|error| error.lines().count());
    if std::env::var("KINDS").is_ok() {
        errors.iter().for_each(|error| println!("KIND {}", error.lines().last().unwrap()));
    }
    let show = std::env::var("SHOW").map_or(3, |n| n.parse().unwrap());
    assert!(errors.is_empty(), "{} scenes differ\n\n{}", errors.len(), errors[..errors.len().min(show)].join("\n\n"));
}

#[test]
fn scenes() {
    // Used by the shapes of the scenes
    let _: (Option<Points>, Option<Points>) = (PolygonShape::default().points, PolylineShape::default().points);
    runScenes("scenes.json", "SCENES");
}

#[test]
fn morphScenes() {
    runScenes("morphScenes.json", "MORPH_SCENES");
}
