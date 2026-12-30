//! What a chart shows if a part of its option makes no sense. Upstream throws for most of these options, or confuses the
//! items behind that part, so that there is nothing to compare with. Here only that part is missing.
//!
//! `malformed_options.rs` of `drawlist` has many more such options, but only looks at whether the chart goes on.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use echarts::core::{DispatchActionOpt, ECharts, SetOptionOpts};
use echarts::util::innerStore::getECData;
use jsvalue::{obj, parse, Value};
use zrender::handler::ZRRawEvent;
use zrender::El;

fn chartWith(option: &str) -> Rc<ECharts> {
    let chart = common::chart(400.0, 300.0);
    set(&chart, option);
    chart
}

fn set(chart: &ECharts, option: &str) {
    let mut option = parse(option).unwrap();
    option.object_mut().unwrap().set("animation", false);
    chart.setOption(option, SetOptionOpts::default());
}

/// The elements that belong to an item of the data
fn itemsOf(chart: &ECharts, seriesIndex: usize) -> Vec<(usize, El)> {
    let list = chart.getZr().storage.getDisplayList(true, false);
    let item = |el: &El| {
        let data = getECData(el).borrow().clone();
        (data.seriesIndex == Some(seriesIndex)).then_some((data.dataIndex?, el.clone()))
    };
    list.iter().filter_map(item).collect()
}

fn indicesOf(chart: &ECharts, seriesIndex: usize) -> Vec<usize> {
    itemsOf(chart, seriesIndex).into_iter().map(|(dataIndex, _)| dataIndex).collect()
}

fn click(chart: &ECharts, el: &El) -> Value {
    let clicked = Rc::new(RefCell::new(Value::Null));
    let sink = clicked.clone();
    chart.on("click", Value::Null, move |params| *sink.borrow_mut() = params.clone());
    let mut rect = el.getBoundingRect();
    rect.applyTransform(el.getComputedTransform().as_ref());
    let [x, y] = [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0];
    for name in ["mousemove", "mousedown", "mouseup", "click"] {
        chart.getZr().handler.dispatch(name, &ZRRawEvent { zrX: x, zrY: y, which: 1, ..Default::default() });
    }
    clicked.take()
}

/// Like the series of an extension that is not there. Upstream takes the series behind it for the one before.
#[test]
fn aSeriesOfAnUnknownType() {
    let chart = chartWith(
        r#"{"xAxis": {"data": ["a", "b"]}, "yAxis": {}, "series": [
            {"type": "wordCloud", "data": [1]},
            {"type": "bar", "name": "first", "data": [1, 2]},
            {"type": "bar", "name": "second", "data": [3, 4]}]}"#,
    );
    let params = click(&chart, &itemsOf(&chart, 1)[1].1);
    assert_eq!(params.get("seriesIndex"), &Value::from(1.0));
    assert_eq!(params.get("seriesName"), &Value::from("first"));
    assert_eq!(params.get("value"), &Value::from(2.0));

    // The next option is also for the same series.
    set(&chart, r#"{"series": [{"type": "wordCloud"}, {}, {"data": [5]}]}"#);
    assert_eq!(indicesOf(&chart, 1), [0, 1]);
    assert_eq!(indicesOf(&chart, 2), [0]);
    assert_eq!(chart.getOption().get("series").at(2).get("name"), &Value::from("second"));
}

#[test]
fn aNodeWithATakenName() {
    let chart = chartWith(
        r#"{"series": [{"type": "graph", "data": [
            {"name": "a", "x": 0, "y": 0}, {"name": "a", "x": 5, "y": 5}, {"name": "b", "x": 10, "y": 10}],
            "links": [{"source": "a", "target": "b"}]}]}"#,
    );
    let data = chart.getOption().get("series").at(0).get("data").clone();
    assert_eq!(data.as_array().unwrap().len(), 3);
    // Two nodes and the edge between them
    let mut items = indicesOf(&chart, 0);
    items.sort();
    assert_eq!(items, [0, 0, 1]);
    let last = itemsOf(&chart, 0).pop().unwrap().1;
    assert_eq!(click(&chart, &last).get("name"), &Value::from("b"));
}

/// Upstream throws, so that nothing of the chart is painted.
#[test]
fn aSankeyWithACycle() {
    let chart = chartWith(
        r#"{"series": [{"type": "sankey", "data": [{"name": "a"}, {"name": "b"}],
            "links": [{"source": "a", "target": "b", "value": 1}, {"source": "b", "target": "a", "value": 1}]},
            {"type": "pie", "data": [1, 2]}]}"#,
    );
    assert_eq!(itemsOf(&chart, 0).len(), 0);
    assert!(indicesOf(&chart, 1).contains(&1));
    set(&chart, r#"{"series": [{"links": [{"source": "a", "target": "b", "value": 1}]}]}"#);
    assert!(itemsOf(&chart, 0).len() >= 3);
}

#[test]
fn aHeatmapWithoutCategories() {
    let chart = chartWith(
        r#"{"xAxis": {}, "yAxis": {}, "visualMap": {"max": 5}, "series": [
            {"type": "heatmap", "data": [[1, 1, 1]]}, {"type": "scatter", "data": [[1, 1]]}]}"#,
    );
    assert_eq!(itemsOf(&chart, 0).len(), 0);
    assert_eq!(indicesOf(&chart, 1), [0]);
}

/// Two lines, and one that says that it has more points than there are
#[test]
fn flatLinesWithoutAnEnd() {
    let option = r#"{"xAxis": {}, "yAxis": {}, "series": [{"type": "lines", "coordinateSystem": "cartesian2d",
        "polyline": true, "data": [2, 1, 1, 2, 2, 2, 3, 3, 4, 4, 9, 5, 5, 6, 6]}]}"#;
    let mut items = indicesOf(&chartWith(option), 0);
    items.dedup();
    assert_eq!(items, [0, 1]);
}

/// Upstream removes the bar with its last symbol, and never without any.
#[test]
fn aPictorialBarWithoutSymbols() {
    let chart = chartWith(
        r#"{"xAxis": {"data": ["a", "b"]}, "yAxis": {"max": 10}, "series": [
            {"type": "pictorialBar", "symbolRepeat": true, "symbolSize": 10, "data": [5, 0]}]}"#,
    );
    let bars = |chart: &ECharts| {
        let mut items = indicesOf(chart, 0);
        items.sort();
        items.dedup();
        items
    };
    assert_eq!(bars(&chart), [0, 1]);
    set(&chart, r#"{"series": [{"data": [5]}]}"#);
    assert_eq!(bars(&chart), [0]);
}

/// Upstream divides by the size of the labels, which moves them and the grid to NaN.
#[test]
fn labelsOfABreakWithoutText() {
    let option = |formatter: &'static str| {
        let mut option = parse(
            r#"{"xAxis": {"type": "value", "max": 100, "breaks": [{"start": 20, "end": 60, "gap": 0}], "axisLabel": {}},
                "yAxis": {}, "series": [{"type": "line", "data": [[0, 1], [100, 2]]}]}"#,
        )
        .unwrap();
        let axisLabel = obj! { formatter: Value::func(move |_| formatter.into()) };
        option.object_mut().unwrap().get_mut("xAxis").and_then(Value::object_mut).unwrap().set("axisLabel", axisLabel);
        option
    };
    for formatter in ["", "text"] {
        let chart = common::chart(400.0, 300.0);
        chart.setOption(option(formatter), SetOptionOpts::default());
        for el in chart.getZr().storage.getDisplayList(true, false).iter() {
            let transform = el.getComputedTransform().unwrap_or_default();
            assert!(transform.iter().all(|number| number.is_finite()), "{formatter:?}: {transform:?}");
        }
    }
}

/// Two datasets that read from each other are empty. Upstream looks for the first one until the stack is full.
#[test]
fn datasetsThatReadFromEachOther() {
    let chart = chartWith(
        r#"{"dataset": [
            {"fromDatasetIndex": 1, "transform": {"type": "sort", "config": {"dimension": 0, "order": "asc"}}},
            {"fromDatasetIndex": 0, "transform": {"type": "sort", "config": {"dimension": 0, "order": "asc"}}},
            {"source": [["a", 1], ["b", 2]]}],
            "xAxis": {"type": "category"}, "yAxis": {}, "series": [{"type": "bar"}, {"type": "bar", "datasetIndex": 2}]}"#,
    );
    assert_eq!(itemsOf(&chart, 0).len(), 0);
    assert_eq!(indicesOf(&chart, 1), [0, 1]);
}

/// The virtual root that upstream puts above the data has no element that a user could expand again.
#[test]
fn theVirtualRootOfATree() {
    let chart = chartWith(r#"{"series": [{"type": "tree", "data": [{"name": "a", "children": [{"name": "b"}]}]}]}"#);
    let before = indicesOf(&chart, 0);
    let action = obj! { type: "treeExpandAndCollapse", seriesIndex: 0, dataIndex: 0 };
    chart.dispatchAction(action.into(), DispatchActionOpt { flush: true, ..Default::default() });
    assert_eq!(indicesOf(&chart, 0), before);
}

/// A break whose start or end is no finite number, or 0 on a log axis. Upstream goes on with NaN.
#[test]
fn aBreakWithoutAStart() {
    let xOf = |axis: &str, breaks: Value| {
        let mut option = parse(&format!(
            r#"{{"xAxis": {{"type": "{axis}"}}, "yAxis": {{}}, "series": [{{"type": "line", "data": [[1, 1], [100, 2]]}}]}}"#
        ))
        .unwrap();
        option.object_mut().unwrap().get_mut("xAxis").and_then(Value::object_mut).unwrap().set("breaks", breaks);
        let chart = common::chart(400.0, 300.0);
        chart.setOption(option, SetOptionOpts::default());
        [1.0, 100.0].map(|x| chart.convertToPixel(&"xAxis".into(), &x.into(), &Value::Undefined).to_number())
    };
    for axis in ["value", "log", "time"] {
        let expected = xOf(axis, Value::Null);
        assert!(expected[0] < expected[1]);
        let numbers = [Value::from(f64::NAN), f64::NEG_INFINITY.into(), "x".into(), Value::Null];
        let mut starts = numbers.to_vec();
        if axis == "log" {
            starts.extend([Value::from(0.0), Value::from(-5.0)]);
        }
        for start in starts {
            let breaks = Value::from(vec![Value::from(obj! { start: start.clone(), end: 60, gap: 0 })]);
            assert_eq!(xOf(axis, breaks), expected, "{axis} from {start:?}");
        }
        for end in [Value::from(f64::NAN), "x".into(), Value::Null] {
            let breaks = Value::from(vec![Value::from(obj! { start: 20, end: end.clone(), gap: 0 })]);
            assert_eq!(xOf(axis, breaks), expected, "{axis} to {end:?}");
        }
    }
}

/// Upstream throws while it draws the lines between the months.
#[test]
fn aCalendarWithAnInvalidFirstDay() {
    let pathsOf = |firstDay: &str| {
        let chart = chartWith(&format!(r#"{{"calendar": {{"range": "2020-02", "dayLabel": {{"firstDay": {firstDay}}}}}}}"#));
        let list = chart.getZr().storage.getDisplayList(true, false);
        list.iter().map(|el| (el.getBoundingRect(), el.getComputedTransform())).collect::<Vec<_>>()
    };
    let expected = pathsOf("0");
    assert!(expected.len() > 40);
    assert_eq!(pathsOf("\"Monday\""), expected);
}
