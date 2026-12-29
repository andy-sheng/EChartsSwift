//! No option of an app may end the core, and after a bad option a good one has to work.
//!
//! Upstream throws for many of these options, so there is nothing to compare with. The fixture has the options that ended
//! this core or took forever, as small as possible, and those of the Swift tests that are about such options. `CASES` names
//! another file, `ONLY` a part of a name and `FROM` the first line.

mod common;

use common::Host;
use drawlist::DrawListPainter;
use echarts::core::{init, registerMap, DispatchActionOpt, ECharts, EChartsInitOpts, ResizeOpts, SetOptionOpts};
use jsvalue::{obj, parse, Object, Value};
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use zrender::core::platform;
use zrender::handler::ZRRawEvent;

/// JSON with what JSON does not have: `{"$n": "NaN"}` is a number, `{"$u": 1}` undefined, `{"$f": …}` a function without a
/// result, `{"$returns": …}` one with a result, and `{"$date": …}` a date.
fn revived(value: &Value) -> Value {
    match value {
        Value::Array(items) => items.iter().map(revived).collect::<Vec<_>>().into(),
        Value::Object(object) => {
            if let Some(number) = object.get("$n") {
                return match number.as_str() {
                    Some("NaN") => f64::NAN,
                    Some("Infinity") => f64::INFINITY,
                    _ => f64::NEG_INFINITY,
                }
                .into();
            }
            if object.contains_key("$u") {
                return Value::Undefined;
            }
            if object.contains_key("$f") {
                return Value::func(|_| Value::Undefined);
            }
            if let Some(result) = object.get("$returns") {
                let result = revived(result);
                return Value::func(move |_| result.clone());
            }
            if let Some(date) = object.get("$date") {
                return date.clone();
            }
            object.iter().map(|(key, value)| (key.clone(), revived(value))).collect::<Object>().into()
        }
        other => other.clone(),
    }
}

const GOOD: &str = r#"{"animation": false, "tooltip": {}, "legend": {}, "xAxis": {"type": "category", "data": ["a", "b", "c"]},
    "yAxis": {}, "series": [{"type": "bar", "name": "good bar", "data": [1, 5, 3]}, {"type": "line", "name": "good line", "data": [4, 2, 6]}]}"#;

struct Chart {
    chart: Rc<ECharts>,
    frames: Rc<RefCell<Vec<Vec<u32>>>>,
    host: Host,
}

impl Chart {
    fn new(width: f64, height: f64, theme: &Value, locale: Value) -> Chart {
        echarts::installAll();
        let now = Cell::new(0.0);
        platform::setPlatformAPI(|p| p.getTime = Rc::new(move || now.replace(now.get() + 16.0)));
        let frames = Rc::new(RefCell::new(Vec::new()));
        let sink = frames.clone();
        let painter = DrawListPainter::new(width, height, 2.0, move |frame| sink.borrow_mut().push(frame.to_vec()));
        let chart = init(Box::new(painter), theme, EChartsInitOpts { locale, ..Default::default() });
        Chart { chart, frames, host: Host::default() }
    }

    /// Some frames, and what the last one draws
    fn frames(&mut self, count: usize) -> Vec<String> {
        for _ in 0..count {
            self.chart.getZr().animation.update(false);
        }
        self.chart.getZr().flush();
        let mut log = Vec::new();
        for frame in self.frames.take() {
            log = self.host.load(&frame);
        }
        log
    }

    fn mouse(&self, name: &'static str, x: f64, y: f64, zrDelta: f64) {
        self.chart.getZr().storage.getDisplayList(true, false);
        self.chart.getZr().handler.dispatch(name, &ZRRawEvent { zrX: x, zrY: y, zrDelta, which: 1, ..Default::default() });
    }

    /// What a user does with a chart
    fn use_it(&mut self) {
        let [width, height] = [self.chart.getWidth(), self.chart.getHeight()];
        for step in 0..24 {
            let [x, y] = [(step % 6) as f64 / 5.0 * width, (step / 6) as f64 / 3.0 * height];
            self.mouse("mousemove", x, y, 0.0);
            if step % 5 == 0 {
                self.frames(1);
            }
            if step % 7 == 3 {
                self.mouse("mousedown", x, y, 0.0);
                self.mouse("mousemove", x + 20.0, y + 10.0, 0.0);
                self.mouse("mouseup", x + 20.0, y + 10.0, 0.0);
                self.mouse("click", x, y, 0.0);
                self.mouse("mousewheel", x, y, 1.0);
            }
        }
        self.mouse("mouseout", -1.0, -1.0, 0.0);
        for (type_, seriesIndex, dataIndex) in [("showTip", 0, 0), ("highlight", 0, 1), ("select", 1, 0), ("showTip", 1, 2)] {
            let action = obj! { type: type_, seriesIndex: seriesIndex, dataIndex: dataIndex };
            self.chart.dispatchAction(action.into(), DispatchActionOpt { flush: true, ..Default::default() });
        }
        self.frames(2);
    }

    fn run(&mut self, op: &Value) {
        let number = |index: usize| op.at(index).as_f64().unwrap_or(f64::NAN);
        match op.at(0).as_str().unwrap() {
            "setOption" => {
                let opts = SetOptionOpts { notMerge: op.at(2).truthy(), ..Default::default() };
                self.chart.setOption(revived(op.at(1)), opts);
                self.frames(3);
                self.use_it();
            }
            "dispatchAction" => {
                self.chart.dispatchAction(revived(op.at(1)), DispatchActionOpt::default());
                self.frames(1);
            }
            "resize" => self.chart.resize(ResizeOpts { width: number(1), height: number(2), ..Default::default() }),
            "appendData" => {
                self.chart.appendData(&obj! { seriesIndex: number(1), data: revived(op.at(2)) }.into());
                self.frames(2);
            }
            _ => {}
        }
    }

    fn good(&mut self) -> Vec<String> {
        let size = ResizeOpts { width: 400.0, height: 300.0, devicePixelRatio: 2.0, ..Default::default() };
        self.chart.resize(size);
        self.chart.setOption(parse(GOOD).unwrap(), SetOptionOpts { notMerge: true, ..Default::default() });
        self.frames(5)
    }
}

#[test]
fn no_option_ends_the_core() {
    let file = std::env::var("CASES").unwrap_or("tests/fixtures/malformedOptions.jsonl".into());
    let cases = std::fs::read_to_string(file).unwrap();
    // (From a case on, one after the other)
    let from = std::env::var("FROM").ok().map(|from| from.parse().unwrap());
    let threads = if from.is_some() { 1 } else { 4 };
    let failed: Vec<String> = std::thread::scope(|scope| {
        let parts = (0..threads).map(|part| {
            let cases = cases.lines().enumerate().skip(from.unwrap_or(part)).step_by(threads);
            scope.spawn(move || failures(cases))
        });
        let parts: Vec<_> = parts.collect();
        parts.into_iter().flat_map(|part| part.join().unwrap()).collect()
    });
    assert!(failed.is_empty(), "{}:\n{}", failed.len(), failed.join("\n"));
}

fn failures<'a>(cases: impl Iterator<Item = (usize, &'a str)>) -> Vec<String> {
    let only = std::env::var("ONLY").unwrap_or_default();
    let expected = Chart::new(400.0, 300.0, &Value::Null, Value::Null).good();
    let mut failed = Vec::new();
    for (index, case) in cases {
        let case = parse(case).unwrap();
        let name = case.get("name").to_js_string();
        if !name.contains(&only) {
            continue;
        }
        let start = std::time::Instant::now();
        eprintln!("CASE {index} {name}");
        for map in case.get("maps").as_array().unwrap_or_default() {
            let map = [0, 1, 2].map(|index| revived(map.at(index)));
            if catch_unwind(AssertUnwindSafe(|| registerMap(&map[0].to_js_string(), &map[1], &map[2]))).is_err() {
                failed.push(format!("{name}: registerMap"));
            }
        }
        let ops = case.get("ops").as_array().unwrap();
        let init = ops.iter().find(|op| op.at(0).is("init")).unwrap_or(&Value::Undefined);
        let size = |index: usize, default: f64| init.at(index).as_f64().unwrap_or(default);
        let mut chart = Chart::new(size(1, 400.0), size(2, 300.0), &revived(init.at(3)), revived(init.at(4)));
        for (index, op) in ops.iter().enumerate() {
            if catch_unwind(AssertUnwindSafe(|| chart.run(op))).is_err() {
                failed.push(format!("{name}: op {index}, {}", op.at(0).to_js_string()));
            }
        }
        match catch_unwind(AssertUnwindSafe(|| chart.good())) {
            Err(_) => failed.push(format!("{name}: a good option panics afterwards")),
            // (The theme stays.)
            Ok(log) if log != expected && init.at(3).is_nullish() => {
                let [log, expected] = [&log, &expected].map(|log| log.join("\n"));
                failed.push(format!("{name}: a good option looks different afterwards:\n{log}\ninstead of\n{expected}"));
            }
            Ok(_) => {}
        }
        if catch_unwind(AssertUnwindSafe(|| chart.chart.dispose())).is_err() {
            failed.push(format!("{name}: dispose"));
        }
        if start.elapsed().as_secs_f64() > 5.0 {
            failed.push(format!("{name}: takes {:?}", start.elapsed()));
        }
    }
    failed
}
