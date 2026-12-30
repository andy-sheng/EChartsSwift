//! What cannot be compared with upstream, because it throws: here the chart goes on.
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

fn chart(option: Value) -> Rc<ECharts> {
    echarts::installAll();
    let chart = init(Box::new(Painter), &Value::Null, EChartsInitOpts::default());
    chart.setOption(option, SetOptionOpts::default());
    chart.getZr().flush();
    chart
}

fn append(chart: &ECharts, data: Value) {
    chart.appendData(&obj! { seriesIndex: 0.0, data: data }.into());
    // The next frame paints it.
    for _ in 0..3 {
        chart.getZr().animation.update(false);
    }
}

fn count(chart: &ECharts) -> usize {
    chart.getModel().unwrap().getSeriesByIndex(0).unwrap().getData().count()
}

/// The layout of these series needs all data, and is not made again before the next update. Upstream throws for some.
#[test]
fn aSeriesWithoutIncrementalLayoutWaitsForTheNextUpdate() {
    let options = [
        r#"{"xAxis": {"data": ["a", "b", "c"]}, "yAxis": {}, "series": [{"type": "boxplot", "encode": {"x": 0, "y": [1, 2, 3, 4, 5]},
            "data": [[0, 1, 2, 3, 4, 5]]}]}"#,
        r#"{"parallelAxis": [{"dim": 0}, {"dim": 1}], "series": [{"type": "parallel", "data": [[1, 2]]}]}"#,
        r#"{"series": [{"type": "funnel", "data": [{"name": "a", "value": 1}]}]}"#,
        r#"{"radar": {"indicator": [{}, {}]}, "series": [{"type": "radar", "data": [[1, 2]]}]}"#,
        r#"{"series": [{"type": "gauge", "data": [1]}]}"#,
        r#"{"singleAxis": {}, "series": [{"type": "themeRiver", "data": [[1, 2, "a"]]}]}"#,
        r#"{"xAxis": {"data": ["a", "b"]}, "yAxis": {}, "series": [{"type": "pictorialBar", "symbol": "rect", "data": [1]}]}"#,
        r#"{"series": [{"type": "sunburst", "data": [{"name": "a", "value": 1}]}]}"#,
        r#"{"series": [{"type": "treemap", "data": [{"name": "a", "value": 1}]}]}"#,
        r#"{"series": [{"type": "tree", "data": [{"name": "a", "value": 1}]}]}"#,
        r#"{"series": [{"type": "sankey", "data": [{"name": "a"}, {"name": "b"}], "links": [{"source": "a", "target": "b", "value": 1}]}]}"#,
        r#"{"series": [{"type": "graph", "layout": "circular", "data": [{"name": "a"}, {"name": "b"}]}]}"#,
        r#"{"series": [{"type": "chord", "data": [{"name": "a"}, {"name": "b"}], "links": [{"source": "a", "target": "b", "value": 1}]}]}"#,
    ];
    for option in options {
        let chart = chart(parse(option).unwrap());
        append(&chart, parse(r#"[[1, 2, 3, 4, 5, 6], {"name": "c", "value": 3}, null, "x"]"#).unwrap());
        append(&chart, Value::Native(Rc::new(vec![1.0, 2.0, 3.0])));
        append(&chart, "no list".into());
        // The next update handles all data again.
        chart.setOption(parse(r#"{"title": {"text": "title"}}"#).unwrap(), SetOptionOpts::default());
        chart.getZr().flush();
        chart.dispose();
    }
}

#[test]
fn theRowsOfADatasetInRowsAreNotExtended() {
    let chart = chart(
        parse(
            r#"{"xAxis": {}, "yAxis": {}, "dataset": {"source": [[1, 2, 3], [4, 5, 6]]},
                "series": [{"type": "scatter", "seriesLayoutBy": "row"}]}"#,
        )
        .unwrap(),
    );
    assert_eq!(count(&chart), 3);
    append(&chart, parse("[[7, 8]]").unwrap());
    assert_eq!(count(&chart), 3);
}

/// Upstream refuses it only in its development build.
#[test]
fn aListOfNumbersIsAppendedToATypedArray() {
    let data = |list: &[f64]| Value::Native(Rc::new(list.to_vec()));
    let series = obj! { type: "scatter", dimensions: parse(r#"["x", "y"]"#).unwrap(), data: data(&[1.0, 2.0, 3.0, 4.0]) };
    let chart = chart(obj! { xAxis: obj! {}, yAxis: obj! {}, series: vec![Value::from(series)] }.into());
    append(&chart, parse("[5, 6]").unwrap());
    append(&chart, data(&[7.0, 8.0, 9.0, 10.0]));
    append(&chart, parse(r#"{"x": 1}"#).unwrap());
    assert_eq!(count(&chart), 5);
    let data = chart.getModel().unwrap().getSeriesByIndex(0).unwrap().getData();
    assert_eq!((data.get("x", 4), data.get("y", 2)), (9.0, 6.0));
}
