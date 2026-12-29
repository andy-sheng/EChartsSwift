//! A series that is rendered in parts ends with the same picture as one that is rendered at once, and a frame only has
//! what is new.

mod common;

use common::Host;
use drawlist::DrawListPainter;
use echarts::core::{init, ECharts, EChartsInitOpts, SetOptionOpts};
use jsvalue::{parse, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use zrender::core::platform;

type Frames = Rc<RefCell<Vec<Vec<u32>>>>;

/// The chart after its last part. Every reading of the time takes longer than a frame, so each frame makes one step.
fn chart(option: &str) -> (Rc<ECharts>, Frames) {
    chart_with(option, 0.0)
}

/// `painting`: how long a frame takes to paint, in milliseconds
fn chart_with(option: &str, painting: f64) -> (Rc<ECharts>, Frames) {
    echarts::installAll();
    let now = Rc::new(Cell::new(0.0));
    let clock = now.clone();
    platform::setPlatformAPI(|p| p.getTime = Rc::new(move || clock.replace(clock.get() + 16.0)));
    let frames = Frames::default();
    let sink = frames.clone();
    let painter = DrawListPainter::new(400.0, 300.0, 2.0, move |frame| {
        now.set(now.get() + painting);
        sink.borrow_mut().push(frame.to_vec());
    });
    let chart = init(Box::new(painter), &Value::Undefined, EChartsInitOpts::default());
    let finished = Rc::new(Cell::new(false));
    let done = finished.clone();
    chart.on("finished", Value::Undefined, move |_| done.set(true));
    let option = format!(r#"{{"animation": false, {option}}}"#);
    chart.setOption(parse(&option).unwrap(), SetOptionOpts::default());
    for _ in 0..1000 {
        chart.getZr().animation.update(false);
        if finished.get() {
            return (chart, frames);
        }
    }
    panic!("the chart does not finish");
}

/// Each figure of the picture with everything that it is painted with. A path is the sum of its figures, so it does not
/// matter in how many parts it came. The figures are sorted, because the parts of a series can have another order.
fn figures(log: &[String]) -> Vec<String> {
    let mut figures = Vec::new();
    let mut states = vec![(String::new(), String::new())];
    let ops = log.iter().flat_map(|line| {
        let line = line.strip_prefix("surface [").and_then(|line| line.strip_suffix(']')).unwrap_or(line);
        line.split("; ")
    });
    for op in ops {
        let (name, rest) = op.split_once(' ').unwrap_or((op, ""));
        match name {
            "save" => states.push(states.last().unwrap().clone()),
            "restore" => {
                // The host keeps the paint, see format.rs.
                let paint = states.pop().unwrap().1;
                states.last_mut().unwrap().1 = paint;
            }
            "fade" => {}
            "color" | "line" => {
                let paint = &mut states.last_mut().unwrap().1;
                let others: Vec<&str> = paint.split(", ").filter(|part| !part.starts_with(name)).collect();
                *paint = format!("{}, {op}", others.join(", "));
            }
            "fill" | "stroke" => {
                let (state, paint) = states.last().unwrap();
                let used = |part: &&str| name == "stroke" || !part.starts_with("line");
                let mut paint: Vec<&str> = paint.split(", ").filter(used).collect();
                paint.sort_unstable();
                figures.extend(rest.split('M').skip(1).map(|figure| format!("{state} {paint:?} {name} {figure}")));
            }
            "rects" => {
                let (size, places) = rest.split_once(" at ").unwrap_or(("", rest.trim_end_matches(" compound")));
                let places: Vec<&str> = places.split(' ').collect();
                let state = states.last().unwrap();
                let count = if size.is_empty() { 4 } else { 2 };
                figures.extend(places.chunks(count).map(|place| format!("{state:?} {size} {place:?}")));
            }
            "text" | "image" => figures.push(format!("{:?} {op}", states.last().unwrap())),
            _ => {
                let state = &mut states.last_mut().unwrap().0;
                *state = format!("{state} {op}");
            }
        }
    }
    figures.sort_unstable();
    figures
}

fn list(count: usize, item: impl Fn(usize) -> String) -> String {
    format!("[{}]", (0..count).map(item).collect::<Vec<_>>().join(", "))
}

const GRID: &str = r#""xAxis": {"type": "value", "min": 0, "max": 100}, "yAxis": {"min": 0, "max": 100}"#;

/// The options of charts with 400 data in a series, with a place for the progressive ones
fn options() -> Vec<(&'static str, String)> {
    let point = |i: usize| format!("[{}, {}]", i % 100, i * 7 % 97);
    let points = list(400, point);
    let segments = list(400, |i| format!(r#"{{"coords": [{}, {}]}}"#, point(i), point(i + 3)));
    let candles = list(400, |i| format!("[{}, {}, {}, {}]", 40 + i % 9, 40 + i % 7, 30 - i % 5, 60 + i % 11));
    let cells = list(400, |i| format!("[{}, {}, {}]", i % 20, i / 20, i % 100));

    let series = |options: &str, data: &str| format!(r#"{{{options}, PROGRESSIVE, "data": {data}}}"#);
    let large = |options: &str, data: &str| series(&format!(r#"{options}, "large": true, "largeThreshold": 1"#), data);
    let grid = |series: &[String]| format!(r#"{GRID}, "series": [{}]"#, series.join(", "));
    let names = list(400, |i| i.to_string());
    let category = |series: String| format!(r#""xAxis": {{"data": {names}}}, "yAxis": {{}}, "series": [{series}]"#);
    let scatter = r#""type": "scatter", "itemStyle": {"opacity": 0.5}"#;
    let lines = r#""type": "lines", "coordinateSystem": "cartesian2d""#;
    let candlestick = r#""type": "candlestick""#;
    vec![
        ("scatter", grid(&[series(scatter, &points)])),
        ("large scatter", grid(&[large(scatter, &points)])),
        ("two scatters", grid(&[series(scatter, &points), large(scatter, &points)])),
        // Less than 4 pixels: `BOOST_SIZE_THRESHOLD`
        ("large scatter of tiny symbols", grid(&[large(r#""type": "scatter", "symbolSize": 2"#, &points)])),
        ("lines", grid(&[series(lines, &segments)])),
        ("large lines", grid(&[large(lines, &segments)])),
        ("large bar", grid(&[large(r#""type": "bar""#, &points)])),
        ("candlestick", category(series(candlestick, &candles))),
        ("large candlestick", category(large(candlestick, &candles))),
        ("heatmap", format!(
            r#""xAxis": {{"data": {names}}}, "yAxis": {{"data": {names}}}, "series": [{}],
            "visualMap": {{"min": 0, "max": 100, "show": false}}"#,
            series(r#""type": "heatmap""#, &cells)
        )),
        ("parallel", format!(
            r#""parallelAxis": [{{"dim": 0}}, {{"dim": 1}}], "series": [{}]"#,
            series(r#""type": "parallel""#, &points)
        )),
    ]
}

fn assert_same(name: &str, a: &[String], b: &[String]) {
    let only = |a: &[String], b: &[String]| {
        let mut others = b.iter().peekable();
        let mut only = Vec::new();
        for figure in a {
            while others.next_if(|other| *other < figure).is_some() {}
            if others.next_if(|other| *other == figure).is_none() {
                only.push(figure.clone());
            }
        }
        only.iter().take(8).cloned().collect::<Vec<_>>().join("\n")
    };
    let [only_a, only_b] = [only(a, b), only(b, a)];
    let counts = [a.len(), b.len()];
    assert!(a == b, "{name}: {counts:?} figures\nonly in the first\n{only_a}\nonly in the second\n{only_b}");
}

/// Upstream clips the series `lines`, `parallel` and large candlesticks only if they are not progressive.
fn without_clips(figures: &[String]) -> Vec<String> {
    let mut figures: Vec<String> = figures.iter().map(|figure| match figure.split_once("Z ") {
        Some((clip, rest)) if clip.starts_with(" clip ") => rest.trim_start().to_string(),
        _ => figure.trim_start().to_string(),
    }).collect();
    figures.sort_unstable();
    figures
}

#[test]
fn the_parts_make_the_whole_picture() {
    let load = |host: &mut Host, frames: &Frames| {
        figures(&frames.take().iter().fold(Vec::new(), |_, frame| host.load(frame)))
    };
    for (name, option) in options() {
        let (whole, frames) = chart(&option.replace("PROGRESSIVE", r#""progressive": 0"#));
        let expected = load(&mut Host::default(), &frames);
        assert!(expected.len() >= 400, "{name}: {}", expected.len());
        whole.dispose();

        // With `mod`, upstream leaves out one datum and has the last one twice (`Math.ceil` in `modNext` of core/task.ts).
        let progressive = r#""progressive": 40, "progressiveThreshold": 100, "progressiveChunkMode": "sequential""#;
        let (parts, frames) = chart(&option.replace("PROGRESSIVE", progressive));
        let lengths: Vec<usize> = frames.borrow().iter().map(Vec::len).collect();
        assert!(lengths.len() >= 10, "{name}: {lengths:?}");
        // The second frame starts the surface with what the first one had.
        let growing = &lengths[2..];
        assert!(growing.iter().all(|length| *length <= growing[0] * 5 / 4), "{name}: {lengths:?}");
        let mut host = Host::default();
        let picture = load(&mut host, &frames);
        assert_same(name, &without_clips(&picture), &without_clips(&expected));
        assert!(!host.surfaces.is_empty(), "{name}");

        // A frame without news draws nothing on the surface.
        parts.getZr().refreshImmediately(true);
        assert!(frames.borrow()[0].len() < growing[0], "{name}: {lengths:?}");
        assert_same(name, &load(&mut host, &frames), &picture);

        // With another surface, all elements are drawn again.
        parts.getZr().resize(400.0, 300.0, 2.0);
        parts.getZr().refreshImmediately(true);
        assert_same(name, &load(&mut host, &frames), &picture);
        parts.dispose();
    }
}

#[test]
fn appended_data_is_added_to_the_surface() {
    for large in [false, true] {
        let point = |i: usize| format!("[{}, {}]", i % 100, i * 7 % 97);
        let points = |from: usize, to: usize| list(to - from, |i| point(from + i));
        let option = |to: usize| format!(
            r#"{GRID}, "series": [{{"type": "scatter", "large": {large}, "largeThreshold": 1, "progressive": 40,
            "progressiveThreshold": 100, "progressiveChunkMode": "sequential", "data": {}}}]"#,
            points(0, to)
        );
        let picture = |host: &mut Host, frames: &Frames| {
            figures(&frames.take().iter().fold(Vec::new(), |_, frame| host.load(frame)))
        };
        let (whole, frames) = chart(&option(800));
        let expected = picture(&mut Host::default(), &frames);
        whole.dispose();

        let (chart, frames) = chart(&option(400));
        let part = frames.borrow()[4].len();
        let mut host = Host::default();
        picture(&mut host, &frames);
        for i in 0..10 {
            let data = parse(&points(400 + i * 40, 440 + i * 40)).unwrap();
            chart.appendData(&jsvalue::obj! { seriesIndex: 0.0, data: data }.into());
            for _ in 0..3 {
                chart.getZr().animation.update(false);
            }
        }
        assert!(frames.borrow().iter().all(|frame| frame.len() <= part * 5 / 4), "large: {large}");
        assert_same("appendData", &picture(&mut host, &frames), &expected);
        chart.dispose();
    }
}

/// With very many elements, a painting takes longer than the progress of a frame. Then a frame makes more progress.
#[test]
fn many_elements_do_not_need_many_frames() {
    let frames = |threshold: usize, painting: f64| {
        let points = list(400, |i| format!("[{}, {}]", i % 100, i * 7 % 97));
        let (chart, frames) = chart_with(&format!(
            r#""hoverLayerThreshold": {threshold}, {GRID}, "series": [{{"type": "scatter", "progressive": 20,
            "progressiveThreshold": 100, "progressiveChunkMode": "sequential", "data": {points}}}]"#
        ), painting);
        chart.dispose();
        let frames = frames.take();
        let mut host = Host::default();
        (frames.len(), figures(&frames.iter().fold(Vec::new(), |_, frame| host.load(frame))))
    };
    let (fast, expected) = frames(100, 0.0);
    let (few_elements, picture) = frames(3000, 100.0);
    assert_same("few elements", &picture, &expected);
    let (many_elements, picture) = frames(100, 100.0);
    assert_same("many elements", &picture, &expected);
    assert!(fast >= 20 && few_elements == fast && many_elements < fast / 2, "{fast} {few_elements} {many_elements}");
}
