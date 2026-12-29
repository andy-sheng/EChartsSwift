//! A chart that is gone leaves nothing behind, and neither does an option that is replaced.

use std::rc::{Rc, Weak};

use echarts::core::{init, ECharts, EChartsInitOpts, SetOptionOpts};
use echarts::data::SeriesData;
use echarts::model::{ComponentModel, GlobalModel};
use jsvalue::Value;
use zrender::core::platform;
use zrender::Element;

/// A chart with the option, set twice, after its animations
fn show(option: &Value) -> Rc<ECharts> {
    let time = Rc::new(std::cell::Cell::new(0.0));
    let now = time.clone();
    platform::setPlatformAPI(move |p| {
        p.getTime = Rc::new(move || {
            now.set(now.get() + 16.0);
            now.get()
        })
    });
    let painter = drawlist::DrawListPainter::new(400.0, 300.0, 1.0, |_| {});
    let chart = init(Box::new(painter), &Value::Undefined, EChartsInitOpts::default());
    set(&chart, option, false);
    set(&chart, option, false);
    chart
}

fn set(chart: &ECharts, option: &Value, notMerge: bool) {
    chart.setOption(option.clone(), SetOptionOpts { notMerge, ..Default::default() });
    flush(chart);
}

fn flush(chart: &ECharts) {
    for _ in 0..100 {
        chart.getZr().flush();
    }
}

fn elements(chart: &ECharts) -> Vec<Weak<Element>> {
    let mut elements = Vec::new();
    for root in chart.getZr().storage.getRoots().iter() {
        elements.push(Rc::downgrade(root));
        root.traverse(&mut |el| {
            elements.push(Rc::downgrade(el));
            false
        });
    }
    elements
}

/// The models of an option, and the data of an update
struct Models(Weak<GlobalModel>, Vec<(String, Weak<ComponentModel>)>, Vec<Weak<SeriesData>>);

fn models(chart: &ECharts) -> Models {
    let ecModel = chart.getModel().expect("an option is set");
    let mut components = Vec::new();
    ecModel.eachComponentOfAll(|type_, model, _| components.push((type_.to_string(), Rc::downgrade(model))));
    let data = ecModel.getSeries().iter().map(|series| Rc::downgrade(&series.getData())).collect();
    Models(Rc::downgrade(&ecModel), components, data)
}

fn left<T>(list: &[Weak<T>]) -> usize {
    list.iter().filter(|weak| weak.strong_count() > 0).count()
}

/// Runs `check` with each option. It returns what is left, or an empty text.
fn each(check: impl Fn(&Value) -> String) {
    echarts::installAll();
    let square = r#"{"type": "FeatureCollection", "features": [{"type": "Feature", "properties": {"name": "s"},
        "geometry": {"type": "Polygon", "coordinates": [[[0, 0], [9, 0], [9, 9], [0, 0]]]}}]}"#;
    echarts::core::registerMap("square", &jsvalue::parse(square).unwrap(), &Value::Undefined);
    let mut failed = Vec::new();
    for (name, option) in options() {
        let left = check(&option);
        if !left.is_empty() {
            failed.push(format!("{name}: {left}"));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

fn options() -> Vec<(&'static str, Value)> {
    let axes = r#""xAxis": {"data": ["a", "b"]}, "yAxis": {}"#;
    let options = [
        ("empty", "{}".to_string()),
        ("title", r#"{"title": {"text": "a"}}"#.to_string()),
        ("axes", format!("{{{axes}}}")),
        ("bar", format!(r#"{{{axes}, "series": {{"type": "bar", "data": [1, 2]}}}}"#)),
        ("line", format!(r#"{{{axes}, "series": {{"type": "line", "data": [1, 2]}}}}"#)),
        ("pie", r#"{"series": {"type": "pie", "data": [1, 2]}}"#.to_string()),
        ("scatter", format!(r#"{{{axes}, "series": {{"type": "scatter", "data": [1, 2]}}}}"#)),
        ("effectScatter", format!(r#"{{{axes}, "series": {{"type": "effectScatter", "data": [1, 2]}}}}"#)),
        ("candlestick", format!(r#"{{{axes}, "series": {{"type": "candlestick", "data": [[1, 2, 0, 3]]}}}}"#)),
        ("boxplot", format!(r#"{{{axes}, "series": {{"type": "boxplot", "data": [[1, 2, 3, 4, 5]]}}}}"#)),
        ("pictorialBar", format!(r#"{{{axes}, "series": {{"type": "pictorialBar", "data": [1, 2]}}}}"#)),
        ("heatmap", r#"{"xAxis": {"data": ["a"]}, "yAxis": {"data": ["b"]}, "visualMap": {"max": 3},
            "series": {"type": "heatmap", "data": [[0, 0, 1]]}}"#.to_string()),
        ("funnel", r#"{"series": {"type": "funnel", "data": [1, 2]}}"#.to_string()),
        ("gauge", r#"{"series": {"type": "gauge", "data": [1]}}"#.to_string()),
        ("radar", r#"{"radar": {"indicator": [{"name": "a"}, {"name": "b"}, {"name": "c"}]},
            "series": {"type": "radar", "data": [[1, 2, 3]]}}"#.to_string()),
        ("tree", r#"{"series": {"type": "tree", "data": [{"name": "a", "children": [{"name": "b"}]}]}}"#.to_string()),
        ("treemap", r#"{"series": {"type": "treemap", "data": [{"name": "a", "value": 1}]}}"#.to_string()),
        ("sunburst", r#"{"series": {"type": "sunburst", "data": [{"name": "a", "value": 1}]}}"#.to_string()),
        ("graph", r#"{"series": {"type": "graph", "layout": "circular", "data": [{"name": "a"}, {"name": "b"}],
            "links": [{"source": "a", "target": "b"}]}}"#.to_string()),
        ("chord", r#"{"series": {"type": "chord", "data": [{"name": "a"}, {"name": "b"}],
            "links": [{"source": "a", "target": "b", "value": 1}]}}"#.to_string()),
        ("sankey", r#"{"series": {"type": "sankey", "data": [{"name": "a"}, {"name": "b"}],
            "links": [{"source": "a", "target": "b", "value": 1}]}}"#.to_string()),
        ("parallel", r#"{"parallelAxis": [{"dim": 0}, {"dim": 1}], "series": {"type": "parallel", "data": [[1, 2]]}}"#.to_string()),
        ("themeRiver", r#"{"singleAxis": {"type": "time"},
            "series": {"type": "themeRiver", "data": [["2020/01/01", 1, "a"], ["2020/01/02", 2, "a"]]}}"#.to_string()),
        ("lines", r#"{"xAxis": {}, "yAxis": {}, "series": {"type": "lines", "coordinateSystem": "cartesian2d",
            "data": [{"coords": [[1, 2], [3, 4]]}]}}"#.to_string()),
        ("polar", r#"{"polar": {}, "angleAxis": {}, "radiusAxis": {"data": ["a"]},
            "series": {"type": "bar", "coordinateSystem": "polar", "data": [1]}}"#.to_string()),
        ("calendar", r#"{"calendar": {"range": "2020-01"},
            "series": {"type": "scatter", "coordinateSystem": "calendar", "data": [["2020-01-02", 1]]}}"#.to_string()),
        ("matrix", r#"{"matrix": {"x": {"data": ["a"]}, "y": {"data": ["b"]}},
            "series": {"type": "scatter", "coordinateSystem": "matrix", "data": [["a", "b", 1]]}}"#.to_string()),
        ("dataZoom", format!(r#"{{{axes}, "dataZoom": [{{"type": "slider"}}, {{"type": "inside"}}],
            "series": {{"type": "bar", "data": [1, 2]}}}}"#)),
        ("visualMap", format!(r#"{{{axes}, "visualMap": [{{"max": 3}}, {{"type": "piecewise", "max": 3}}],
            "series": {{"type": "bar", "data": [1, 2]}}}}"#)),
        ("toolbox, brush", format!(r#"{{{axes}, "toolbox": {{"feature": {{"saveAsImage": {{}}, "restore": {{}},
            "dataZoom": {{}}, "dataView": {{}}, "magicType": {{"type": ["line", "bar"]}}}}}}, "brush": {{"toolbox": ["rect"]}},
            "series": {{"type": "bar", "data": [1, 2]}}}}"#)),
        ("markers", format!(r#"{{{axes}, "series": {{"type": "line", "data": [1, 2],
            "markPoint": {{"data": [{{"type": "max"}}]}}, "markLine": {{"data": [{{"type": "average"}}]}},
            "markArea": {{"data": [[{{"xAxis": "a"}}, {{"xAxis": "b"}}]]}}}}}}"#)),
        ("timeline", format!(r#"{{"baseOption": {{"timeline": {{"data": ["a", "b"]}}, {axes}, "series": {{"type": "bar"}}}},
            "options": [{{"series": {{"data": [1]}}}}, {{"series": {{"data": [2]}}}}]}}"#)),
        ("graphic", r#"{"graphic": [{"type": "text", "style": {"text": "a"}, "onclick": 1}]}"#.to_string()),
        ("aria, scrolling legend", r#"{"aria": {"enabled": true}, "legend": {"type": "scroll"},
            "series": {"type": "pie", "data": [{"name": "a", "value": 1}, {"name": "b", "value": 2}]}}"#.to_string()),
        ("geo, map", r#"{"geo": {"map": "square", "roam": true}, "series": [{"type": "map", "map": "square", "data": []},
            {"type": "map", "geoIndex": 0, "data": [{"name": "s", "value": 1}]}]}"#.to_string()),
        ("custom", format!(r#"{{{axes}, "series": {{"type": "custom", "data": [1, 2]}}}}"#)),
        ("legend", format!(r#"{{{axes}, "legend": {{}}, "series": {{"name": "s", "type": "bar", "data": [1, 2]}}}}"#)),
        ("tooltip", format!(r#"{{{axes}, "tooltip": {{}}, "series": {{"name": "s", "type": "bar", "data": [1, 2]}}}}"#)),
    ];
    let value = |(name, option): (_, String)| {
        let mut option = jsvalue::parse(&option).unwrap();
        if name == "custom" {
            let series = option.object_mut().unwrap().get_mut("series").unwrap();
            series.object_mut().unwrap().set("renderItem", Value::func(|_| {
                jsvalue::parse(r#"{"type": "rect", "shape": {"width": 10, "height": 10}}"#).unwrap()
            }));
        }
        (name, option)
    };
    options.into_iter().map(value).collect()
}

#[test]
fn a_chart_that_is_gone_leaves_nothing_behind() {
    each(|option| {
        let chart = show(option);
        let zr = Rc::downgrade(chart.getZr());
        let elements = elements(&chart);
        chart.dispose();
        drop(chart);
        let left = left(&elements);
        if left == 0 && zr.strong_count() == 0 {
            return String::new();
        }
        format!("{left} of {} elements, {} zr", elements.len(), zr.strong_count())
    });
}

/// `change` replaces the option of the chart: the models and the elements of the old one are gone.
fn replaced(change: impl Fn(&ECharts, &Value)) {
    each(|option| {
        let chart = show(option);
        let Models(ecModel, components, data) = models(&chart);
        let elements = elements(&chart);
        assert!(ecModel.strong_count() > 0 && left(&data) == data.len() && left(&elements) == elements.len());
        change(&chart, option);
        let kept: Vec<_> = components.iter().filter(|(_, model)| model.strong_count() > 0).map(|(type_, _)| type_).collect();
        let result = if kept.is_empty() && ecModel.strong_count() + left(&data) + left(&elements) == 0 {
            String::new()
        } else {
            let [data, elements] = [left(&data), left(&elements)];
            format!("{} global models, components {kept:?}, {data} data, {elements} elements", ecModel.strong_count())
        };
        chart.dispose();
        result
    });
}

#[test]
fn a_cleared_chart_keeps_nothing_of_the_old_option() {
    replaced(|chart, _| {
        chart.clear();
        flush(chart);
    });
}

#[test]
fn an_option_that_is_not_merged_replaces_the_old_one() {
    replaced(|chart, option| {
        for _ in 0..3 {
            set(chart, &jsvalue::parse(r#"{"series": []}"#).unwrap(), true);
        }
        set(chart, option, true);
    });
}

/// A chart that gets new data all the time does not grow.
#[test]
fn a_merge_releases_the_data_of_the_update_before() {
    each(|option| {
        let chart = show(option);
        let Models(_, _, data) = models(&chart);
        let count = elements(&chart).len();
        for _ in 0..3 {
            set(&chart, option, false);
        }
        let result = match (left(&data), elements(&chart).len()) {
            (0, now) if now == count => String::new(),
            (data, now) => format!("{data} data, {now} elements instead of {count}"),
        };
        chart.dispose();
        result
    });
}
