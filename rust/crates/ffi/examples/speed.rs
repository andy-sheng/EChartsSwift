//! How long a chart with much data takes: `cargo run --release -p ffi --example speed [points]`.
//!
//! It prints the time of `setOption`, of the longest frame after it, and of everything until the event `finished`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use drawlist::DrawListPainter;
use echarts::core::{init, EChartsInitOpts, SetOptionOpts};
use jsvalue::{obj, Value};
use zrender::core::platform;

fn milliseconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// The `renderItem` of a bar in the core itself. The difference to one of the app is the price of the border.
fn bar() -> Value {
    let call = |api: &Value, name: &str, args: &[Value]| (api.get(name).as_func().expect("a function of `api`").0)(args);
    Value::Func(jsvalue::Func(Rc::new(move |args: &[Value]| {
        let api = &args[1];
        let (x, y) = (call(api, "value", &[0.into()]), call(api, "value", &[1.into()]));
        let point = call(api, "coord", &[vec![x, y.clone()].into()]);
        let size = call(api, "size", &[vec![1.into(), y].into()]);
        let shape = obj! {
            x: point.at(0).to_number() - size.at(0).to_number() / 2.0, y: point.at(1).to_number(),
            width: size.at(0).to_number(), height: size.at(1).to_number(),
        };
        obj! { type: "rect", shape: shape, style: call(api, "style", &[]) }.into()
    })))
}

/// Points of a random walk, always the same
fn points(count: usize) -> Vec<[f64; 2]> {
    let mut seed = 1_u64;
    let mut random = move || {
        seed = seed * 48271 % 2147483647;
        seed as f64 / 2147483647.0
    };
    let mut y = 0.0;
    (0..count)
        .map(|i| {
            y += random() - 0.5;
            [i as f64 + random(), y]
        })
        .collect()
}

fn measure(name: &str, series: Value) {
    let start = Instant::now();
    platform::setPlatformAPI(move |p| p.getTime = Rc::new(move || 1e6 + milliseconds(start)));

    let words = Rc::new(Cell::new(0));
    let sent = words.clone();
    let painter = DrawListPainter::new(800.0, 600.0, 2.0, move |frame| sent.set(sent.get() + frame.len()));
    let chart = init(Box::new(painter), &Value::Undefined, EChartsInitOpts::default());
    let finished = Rc::new(Cell::new(false));
    let done = finished.clone();
    chart.on("finished", Value::Undefined, move |_| done.set(true));

    let option = obj! { animation: false, xAxis: obj! { type: "value" }, yAxis: obj! {}, series: vec![series] };
    let begin = Instant::now();
    chart.setOption(option.into(), SetOptionOpts::default());
    let setOption = milliseconds(begin);
    let frames = RefCell::new(Vec::new());
    while !finished.get() {
        let frame = Instant::now();
        chart.getZr().animation.update(false);
        frames.borrow_mut().push(milliseconds(frame));
    }
    let frames = frames.take();
    let longest = frames.iter().copied().fold(0.0, f64::max);
    println!(
        "{name:28} setOption {setOption:8.1} ms, {:3} frames, longest {longest:7.1} ms, all {:8.1} ms, {:6.1} MB of draw lists",
        frames.len(),
        setOption + frames.iter().sum::<f64>(),
        words.get() as f64 * 4.0 / 1e6
    );
    chart.dispose();
}

fn main() {
    echarts::installAll();
    let count = std::env::args().nth(1).map_or(200_000, |count| count.parse().expect("a number of points"));
    let points = points(count);
    let list = || points.iter().map(|point| Value::from(point.to_vec())).collect::<Vec<Value>>();
    let typed = || Value::Native(Rc::new(points.concat()));

    for round in ["cold", "warm"] {
        println!("{count} points, {round}");
        measure("scatter", obj! { type: "scatter", data: list(), symbolSize: 3 }.into());
        measure("scatter, large", obj! { type: "scatter", data: list(), symbolSize: 3, large: true }.into());
        measure("scatter, large, typed array", obj! { type: "scatter", data: typed(), symbolSize: 3, large: true }.into());
        measure("line", obj! { type: "line", data: list(), showSymbol: false }.into());
        measure("line, typed array", obj! { type: "line", data: typed(), showSymbol: false }.into());
        let items = list().into_iter().take(5000).collect::<Vec<_>>();
        measure("custom, 5000 items", obj! { type: "custom", data: items, renderItem: bar(), progressive: 0 }.into());
        measure("line, sampling", obj! { type: "line", data: list(), showSymbol: false, sampling: "lttb" }.into());
    }
}
