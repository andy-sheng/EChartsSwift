//! Upstream does not return for these options, so there is nothing to compare with. An app would hang.
#![allow(non_snake_case)]

use std::sync::mpsc::channel;
use std::time::Duration;

use echarts::core::{init, EChartsInitOpts, SetOptionOpts};
use jsvalue::{parse, Value};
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
        400.0
    }
    fn getHeight(&self) -> f64 {
        300.0
    }
    fn setBackgroundColor(&self, _: &Value) {}
}

fn show(option: &str) {
    let chart = init(Box::new(Painter), &Value::Null, EChartsInitOpts::default());
    chart.setOption(parse(option).unwrap(), SetOptionOpts::default());
    chart.getZr().flush();
    chart.dispose();
}

/// (A text that is no number is NaN, and "Infinity" is a number.)
fn options() -> Vec<String> {
    let nodes = r#""data": [{"name": "a", "value": 3}, {"name": "b", "value": 2}, {"name": "c", "value": 1}],
        "links": [{"source": "a", "target": "b", "value": 1}, {"source": "a", "target": "c", "value": 2}]"#;
    let series = [
        r#""type": "treemap", "squareRatio": "x""#,
        r#""type": "treemap", "top": 1e300"#,
        r#""type": "treemap", "itemStyle": {"gapWidth": 1e300}"#,
        r#""type": "sankey", "layoutIterations": 1e300"#,
        r#""type": "graph", "layout": "force", "force": {"friction": "x", "layoutAnimation": false}"#,
        r#""type": "graph", "layout": "force",
            "force": {"friction": "Infinity", "layoutAnimation": false, "repulsion": [], "edgeLength": [1]}"#,
    ];
    let mut options: Vec<String> =
        series.iter().map(|series| format!(r#"{{"animation": false, "series": [{{{series}, {nodes}}}]}}"#)).collect();
    for size in ["0", "1e-300", r#""Infinity""#, r#""x""#] {
        for value in ["5", r#""Infinity""#] {
            options.push(format!(
                r#"{{"animation": false, "xAxis": {{"type": "category", "data": ["a"]}}, "yAxis": {{}},
                    "series": [{{"type": "pictorialBar", "symbolRepeat": true, "symbolSize": {size}, "data": [{value}]}}]}}"#
            ));
        }
    }
    options
}

#[test]
fn every_layout_ends() {
    echarts::installAll();
    let running: Vec<_> = options()
        .into_iter()
        .map(|option| {
            let (done, isDone) = channel();
            let of = option.clone();
            std::thread::spawn(move || {
                echarts::installAll();
                show(&option);
                done.send(()).unwrap();
            });
            (of, isDone)
        })
        .collect();
    let hanging: Vec<_> =
        running.iter().filter(|(_, isDone)| isDone.recv_timeout(Duration::from_secs(5)).is_err()).map(|(of, _)| of).collect();
    assert!(hanging.is_empty(), "{} do not end: {hanging:#?}", hanging.len());
}
