//! The tooltip of `renderMode: 'auto'` and `'html'`, which upstream shows as HTML above the canvas.
//!
//! `Oracle/dump-tooltip-html.js` has recorded in a real browser where the box is, and where every text and every background
//! in it is. The tests below the comparison are about what only this core does: text that is not HTML, transitions, the mouse.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use echarts::component::tooltip::IsHTMLTooltip;
use echarts::core::{DataURLOpts, DispatchActionOpt, ECharts, SetOptionOpts};
use jsvalue::{obj, parse, Value};
use zrender::core::platform::{self, ChartsImage};
use zrender::handler::ZRRawEvent;
use zrender::El;

/// Every character of Menlo, the font of the recording, has the same width.
const CHARACTER_WIDTH: f64 = 1233.0 / 2048.0;

fn sizeOf(font: &str) -> f64 {
    font.split(' ').find_map(|part| part.strip_suffix("px")).unwrap().parse().unwrap()
}

fn measureMenlo(text: &str, font: &str) -> f64 {
    text.chars().count() as f64 * sizeOf(font) * CHARACTER_WIDTH
}

#[derive(Debug)]
struct Character {
    c: char,
    x: f64,
    /// The middle
    y: f64,
    size: f64,
    isBold: bool,
    color: Option<[f64; 4]>,
}

fn charactersOf(text: &Value, [x, y]: [f64; 2], size: f64, isBold: bool, color: &Value) -> Vec<Character> {
    let color = zrender::tool::color::parse(&color.to_js_string());
    let text = text.to_js_string();
    let at = |i: usize| x + i as f64 * size * CHARACTER_WIDTH;
    let characters = text.chars().enumerate().filter(|(_, c)| !c.is_whitespace());
    characters.map(|(i, c)| Character { c, x: at(i), y, size, isBold, color }).collect()
}

fn tooltipOf(chart: &Rc<ECharts>) -> El {
    let roots = chart.getZr().storage.getRoots();
    roots.into_iter().find(|el| el.tryInner::<IsHTMLTooltip>().is_some()).expect("there is a tooltip")
}

/// `[x, y, width, height]` of a rectangle that is not rotated
fn rectOf(el: &El) -> [f64; 4] {
    let rect = el.getBoundingRect();
    [rect.x, rect.y, rect.width, rect.height]
}

#[test]
fn isPlacedAsInABrowser() {
    platform::setPlatformAPI(|p| p.measureText = Rc::new(measureMenlo));
    let fixture = std::fs::read_to_string("tests/fixtures/tooltipHTML.jsonl").unwrap();
    let only = std::env::var("ONLY").unwrap_or_default();
    let mut failed = Vec::new();
    let mut count = 0;
    for case in fixture.lines().map(|line| parse(line).unwrap()) {
        let name = case.get("name").to_js_string();
        if !name.contains(&only) {
            continue;
        }
        count += 1;
        let differences = compare(&case);
        if !differences.is_empty() {
            failed.push(format!("{name}\n    {}", differences.join("\n    ")));
        }
    }
    assert!(failed.is_empty(), "{} of {count} cases differ:\n{}", failed.len(), failed.join("\n"));
}

fn compare(case: &Value) -> Vec<String> {
    let chart = common::chart(case.get("width").to_number(), case.get("height").to_number());
    let mut option = case.get("option").clone();
    let tooltip = option.object_mut().and_then(|option| option.get_mut("tooltip")?.object_mut()).unwrap();
    if tooltip.at("confine").is_nullish() {
        // The default of a page. `staysInTheChart` tests that of this core.
        tooltip.set("confine", false);
    }
    chart.setOption(option, SetOptionOpts::default());
    chart.dispatchAction(case.get("action").clone(), DispatchActionOpt::default());
    let el = tooltipOf(&chart);
    let mut differences = Vec::new();
    let expected = case.get("box");
    if expected.is_nullish() || el.ignore.get() {
        if expected.is_nullish() != el.ignore.get() {
            differences.push(format!("is hidden: {}", el.ignore.get()));
        }
        return differences;
    }
    let children = el.children();
    let [_, _, width, height] = rectOf(&children[0]);
    let [x, y] = [el.tf().x, el.tf().y];
    if [x, y, width, height].iter().enumerate().any(|(i, actual)| (actual - expected.at(i).to_number()).abs() > 0.02) {
        differences.push(format!("box {:?} instead of {}", [x, y, width, height], expected.to_json()));
    }

    // A browser has a text for every node and line, in the order of the document, which says nothing about the look:
    // compared is every single character.
    let mut actual = Vec::new();
    // (The bullet of a list is no text of the document.)
    for own in children.iter().filter(|el| &*el.type_ == "tspan" && !el.styleValue("text").is("•")) {
        let style = |key: &str| own.styleValue(key);
        let font = style("font").to_js_string();
        let isBold = ["bold", "600", "700", "800", "900"].iter().any(|weight| font.split(' ').any(|part| part == *weight));
        let [x, y] = [style("x").to_number(), style("y").to_number()];
        actual.extend(charactersOf(&style("text"), [x, y], sizeOf(&font), isBold, &style("fill")));
    }
    let mut expected = Vec::new();
    for text in case.get("texts").as_array().unwrap_or_default() {
        let number = |i: usize| text.at(i).to_number();
        expected.extend(charactersOf(text.at(0), [number(1), number(2)], number(5), text.at(6).truthy(), text.at(4)));
    }
    let isSame = |a: &Character, b: &Character| {
        (a.c, a.isBold, &a.color) == (b.c, b.isBold, &b.color)
            && (a.size - b.size).abs() < 0.01
            && (a.x - b.x).abs() < 0.6
            && (a.y - b.y).abs() < 0.6
    };
    expected.retain(|expected| match actual.iter().position(|actual| isSame(actual, expected)) {
        Some(found) => {
            actual.remove(found);
            false
        }
        None => true,
    });
    differences.extend(expected.iter().take(5).map(|missing| format!("missing {missing:?}")));
    differences.extend(actual.iter().take(5).map(|unexpected| format!("unexpected {unexpected:?}")));

    // Without the background and the border of the tooltip itself
    let borders = 1 + (children.get(1).is_some_and(|el| el.styleValue("stroke").truthy())) as usize;
    let mut rects: Vec<(Vec<f64>, String)> = Vec::new();
    for own in children.iter().skip(borders).filter(|el| el.asPath().is_some() && !el.silent.get()) {
        let mut rect = own.getBoundingRect();
        rect.applyTransform(Some(&own.getLocalTransform()));
        rects.push((vec![rect.x, rect.y, rect.width, rect.height], own.styleValue("fill").to_js_string()));
    }
    let expected = case.get("rects").as_array().unwrap_or_default();
    for expected in expected {
        let sameColor = |color: &str| zrender::tool::color::parse(color) == zrender::tool::color::parse(&expected.at(4).to_js_string());
        let found = rects.iter().position(|(rect, color)| {
            sameColor(color) && rect.iter().enumerate().all(|(i, value)| (value - expected.at(i).to_number()).abs() < 0.8)
        });
        match found {
            Some(found) => {
                rects.remove(found);
            }
            None => differences.push(format!("no {} in {rects:?}", expected.to_json())),
        }
    }
    chart.dispose();
    differences
}

// ------------------------------------------------------------------ What no recording has

/// A chart with the time and the pointer of a test
struct Shown {
    chart: Rc<ECharts>,
    now: Rc<Cell<f64>>,
    timers: Rc<RefCell<Vec<(f64, f64)>>>,
}

impl Shown {
    /// Three bars, with a tooltip like this
    fn new(tooltip: &str) -> Shown {
        let now = Rc::new(Cell::new(1e6));
        let timers = Rc::new(RefCell::new(Vec::new()));
        let (clock, scheduleClock, scheduled, cancelled) = (now.clone(), now.clone(), timers.clone(), timers.clone());
        platform::setPlatformAPI(|p| {
            p.measureText = Rc::new(measureMenlo);
            p.getTime = Rc::new(move || clock.get());
            p.scheduleTimer = Rc::new(move |id, delay| scheduled.borrow_mut().push((scheduleClock.get() + delay, id)));
            p.cancelTimer = Rc::new(move |id| cancelled.borrow_mut().retain(|timer: &(f64, f64)| timer.1 != id));
        });
        let chart = common::chart(600.0, 400.0);
        let option = format!(
            r#"{{"animation": false, "tooltip": {tooltip}, "xAxis": {{"type": "category", "data": ["a", "b", "c"]}},
                "yAxis": {{}}, "series": [{{"type": "bar", "name": "s", "data": [5, 20, 36]}}]}}"#
        );
        chart.setOption(parse(&option).unwrap(), SetOptionOpts::default());
        chart.getZr().flush();
        Shown { chart, now, timers }
    }

    fn showTip(&self, dataIndex: usize) {
        let payload = obj! { type: "showTip", seriesIndex: 0, dataIndex: dataIndex };
        self.chart.dispatchAction(payload.into(), DispatchActionOpt::default());
    }

    /// Lets the time pass, with timers and frames.
    fn wait(&self, time: f64) {
        let end = self.now.get() + time;
        while self.now.get() < end {
            self.now.set(f64::min(self.now.get() + 10.0, end));
            let now = self.now.get();
            let due: Vec<_> = self.timers.borrow().iter().copied().filter(|timer| timer.0 <= now).collect();
            for timer in due {
                self.timers.borrow_mut().retain(|other| other.1 != timer.1);
                platform::fireTimer(timer.1);
            }
            self.chart.getZr().animation.update(false);
        }
    }

    fn mouse(&self, name: &'static str, [x, y]: [f64; 2]) {
        // The place decides about what is there, so the elements have to be up to date.
        self.chart.getZr().storage.getDisplayList(true, false);
        self.chart.getZr().handler.dispatch(name, &ZRRawEvent { zrX: x, zrY: y, ..Default::default() });
    }

    fn isShown(&self) -> bool {
        !tooltipOf(&self.chart).ignore.get()
    }

    fn place(&self) -> [f64; 2] {
        let el = tooltipOf(&self.chart);
        let tf = el.tf();
        [tf.x, tf.y]
    }

    fn opacity(&self) -> f64 {
        tooltipOf(&self.chart).children()[0].styleValue("opacity").to_number()
    }

    /// The texts of each line
    fn lines(&self) -> Vec<String> {
        let mut lines: Vec<(f64, String)> = Vec::new();
        for el in tooltipOf(&self.chart).children().iter().filter(|el| &*el.type_ == "tspan") {
            let (y, text) = (el.styleValue("y").to_number(), el.styleValue("text").to_js_string());
            match lines.last_mut() {
                Some(line) if (line.0 - y).abs() < 1.0 => line.1 += &text,
                _ => lines.push((y, text)),
            }
        }
        lines.into_iter().map(|line| line.1).collect()
    }
}

fn formatted(formatter: &str) -> Shown {
    let shown = Shown::new(&Value::from(obj! { formatter: formatter.to_string() }).to_json());
    shown.showTip(1);
    shown
}

#[test]
fn aTextThatIsNoHTMLStaysAsItIs() {
    // A browser would make one line of it.
    assert_eq!(formatted("{b}:\n  {c}  kg").lines(), ["b:", "  20  kg"]);
    assert_eq!(formatted("1 < 2 && 3 > 2").lines(), ["1 < 2 && 3 > 2"]);
    assert_eq!(formatted("<5 kg, <unknown>, <-, List<String>").lines(), ["<5 kg, <unknown>, <-, List<String>"]);
    // With a tag it is HTML.
    assert_eq!(formatted("<b>{b}</b>:\n  {c}  kg &lt; 30<br/>x < y").lines(), ["b: 20 kg < 30", "x < y"]);
    // What cannot be shown is not there, but no tag is ever a text.
    assert_eq!(formatted("<svg><path d='M0 0'/></svg>a<script>if (a < b) {}</script><i>b</i></div></p><b").lines(), ["ab<b"]);
}

#[test]
fn anExplicitRichTextIsNoHTML() {
    let shown = Shown::new(r#"{"renderMode": "richText", "formatter": "<b>{b}</b><br>"}"#);
    shown.showTip(1);
    let roots = shown.chart.getZr().storage.getRoots();
    assert!(roots.iter().all(|el| el.tryInner::<IsHTMLTooltip>().is_none()));
    let text = roots.iter().find(|el| &*el.type_ == "text").expect("the tooltip is a rich text");
    assert_eq!(text.styleValue("text").to_js_string(), "<b>b</b><br>");
}

#[test]
fn aNameOfTheRichStylesOfTheOptionIsAStyle() {
    let rich = r##""textStyle": {"rich": {"big": {"fontSize": 30, "color": "#ff0000"}}}"##;
    let shown = Shown::new(&format!(r#"{{"formatter": "{{big|b}} and {{other|c}}", {rich}}}"#));
    shown.showTip(1);
    assert_eq!(shown.lines().concat(), "b and {other|c}");
    let children = tooltipOf(&shown.chart).children();
    let big = children.iter().find(|el| el.styleValue("text").is("b")).unwrap();
    assert!(big.styleValue("fill").is("#ff0000") && sizeOf(&big.styleValue("font").to_js_string()) == 30.0);

    let shown = formatted("{big|b}");
    assert_eq!(shown.lines(), ["{big|b}"]);
}

#[test]
fn movesAndFadesLikeTheTransitionsOfCSS() {
    let shown = Shown::new(r#"{"transitionDuration": 0.4, "hideDelay": 100, "position": "top"}"#);
    // It appears at its place,
    shown.showTip(0);
    let first = shown.place();
    assert!(shown.isShown() && shown.opacity() == 1.0);
    // and moves to the next one.
    shown.showTip(2);
    assert_eq!(shown.place(), first);
    shown.wait(100.0);
    let [x, _] = shown.place();
    shown.wait(400.0);
    let last = shown.place();
    // (cubic-bezier(0.23, 1, 0.32, 1) is fast at the beginning.)
    assert!(x > (first[0] + last[0]) / 2.0 && x < last[0], "{first:?} {x} {last:?}");
    // It disappears after the delay, in half of the duration.
    shown.chart.dispatchAction(obj! { type: "hideTip" }.into(), DispatchActionOpt::default());
    assert!(shown.isShown() && shown.opacity() == 1.0);
    shown.wait(150.0);
    assert!(shown.isShown() && shown.opacity() < 1.0 && shown.opacity() > 0.0, "{}", shown.opacity());
    shown.wait(200.0);
    assert!(!shown.isShown());
    // After a while it comes back at the new place, and only fades.
    shown.wait(1000.0);
    shown.showTip(0);
    assert_eq!(shown.place(), first);
    assert!(shown.opacity() < 1.0);
    shown.wait(300.0);
    assert_eq!(shown.opacity(), 1.0);
}

/// The tooltip of a page is above the chart and may leave it. This one is painted in the chart and would be cut off.
#[test]
fn staysInTheChart() {
    let shown = |confine: &str, position: &str, dataIndex: usize| {
        let shown = Shown::new(&format!(
            r#"{{"transitionDuration": 0, "formatter": "a rather long text for a tooltip", "position": {position}, "confine": {confine}}}"#
        ));
        shown.showTip(dataIndex);
        let [_, _, width, height] = rectOf(&tooltipOf(&shown.chart).children()[0]);
        let hasArrow = tooltipOf(&shown.chart).children().iter().any(|el| el.tf().rotation != 0.0);
        (shown.place(), [600.0 - width, 400.0 - height], hasArrow)
    };
    // Above the top
    let (place, _, _) = shown("false", "[50, -30]", 1);
    assert_eq!(place, [50.0, -30.0]);
    let (place, _, _) = shown("null", "[50, -30]", 1);
    assert_eq!(place, [50.0, 0.0]);
    // Beyond the right and the bottom
    let (place, last, _) = shown("null", "[590, 390]", 1);
    assert_eq!(place, last);
    // Inside, nothing changes.
    let (place, _, hasArrow) = shown("null", "\"top\"", 1);
    assert_eq!((place, hasArrow), (shown("false", "\"top\"", 1).0, true));
    // An arrow would not point at the bar any more.
    let (place, _, hasArrow) = shown("false", "\"left\"", 0);
    assert!(place[0] < 0.0 && hasArrow);
    let (place, _, hasArrow) = shown("null", "\"left\"", 0);
    assert!(place[0] == 0.0 && !hasArrow);
}

/// Whether a tooltip has moved must not depend on how its place is rounded.
#[test]
fn aTooltipInTheChartHasItsArrow() {
    let shown = Shown::new(r#"{"transitionDuration": 0}"#);
    for i in 0..200 {
        // Unlike a bar, a symbol is not moved to whole pixels.
        let max = 40.0 + f64::from(i) / 7.0;
        let option = format!(r#"{{"yAxis": {{"max": {max}}}, "series": [{{"type": "scatter", "data": [5, 20, 36]}}]}}"#);
        shown.chart.setOption(parse(&option).unwrap(), SetOptionOpts::default());
        // As a frame does, for the place of the symbol
        shown.chart.getZr().storage.getDisplayList(true, false);
        shown.showTip(1);
        let hasArrow = tooltipOf(&shown.chart).children().iter().any(|el| el.tf().rotation != 0.0);
        assert!(hasArrow, "at {:?}, with the maximum {max}", shown.place());
    }
}

#[test]
fn onlyAnEnterableTooltipHasTheMouse() {
    let clicks = |shown: &Shown| {
        let count = Rc::new(Cell::new(0));
        let counted = count.clone();
        shown.chart.on("click", Value::Undefined, move |_| counted.set(counted.get() + 1));
        count
    };
    // The middle of a tooltip in the middle of the highest bar
    let position = r#""position": [450, 150], "hideDelay": 100, "transitionDuration": 0"#;
    let inside = [500.0, 180.0];
    for enterable in [false, true] {
        let shown = Shown::new(&format!(r#"{{"enterable": {enterable}, {position}}}"#));
        let count = clicks(&shown);
        shown.showTip(2);
        shown.mouse("mousemove", inside);
        for name in ["mousedown", "mouseup", "click"] {
            shown.mouse(name, inside);
        }
        assert_eq!(count.get(), !enterable as i32, "clicks on the bar below");
        // It stays while the pointer is over it.
        shown.wait(500.0);
        assert!(shown.isShown());
        shown.mouse("mousemove", [300.0, 5.0]);
        shown.wait(500.0);
        assert!(!shown.isShown());
    }
}

/// A finger is down as soon as it is there, without a frame after the `mousemove` that has changed the content.
#[test]
fn aTouchReachesWhatIsBelowATooltipWithNewContent() {
    let shown = Shown::new(r#"{"position": [450, 150], "transitionDuration": 0}"#);
    let clicked = Rc::new(RefCell::new(Vec::new()));
    let log = clicked.clone();
    shown.chart.on("click", Value::Undefined, move |params| log.borrow_mut().push(params.get("dataIndex").to_number()));
    // Every point of the tooltip, because each of its elements could be in the way
    for (x, y) in (0..7).flat_map(|i| (0..6).map(move |j| (455.0 + 10.0 * i as f64, 155.0 + 10.0 * j as f64))) {
        shown.showTip(1);
        shown.wait(50.0);
        shown.mouse("mousemove", [x, y]);
        shown.chart.getZr().handler.dispatch("mousedown", &ZRRawEvent { zrX: x, zrY: y, ..Default::default() });
        shown.wait(50.0);
        for name in ["mouseup", "click"] {
            shown.mouse(name, [x, y]);
        }
        assert_eq!(clicked.take(), [2.0], "at {x}, {y}");
    }
}

#[test]
fn aLinkOpens() {
    let shown = Shown::new(r#"{"enterable": true, "position": [10, 10], "formatter": "<a href='https://a.b' target='_blank'>open</a>"}"#);
    let opened = Rc::new(RefCell::new(Vec::new()));
    let open = opened.clone();
    platform::setPlatformAPI(|p| p.openLink = Rc::new(move |link, target| open.borrow_mut().push(format!("{link} {target}"))));
    shown.showTip(1);
    for name in ["mousemove", "mousedown", "mouseup", "click"] {
        shown.mouse(name, [30.0, 31.0]);
    }
    assert_eq!(*opened.borrow(), ["https://a.b _blank"]);
}

#[test]
fn anImageOfTheChartHasNoTooltip() {
    let shown = Shown::new("{}");
    let count = Cell::new(0);
    let paint = |image: &ChartsImage| count.set(image.charts[0].zr.storage.getDisplayList(true, false).len());
    shown.chart.getDataURL(&DataURLOpts::default(), &paint);
    let before = count.get();
    shown.showTip(1);
    shown.chart.getDataURL(&DataURLOpts::default(), &paint);
    assert_eq!(count.get(), before);
    assert!(shown.isShown());
}

#[test]
fn aShadowIsNotSeenThroughTheBackground() {
    let shown = |color: &str| {
        let shown = Shown::new(&format!(r#"{{"backgroundColor": "{color}"}}"#));
        shown.showTip(1);
        tooltipOf(&shown.chart).children()
    };
    let blur = |el: &El| el.styleValue("shadowBlur").to_number();
    let opaque = shown("#fff");
    assert!(blur(&opaque[0]) > 0.0 && opaque[0].getClipPath().is_none());
    let translucent = shown("rgba(0,0,0,0.5)");
    let around = translucent[0].getClipPath().expect("the shadow is only around the tooltip");
    assert!(blur(&translucent[0]) > 0.0 && blur(&translucent[1]) == 0.0);
    let [_, _, width, height] = rectOf(&translucent[1]);
    assert!(around.contain(-1.0, height / 2.0) && !around.contain(width / 2.0, height / 2.0) && !around.contain(1.0, height / 2.0));
}

/// Upstream reads the tooltip option of a grid, a polar or a geo, but not that of a calendar or a matrix.
#[test]
fn everyCoordinateSystemHasATooltipOption() {
    let shown = Shown::new("{}");
    for option in [
        r#"{"tooltip": {}, "calendar": {"range": "2017-01", "tooltip": {"formatter": "of {c}"}},
            "series": [{"type": "scatter", "coordinateSystem": "calendar", "data": [["2017-01-10", 5]]}]}"#,
        r#"{"tooltip": {}, "matrix": {"x": {"data": ["a"]}, "y": {"data": ["b"]}, "tooltip": {"formatter": "of {c}"}},
            "series": [{"type": "scatter", "coordinateSystem": "matrix", "data": [["a", "b", 5]]}]}"#,
    ] {
        shown.chart.setOption(parse(option).unwrap(), SetOptionOpts { notMerge: true, ..Default::default() });
        shown.chart.getZr().flush();
        shown.showTip(0);
        assert!(shown.lines().concat().starts_with("of "), "{:?}", shown.lines());
    }
}

#[test]
fn brokenContentsAreShownSomehow() {
    let deep = "<div>".repeat(500) + "deep";
    let boxes = "<span style='float:left'>".repeat(40) + "boxes";
    let many = "<table><tr><td colspan='99999999'>".repeat(12) + "many";
    let contents = [
        "<", "</", "<b", "<b style=", "<b style='", "<b style='color'>x", "<!--", "<!-- <b>", "&", "&#", "&#x;", "&#xFFFFFFFF;", "&#0;", "</b>",
        "<br/", "<div style='width:-5px;padding:-3px;margin:-100px;font-size:-1px;line-height:-3'>x", "<td>x</td>", "<tr>", "<table>",
        "<div style='width:1e999px;height:NaNpx;font-size:1e30px'>x", "<img>", "<img src='x' width='-1' height='a'>", "<li>x", "<hr>",
        "<div style='display:flex'></div>", "<div style='display:flex;gap:1e9px'><b></b><b></b></div>", "\0", "é<b>é</b>日本<br>語",
        &deep, &boxes, &many,
    ];
    for content in contents {
        for css in ["", "width:0;white-space:normal", "width:50%;max-width:-3px", "white-space:normal;word-break:break-all;width:1px"] {
            let tooltip = Value::from(obj! { formatter: content.to_string(), extraCssText: css }).to_json();
            let shown = Shown::new(&tooltip);
            shown.showTip(1);
            assert!(shown.place().iter().all(|place| place.is_finite()), "{content:?} {css:?}: {:?}", shown.place());
            shown.chart.dispose();
        }
    }
}
