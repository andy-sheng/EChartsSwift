//! What the recorded cases of `Oracle/charts/universalTransition.js` cannot show: options for which upstream throws, and
//! what is left of a chart.
#![allow(non_snake_case)]

use std::rc::Rc;

use echarts::core::{init, ECharts, EChartsInitOpts, SetOptionOpts};
use jsvalue::{obj, parse, Value};
use zrender::storage::Storage;
use zrender::PainterBase;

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

fn chart() -> Rc<ECharts> {
    echarts::installAll();
    init(Box::new(Painter), &Value::Null, EChartsInitOpts::default())
}

fn show(chart: &ECharts, option: Value, transition: &str) {
    let opts = SetOptionOpts { notMerge: true, transition: parse(transition).unwrap(), ..Default::default() };
    chart.setOption(option, opts);
}

fn bars(id: &str, universalTransition: &str) -> Value {
    let series = format!(
        r#"{{"type": "bar", "id": "{id}", "data": [3, 5, 2], "universalTransition": {universalTransition}}}"#
    );
    parse(&format!(r#"{{"xAxis": {{"data": ["a", "b", "c"]}}, "yAxis": {{}}, "series": [{series}]}}"#)).unwrap()
}

/// The elements that change now
fn animated(chart: &ECharts) -> usize {
    let mut count = 0;
    chart.getZr().storage.traverse(&mut |el| {
        count += !el.animators.borrow().is_empty() as usize;
        false
    });
    count
}

#[test]
fn aKeyWithoutAnOldSeries() {
    let chart = chart();
    show(&chart, bars("one", "true"), "null");
    show(&chart, bars("two", r#"{"enabled": true, "seriesKey": ["one", "nothing"]}"#), "null");
    assert!(animated(&chart) >= 3, "the bars of `one` become those of `two`");
}

#[test]
fn strangeOptions() {
    let chart = chart();
    show(&chart, bars("one", "true"), "null");
    let options = [
        ("3", "null"), (r#"{"enabled": true, "seriesKey": []}"#, "null"), (r#"{"enabled": true, "seriesKey": [null, 1]}"#, "null"),
        (r#"{"enabled": true, "seriesKey": 5, "delay": 3, "divideShape": "x"}"#, "null"), ("true", "3"), ("true", r#"[null, {}]"#),
        ("true", r#"{"from": [null, 1], "to": {"seriesIndex": "0"}}"#), ("false", r#"{"from": {"seriesIndex": 0}, "to": {"seriesIndex": 0}}"#),
    ];
    for (universalTransition, transition) in options {
        show(&chart, bars("one", universalTransition), transition);
        chart.getZr().flush();
    }
}

/// More than 10000 items are not saved for a transition.
#[test]
fn manyItems() {
    let data: Vec<Value> = (0..10_001).map(|i| vec![Value::from(i as f64), 1.0.into()].into()).collect();
    let series = obj! { type: "scatter", id: "many", data: data, universalTransition: true };
    let many = obj! { xAxis: obj! {}, yAxis: obj! {}, series: vec![Value::from(series)], animationThreshold: 1e5 };
    let chart = chart();
    show(&chart, bars("many", "true"), "null");
    show(&chart, many.into(), "null");
    show(&chart, bars("many", "true"), "null");
}

/// The data and the elements of the last update are kept for the next transition, but not longer than the chart.
#[test]
fn aDisposedChartIsFreed() {
    let chart = chart();
    show(&chart, bars("one", "true"), "null");
    show(&chart, bars("one", "true"), "null");
    let ecModel = chart.getModel().unwrap();
    let series = Rc::downgrade(&ecModel.getSeriesByIndex(0).unwrap());
    let el = Rc::downgrade(&series.upgrade().unwrap().getData().getItemGraphicEl(0).unwrap());
    drop(ecModel);
    chart.dispose();
    drop(chart);
    assert!(series.upgrade().is_none(), "the series");
    assert!(el.upgrade().is_none(), "the element");
}
