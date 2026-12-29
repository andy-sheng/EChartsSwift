//! Reads the frames like a host does, and compares what it would draw.

mod common;

use common::Host;
use drawlist::format::resource;
use drawlist::DrawListPainter;
use jsvalue::{obj, Object, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use zrender::core::platform;
use zrender::element::ElementHooks;
use zrender::graphic::helper::image::imageLoaded;
use zrender::graphic::shape::{CircleShape, RectShape};
use zrender::graphic::{CompoundPath, Group, IncrementalDisplayable, Path, PixelImage, SceneImage, TSpan, ZRImage, ZRText};
use zrender::{El, ZRender, ZRenderInitOpt};

struct Chart {
    zr: Rc<ZRender>,
    frames: Rc<RefCell<Vec<Vec<u32>>>>,
    host: Host,
}

impl Chart {
    fn new() -> Chart {
        let now = Rc::new(Cell::new(0.0));
        platform::setPlatformAPI(|p| p.getTime = Rc::new(move || now.replace(now.get() + 16.0)));
        let frames = Rc::new(RefCell::new(Vec::new()));
        let sink = frames.clone();
        let painter = DrawListPainter::new(200.0, 100.0, 2.0, move |frame| sink.borrow_mut().push(frame.to_vec()));
        let zr = ZRender::new(Box::new(painter), ZRenderInitOpt { ssr: true, ..Default::default() });
        Chart { zr, frames, host: Host::default() }
    }

    /// The instructions of the next frame
    fn frame(&mut self) -> Vec<String> {
        self.zr.refreshImmediately(true);
        let frame = self.frames.borrow_mut().pop().unwrap();
        self.host.load(&frame)
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64, style: Object) -> El {
    let el = Path::new(RectShape { x, y, width, height, ..Default::default() });
    el.setStyle(&style);
    el
}

fn circle(r: f64, fill: &'static str) -> El {
    let el = Path::new(CircleShape { r, ..Default::default() });
    el.setStyle(&obj! { fill: fill });
    el
}

#[test]
fn every_kind_of_element_and_state() {
    let mut chart = Chart::new();
    hostWithImages().set(true);
    chart.zr.setBackgroundColor("#fafafa".into());
    let el = rect(10.0, 20.0, 30.0, 40.0, obj! {
        fill: "#ff0000", stroke: "rgba(0,0,255,0.5)", lineWidth: 3, lineDash: vec![4.0, 2.0, 1.0], lineDashOffset: 7,
        lineCap: "round", lineJoin: "bevel", miterLimit: 4, opacity: 0.5, shadowBlur: 6, shadowOffsetX: 1,
        shadowOffsetY: 2, shadowColor: "rgba(0,0,0,0.25)", blend: "lighter"
    });
    el.attr(&obj! { x: 5 });
    chart.zr.add(&el);

    let stops = |a: &'static str, b: &'static str| -> Value {
        vec![Value::from(obj! { offset: 0, color: a }), obj! { offset: 1, color: b }.into()].into()
    };
    let gradient = obj! { type: "linear", x: 0, y: 0, x2: 1, y2: 0, colorStops: stops("#fff", "#000"), global: false };
    chart.zr.add(&rect(50.0, 0.0, 10.0, 10.0, obj! { fill: gradient, fillOpacity: 0.5 }));
    let gradient = obj! { type: "radial", x: 0.5, y: 0.5, r: 0.5, colorStops: stops("red", "blue") };
    chart.zr.add(&rect(0.0, 0.0, 10.0, 20.0, obj! { fill: gradient }));

    let text = TSpan::new(obj! {
        text: "数据 📈 a", x: 12, y: 34, font: "italic bold 13px sans-serif", fill: "#123456", stroke: "#fff", lineWidth: 2,
        textAlign: "center", textBaseline: "middle"
    });
    chart.zr.add(&text);

    let image = ZRImage::new(obj! {
        image: "a.png", x: 1, y: 2, width: 30, height: 40, sx: 1, sy: 1, sWidth: 4, sHeight: 5
    });
    chart.zr.add(&image);

    // Nothing of these is left.
    chart.zr.add(&rect(0.0, 0.0, 10.0, 10.0, obj! { fill: "none" }));
    chart.zr.add(&TSpan::new(obj! { text: "" }));
    let hidden = circle(1.0, "red");
    hidden.invisible.set(true);
    chart.zr.add(&hidden);

    let path = "M10 20L40 20L40 60L10 60Z";
    assert_eq!(chart.frame().join("\n"), [
        "save", "transform 1 0 0 1 5 0", "opacity 0.5", "shadow 6 1 2 40000000", "blend 1", "color ffff0000",
        &format!("fill {path}"), "color 800000ff", "line 3 cap 1 join 2 4 7 4 2 1 4 2 1", &format!("stroke {path}"),
        "restore",
        "save", "gradient 50 0 60 0 0:80ffffff 1:80000000", "fill M50 0L60 0L60 10L50 10Z", "restore",
        "save", "gradient 5 10 5 0:ffff0000 1:ff0000ff", "fill M0 0L10 0L10 20L0 20Z", "restore",
        // A text is stroked first by default.
        "save", "color ffffffff", "line 2 cap 0 join 0 2 0",
        "text 数据 📈 a (13 flags 3 family 0) at 12 34 align 1 baseline 2 stroke", "color ff123456",
        "text 数据 📈 a (13 flags 3 family 0) at 12 34 align 1 baseline 2", "restore",
        "save", "image a.png 1 1 4 5 1 2 30 40", "restore",
    ].join("\n"));
}

#[test]
fn elements_share_the_clip_of_their_group() {
    let mut chart = Chart::new();
    let group = Group::new();
    group.setClipPath(&rect(0.0, 0.0, 50.0, 50.0, Object::new()));
    for _ in 0..2 {
        group.add(&rect(1.0, 1.0, 1.0, 1.0, obj! { fill: "red" }));
    }
    chart.zr.add(&group);
    let fill = ["save", "color ffff0000", "fill M1 1L2 1L2 2L1 2Z", "restore"];
    let clip = ["save", "clip M0 0L50 0L50 50L0 50Z "];
    assert_eq!(chart.frame(), [&clip[..], &fill, &["save", fill[2], "restore"], &["restore"]].concat());

    // Nothing shows through a clip without an area.
    group.setClipPath(&rect(0.0, 0.0, 50.0, 0.0, Object::new()));
    assert_eq!(chart.frame(), [""; 0]);
}

#[test]
fn resources_are_sent_once_and_deleted_when_they_are_not_used() {
    let mut chart = Chart::new();
    let circles: Vec<El> = (0..20).map(|i| {
        let el = circle(1.0, "red");
        el.attr(&obj! { x: i * 5, y: 50 });
        chart.zr.add(&el);
        el
    }).collect();
    let fills = |log: &[String]| log.iter().filter(|line| line.starts_with("fill")).count();
    assert_eq!(fills(&chart.frame()), 20);
    assert_eq!(chart.host.received, [resource::DEFINE_PATH], "20 circles have the same geometry");

    circles[3].attr(&obj! { x: 99 });
    let log = chart.frame();
    assert_eq!((fills(&log), chart.host.received.len()), (20, 0));
    assert_eq!(log.iter().filter(|line| line.contains(" 99 ")).count(), 1);

    // Another radius for one of them, then only one is left.
    circles[3].setShape(&obj! { r: 2 });
    chart.frame();
    assert_eq!(chart.host.received, [resource::DEFINE_PATH]);
    circles.iter().skip(1).for_each(|el| chart.zr.remove(el));
    chart.frame();
    assert_eq!((chart.host.received.clone(), chart.host.paths.len()), (vec![resource::DELETE_PATH], 1));

    // Texts stay for a while, because labels blink and scroll.
    let label = TSpan::new(Object::new());
    chart.zr.add(&label);
    for i in 0..200 {
        label.setStyle(&obj! { text: i.to_string() });
        chart.frame();
        assert!(chart.host.texts.len() <= 64 && chart.host.fonts.len() == 1);
    }
}

#[test]
fn a_host_that_lost_its_resources_gets_them_again() {
    let frames = Rc::new(RefCell::new(Vec::new()));
    let sink = frames.clone();
    let painter = Rc::new(DrawListPainter::new(200.0, 100.0, 2.0, move |frame| sink.borrow_mut().push(frame.to_vec())));
    let storage = zrender::storage::Storage::default();
    storage.addRoot(&circle(5.0, "red"));
    use zrender::PainterBase;
    painter.refresh(&storage, true, false);
    painter.reset_resources();
    painter.refresh(&storage, true, false);
    let (first, second) = (Host::default().load(&frames.borrow()[0]), Host::default().load(&frames.borrow()[1]));
    assert_eq!(first, second);
}

#[test]
fn motion_blur_keeps_a_surface_for_its_zlevel_only() {
    let mut chart = Chart::new();
    chart.zr.add(&rect(0.0, 0.0, 10.0, 10.0, obj! { fill: "red" }));
    let moving = circle(3.0, "lime");
    moving.zlevel.set(1.0);
    chart.zr.add(&moving);
    chart.zr.configLayer(1.0, &obj! { motionBlur: true, lastFrameAlpha: 0.9 }.into());
    chart.frame();
    moving.attr(&obj! { x: 20 });
    let log = chart.frame();
    assert_eq!(log.len(), 5);
    assert!(log[4].starts_with("surface [fade 0.9; save; color ff00ff00; fill M3 0"), "{}", log[4]);
    assert!(log[4].contains("restore; fade 0.9; save; transform 1 0 0 1 20 0"), "{}", log[4]);

    // `clearLayer` starts the surface over, once.
    chart.zr.painter.clearLayer(1.0);
    moving.attr(&obj! { x: 40 });
    let log = chart.frame();
    assert!(!log[4].contains("transform 1 0 0 1 20 0") && log[4].contains("transform 1 0 0 1 40 0"), "{}", log[4]);
    moving.attr(&obj! { x: 60 });
    assert!(chart.frame()[4].contains("transform 1 0 0 1 40 0"));

    chart.zr.configLayer(1.0, &obj! { motionBlur: false }.into());
    assert_eq!(chart.frame().len(), 4 + 5);
    assert!(chart.host.surfaces.is_empty());
}

/// The colors that are painted, in their order, and those of a surface in brackets
fn colors(log: &[String]) -> String {
    let color = |line: &str| line.split("; ").filter_map(|op| op.split("color ff").nth(1)).collect::<Vec<_>>().join(" ");
    let parts = log.iter().map(|line| if line.starts_with("surface") { format!("[{}]", color(line)) } else { color(line) });
    parts.filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Adds a rect of an incremental series that has one of the colors 0 to 9.
fn add_part(group: &El, key: u32, color: u32) -> El {
    let el = rect(color as f64, 0.0, 1.0, 1.0, obj! { fill: format!("#{color}{color}{color}") });
    el.incremental.set(key);
    group.add(&el);
    el
}

#[test]
fn a_series_that_comes_in_parts_keeps_them_on_a_surface() {
    let mut chart = Chart::new();
    let [first, second] = [Group::new(), Group::new()];
    add_part(&first, 0, 0);
    let group = Group::new();
    [&first, &group, &second].iter().for_each(|group| chart.zr.add(group));
    add_part(&second, 0, 9);
    add_part(&group, 5, 1);
    add_part(&group, 5, 2);
    // Many series never get more. They need no surface.
    assert_eq!(colors(&chart.frame()), "000000 111111 222222 999999");
    assert_eq!(colors(&chart.frame()), "000000 111111 222222 999999");

    // The second part starts a surface with everything, and the following ones only add to it.
    add_part(&group, 5, 3);
    assert_eq!(colors(&chart.frame()), "000000 [111111 222222 333333] 999999");
    let changing = add_part(&group, 5, 4);
    let words = chart.frames.clone();
    chart.zr.refreshImmediately(true);
    let one_more = words.borrow().last().unwrap().len();
    let frame = words.borrow_mut().pop().unwrap();
    assert_eq!(colors(&chart.host.load(&frame)), "000000 [111111 222222 333333 444444] 999999");
    chart.frame();
    assert!(!chart.host.received.contains(&resource::UPDATE_SURFACE));
    for color in 5..8 {
        add_part(&group, 5, color);
        chart.zr.refreshImmediately(true);
        let frame = words.borrow_mut().pop().unwrap();
        assert!(frame.len() <= one_more, "a frame does not cost more the more parts there are");
        chart.host.load(&frame);
    }
    assert_eq!(colors(&chart.frame()), "000000 [111111 222222 333333 444444 555555 666666 777777] 999999");

    // Another element of the zlevel changes nothing here.
    second.childAt(0).unwrap().setStyle(&obj! { fill: "#888888" });
    assert_eq!(colors(&chart.frame()), "000000 [111111 222222 333333 444444 555555 666666 777777] 888888");
    assert!(!chart.host.received.contains(&resource::UPDATE_SURFACE));

    // A change of an element that is there draws all again, a removed one as well.
    changing.setStyle(&obj! { fill: "#aaaaaa" });
    assert_eq!(colors(&chart.frame()), "000000 [111111 222222 333333 aaaaaa 555555 666666 777777] 888888");
    group.remove(&changing);
    assert_eq!(colors(&chart.frame()), "000000 [111111 222222 333333 555555 666666 777777] 888888");

    // The hover layer is above everything. The surface does not change.
    let hovered = group.childAt(0).unwrap();
    hovered.ensureState("emphasis", |state| state.set("style", obj! { fill: "#bbbbbb" }));
    hovered.useStates(&["emphasis".into()], true, true);
    let log = chart.frame();
    assert_eq!(colors(&log), "000000 [111111 222222 333333 555555 666666 777777] 888888 bbbbbb");
    hovered.clearStates(true);
    assert_eq!(colors(&chart.frame()), "000000 [111111 222222 333333 555555 666666 777777] 888888");
    assert!(!chart.host.received.contains(&resource::UPDATE_SURFACE));

    // Another size, or a host that has lost everything, gets a new surface.
    chart.zr.resize(300.0, 100.0, 2.0);
    assert_eq!(colors(&chart.frame()), "000000 [111111 222222 333333 555555 666666 777777] 888888");
    assert_eq!(chart.host.surfaces.len(), 1);

    // The series starts again.
    group.removeAll();
    add_part(&group, 5, 1);
    assert_eq!(colors(&chart.frame()), "000000 111111 888888");
    assert!(chart.host.surfaces.is_empty());
    add_part(&group, 5, 2);
    assert_eq!(colors(&chart.frame()), "000000 [111111 222222] 888888");
    group.removeAll();
    assert_eq!(colors(&chart.frame()), "000000 888888");
    assert!(chart.host.surfaces.is_empty());
}

/// Upstream draws them on one canvas, where the later part of the first series is above the second one.
#[test]
fn series_that_come_in_parts_at_the_same_time_keep_their_order() {
    let mut chart = Chart::new();
    let groups = [Group::new(), Group::new()];
    groups.iter().for_each(|group| chart.zr.add(group));
    for part in 0..3 {
        add_part(&groups[0], 2, 1 + part);
        add_part(&groups[1], 3, 4 + part);
        // A label of the first series
        add_part(&groups[0], 0, 7 + part);
        chart.frame();
    }
    assert_eq!(colors(&chart.frame()), "[111111 222222 333333] [444444 555555 666666] 777777 888888 999999");

    // One of them starts again.
    groups[0].removeAll();
    add_part(&groups[0], 2, 0);
    assert_eq!(colors(&chart.frame()), "000000 [444444 555555 666666]");
}

/// `lighter` adds only to the elements of the same series. That must not change when the second part comes.
#[test]
fn a_series_that_blends_has_a_surface_from_the_start() {
    let mut chart = Chart::new();
    let group = Group::new();
    chart.zr.add(&group);
    add_part(&group, 2, 1).setBlend(&"lighter".into());
    assert_eq!(colors(&chart.frame()), "[111111]");
    assert!(chart.frame()[0].contains("blend 1"));
}

#[test]
fn an_incremental_displayable_adds_only_what_is_new() {
    let mut chart = Chart::new();
    let el = IncrementalDisplayable::new();
    el.addDisplayable(&circle(1.0, "lime"), false);
    el.addDisplayable(&circle(2.0, "lime"), false);
    chart.zr.add(&el);
    let log = chart.frame();
    let surface = log.iter().find(|line| line.starts_with("surface")).unwrap();
    assert_eq!(surface.matches("fill").count(), 2);

    // Only the circle that was added since the last frame is drawn; the surface keeps the others.
    el.addDisplayable(&circle(3.0, "lime"), false);
    let temporary = circle(4.0, "red");
    el.addDisplayable(&temporary, true);
    let log = chart.frame();
    let surface = log.iter().find(|line| line.starts_with("surface")).unwrap();
    assert_eq!(surface.matches("fade").count(), 2, "{surface}");
    assert_eq!(surface.matches("fill").count(), 4);
    assert_eq!(el.getTemporalDisplayables().len(), 0);

    // Starting over clears the surface.
    el.clearDisplayables();
    el.addDisplayable(&circle(5.0, "lime"), false);
    let log = chart.frame();
    let surface = log.iter().find(|line| line.starts_with("surface")).unwrap();
    assert_eq!(surface.matches("fade").count(), 1);
    assert_eq!(surface.matches("fill").count(), 1);

    // Without incremental elements the surface is deleted.
    chart.zr.remove(&el);
    let log = chart.frame();
    assert!(!log.iter().any(|line| line.starts_with("surface")));
    assert!(chart.host.surfaces.is_empty());
}

#[test]
fn a_scene_is_an_image() {
    let mut chart = Chart::new();
    let scene = Rc::new(SceneImage { scene: rect(0.0, 0.0, 2.0, 2.0, obj! { fill: "blue" }), width: 4.0, height: 4.0, dpr: 2.0 });
    let pattern = |scale: f64| obj! { image: Value::Native(scene.clone()), repeat: "repeat-x", scaleX: scale };
    chart.zr.add(&rect(0.0, 0.0, 9.0, 9.0, obj! { fill: pattern(1.0) }));
    chart.zr.add(&rect(0.0, 0.0, 9.0, 9.0, obj! { fill: pattern(2.0) }));
    let log = chart.frame();
    let image = "4 4 2 [save; color ff0000ff; fill M0 0L2 0L2 2L0 2Z; restore]";
    assert_eq!(log[1], format!("pattern {image} repeat 1 1 0 0 0 1 1"));
    assert_eq!(chart.host.received.iter().filter(|r| **r == resource::DEFINE_IMAGE_SCENE).count(), 1);
    // The host has drawn it, so the path of the scene is not needed any more.
    chart.frame();
    assert_eq!(chart.host.received, [resource::DELETE_PATH]);
}

#[test]
fn an_image_can_have_computed_pixels() {
    let mut chart = Chart::new();
    let pixels = Rc::new(PixelImage { width: 2, height: 1, pixels: vec![0xff0000ff, 0x80ff0000] });
    let image = |image: &Rc<PixelImage>, x: f64| ZRImage::new(obj! { image: Value::Native(image.clone()), x: x, width: 8 });
    let images = [image(&pixels, 1.0), image(&pixels, 20.0)];
    images.iter().for_each(|image| chart.zr.add(image));
    let log = chart.frame();
    // The height follows from the size of the image.
    let drawn = |x: f64| format!("image 2x1 ff0000ff 80ff0000 0 0 0 0 {x} 0 8 4");
    assert_eq!(log.iter().filter(|line| line.starts_with("image")).collect::<Vec<_>>(), [&drawn(1.0), &drawn(20.0)]);
    assert_eq!(chart.host.received, [resource::DEFINE_IMAGE_PIXELS]);

    // Without an area there is nothing to draw.
    let empty = Rc::new(PixelImage { width: 0, height: 5, pixels: Vec::new() });
    images.iter().for_each(|image| chart.zr.remove(image));
    chart.zr.add(&image(&empty, 1.0));
    assert!(!chart.frame().iter().any(|line| line.starts_with("image")));
    assert_eq!(chart.host.received, [resource::DELETE_IMAGE]);
}

#[test]
fn a_compound_path_is_one_path() {
    let mut chart = Chart::new();
    let parts = vec![circle(1.0, "red"), circle(2.0, "red")];
    let el = CompoundPath::new(parts.clone());
    el.setStyle(&obj! { fill: "red" });
    chart.zr.add(&el);
    let log = chart.frame();
    assert_eq!(log.len(), 4);
    assert_eq!(log[2].matches('M').count(), 2);

    // A pointer that moves over it does not paint it again, but a change of one of its parts does.
    let paints = |chart: &mut Chart| {
        el.getBoundingRect();
        chart.zr.flush();
        chart.frames.borrow_mut().drain(..).count()
    };
    chart.zr.flush();
    assert_eq!((paints(&mut chart), paints(&mut chart)), (0, 0));
    parts[0].setShape(&obj! { r: 3 });
    assert_eq!((paints(&mut chart), paints(&mut chart)), (1, 0));
}

#[test]
fn a_path_that_changes_while_it_is_clipped_is_built_later() {
    let mut chart = Chart::new();
    let group = Group::new();
    let el = rect(1.0, 1.0, 1.0, 1.0, obj! { fill: "red" });
    group.add(&el);
    chart.zr.add(&group);
    assert_eq!(chart.frame()[2], "fill M1 1L2 1L2 2L1 2Z");
    group.setClipPath(&rect(0.0, 0.0, 50.0, 0.0, Object::new()));
    el.setShape(&obj! { x: 5 });
    assert_eq!(chart.frame(), [""; 0]);
    group.setClipPath(&rect(0.0, 0.0, 50.0, 50.0, Object::new()));
    assert!(chart.frame().iter().any(|line| line == "fill M5 1L6 1L6 2L5 2Z"));
}

#[test]
fn a_background_can_be_a_gradient_or_a_pattern() {
    let mut chart = Chart::new();
    let stops: Value = vec![Value::from(obj! { offset: 0, color: "red" }), obj! { offset: 1, color: "blue" }.into()].into();
    chart.zr.setBackgroundColor(obj! { type: "linear", x: 0, y: 0, x2: 0, y2: 1, colorStops: stops }.into());
    chart.zr.add(&circle(1.0, "lime"));
    let log = chart.frame();
    // The gradient refers to the whole frame of 200 × 100.
    assert_eq!(log[0], "gradient 0 0 0 100 0:ffff0000 1:ff0000ff");
    assert_eq!(log[1], "rects 0 0 200 100");

    let known = hostWithImages();
    chart.zr.setBackgroundColor(obj! { image: "bg.png", repeat: "repeat" }.into());
    let log = chart.frame();
    assert!(!log.iter().any(|line| line.starts_with("pattern")), "{log:?}");
    known.set(true);
    assert!(imageLoaded("bg.png"));
    let log = chart.frame();
    assert_eq!(log[0], "pattern bg.png repeat 3 1 0 0 0 1 1");
    assert_eq!(log[1], "rects 0 0 200 100");
}

#[test]
fn the_symbols_of_a_large_series_are_rects_in_bulk() {
    struct Boost;
    impl ElementHooks for Boost {
        fn largeSymbolBoostRects(&self, _el: &El) -> Option<Vec<f64>> {
            Some(vec![0.0, 0.0, 2.0, 2.0, 5.0, 5.0, 2.0, 2.0, f64::NAN, 0.0, 2.0, 2.0])
        }
    }
    let mut chart = Chart::new();
    let el = rect(0.0, 0.0, 1.0, 1.0, obj! { fill: "red", stroke: "blue", lineWidth: 1 });
    el.setHooks(Boost);
    chart.zr.add(&el);
    // Equal sizes are sent as squares, by their centers; NaN is left out; the boost issues no stroke.
    let log = chart.frame();
    assert_eq!(log[1..3], ["color ffff0000".to_string(), "rects size 2 at 1 1 6 6".to_string()]);

    // An unchanged buffer is not sent again; a changed one replaces it.
    chart.frame();
    assert!(!chart.host.received.contains(&resource::DEFINE_SQUARES));
    el.dirty();
    chart.frame();
    assert_eq!(chart.host.rects.len(), 1);

    // A decal fills the same rects with its pattern.
    hostWithImages().set(true);
    el.setStyle(&obj! { decal: Value::from(obj! { image: "dots.png", repeat: "repeat" }) });
    let log = chart.frame();
    let pattern = log.iter().position(|line| line.starts_with("pattern dots.png")).expect("a decal");
    assert_eq!(log[pattern + 1], "rects size 2 at 1 1 6 6");
    assert_eq!(chart.host.rects.len(), 1);
}

#[test]
fn a_path_of_many_symbols_says_so() {
    struct Symbols;
    impl ElementHooks for Symbols {
        fn largeSymbolSubpaths(&self, _el: &El) -> u32 {
            2
        }
    }
    let mut chart = Chart::new();
    let el = rect(0.0, 0.0, 1.0, 1.0, obj! { fill: "red", stroke: "blue", lineWidth: 1 });
    el.setHooks(Symbols);
    chart.zr.add(&el);
    let log = chart.frame();
    assert!(log.iter().any(|line| line.starts_with("fill shapes of 2 ")), "{log:?}");
    assert!(log.iter().any(|line| line.starts_with("stroke shapes of 2 ")), "{log:?}");
    // A part of a path is a new path.
    el.setStyle(&obj! { strokePercent: 0.5 });
    let log = chart.frame();
    assert!(log.iter().any(|line| line.starts_with("fill ")) && !log.iter().any(|line| line.contains("shapes")), "{log:?}");
}

/// The images of this host have a size of 8 × 4 as soon as the flag is set.
fn hostWithImages() -> Rc<Cell<bool>> {
    let known = Rc::new(Cell::new(false));
    let flag = known.clone();
    platform::setPlatformAPI(|p| p.imageSize = Rc::new(move |_| flag.get().then_some([8.0, 4.0])));
    known
}

#[test]
fn an_image_that_arrives_later_lays_out_and_paints_again() {
    let mut chart = Chart::new();
    let known = hostWithImages();
    let image = ZRImage::new(obj! { image: "photo.png", x: 1, y: 2 });
    chart.zr.add(&image);
    // The host does not have the image yet, so there is no size and nothing to draw.
    let log = chart.frame();
    assert!(!log.iter().any(|line| line.starts_with("image")), "{log:?}");

    known.set(true);
    assert!(imageLoaded("photo.png"));
    assert!(!imageLoaded("photo.png"), "asks only once");
    let log = chart.frame();
    assert!(log.iter().any(|line| line.starts_with("image photo.png 0 0 0 0 1 2 8 4")), "{log:?}");
}

#[test]
fn what_is_painted_with_an_image_waits_for_it() {
    let mut chart = Chart::new();
    let known = hostWithImages();
    // This one has a size of its own, and only its pixels are missing.
    let image = ZRImage::new(obj! { image: "photo.png", x: 1, y: 2, width: 3, height: 3 });
    let filled = rect(0.0, 0.0, 9.0, 9.0, obj! { fill: obj! { image: "tile.png", repeat: "repeat" } });
    chart.zr.add(&image);
    chart.zr.add(&filled);
    let painted = |log: &[String]| log.iter().filter(|line| line.starts_with("image") || line.starts_with("pattern")).count();
    assert_eq!(painted(&chart.frame()), 0);

    let laidOut = Rc::new(Cell::new(0));
    let count = laidOut.clone();
    chart.zr.handler.events.on("imageloaded", move |_| count.set(count.get() + 1));
    known.set(true);
    assert!(imageLoaded("photo.png"));
    assert_eq!(painted(&chart.frame()), 1);
    assert!(imageLoaded("tile.png"));
    assert_eq!(painted(&chart.frame()), 2);
    assert_eq!(laidOut.get(), 0, "no size comes from them");

    // The icon of a label is as wide as its image.
    known.set(false);
    let icon = obj! { height: 12, backgroundColor: obj! { image: "icon.png" } };
    let text = ZRText::new(obj! { text: "{icon|}", rich: obj! { icon: icon } });
    chart.zr.add(&text);
    chart.frame();
    assert_eq!(text.getBoundingRect().width, 0.0);
    known.set(true);
    assert!(imageLoaded("icon.png"));
    assert_eq!(laidOut.get(), 1);
    assert_eq!(text.getBoundingRect().width, 24.0);
    assert_eq!(painted(&chart.frame()), 3);
}
