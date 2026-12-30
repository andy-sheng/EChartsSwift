//! What a host registers or asks for and what `Oracle/charts/instance.js` cannot have, because it is a function or because
//! there is no chart.
#![allow(non_snake_case)]

use std::cell::Cell;
use std::rc::Rc;

use echarts::core::{getCoordinateSystemDimensions, init, registerLoading, Api, EChartsInitOpts, SetOptionOpts};
use echarts::loading::LoadingEffect;
use jsvalue::{obj, parse, Value};
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Group, Path};
use zrender::storage::Storage;
use zrender::PainterBase;

struct Painter;

impl PainterBase for Painter {
    fn resize(&self, _: f64, _: f64, _: f64) {}
    fn refresh(&self, _: &Storage, _: bool, _: bool) {}
    fn clear(&self) {}
    fn getWidth(&self) -> f64 {
        300.0
    }
    fn getHeight(&self) -> f64 {
        200.0
    }
    fn setBackgroundColor(&self, _: &Value) {}
}

thread_local! {
    static resized: Cell<usize> = const { Cell::new(0) };
}

fn bar(api: &Api, cfg: &Value) -> LoadingEffect {
    let group = Group::new();
    let rect = Path::new(RectShape { width: cfg.get("width").to_number(), height: api.getHeight(), ..Default::default() });
    rect.name.replace("loadingBar".into());
    group.add(&rect);
    LoadingEffect { group, resize: Rc::new(|| resized.set(resized.get() + 1)) }
}

#[test]
fn aRegisteredLoadingEffectIsShown() {
    echarts::installAll();
    registerLoading("bar", bar);
    let chart = init(Box::new(Painter), &Value::Null, EChartsInitOpts::default());
    chart.setOption(parse(r#"{"series": [{"type": "pie", "data": [1, 2]}]}"#).unwrap(), SetOptionOpts::default());
    let shown = || {
        let list = chart.getZr().storage.getDisplayList(true, false);
        let bars = list.iter().filter(|el| &**el.name.borrow() == "loadingBar");
        bars.map(|el| el.getBoundingRect().width).collect::<Vec<_>>()
    };
    assert!(shown().is_empty());

    chart.showLoading(&"bar".into(), &obj! { width: 40 }.into());
    assert_eq!(shown(), [40.0]);
    // Another one takes its place.
    chart.showLoading(&"bar".into(), &obj! { width: 50 }.into());
    assert_eq!(shown(), [50.0]);
    chart.resize(Default::default());
    assert_eq!(resized.get(), 1);
    // One that nobody has registered only hides it.
    chart.showLoading(&"unknown".into(), &Value::Undefined);
    assert!(shown().is_empty());
}

#[test]
fn theDimensionsOfACoordinateSystem() {
    echarts::installAll();
    let dimensions = |type_: &str| getCoordinateSystemDimensions(type_).map(|dimensions| Value::from(dimensions).to_json());
    assert_eq!(dimensions("cartesian2d").unwrap(), r#"["x","y"]"#);
    assert_eq!(dimensions("polar").unwrap(), r#"["radius","angle"]"#);
    assert_eq!(dimensions("calendar").unwrap(), r#"[{"name":"time","type":"time"},"value"]"#);
    assert!(dimensions("unknown").is_none());
}
