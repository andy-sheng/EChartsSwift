//! Reads the frames like a host does, and compares what it would draw.

use drawlist::format::{op, resource, verb, HEADER_WORDS, MAGIC, VERSION};
use drawlist::DrawListPainter;
use jsvalue::{obj, Object, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use zrender::core::platform;
use zrender::graphic::shape::{CircleShape, RectShape};
use zrender::graphic::{CompoundPath, Group, Path, SceneImage, TSpan, ZRImage};
use zrender::{El, ZRender, ZRenderInitOpt};

/// What a host has, with a text for each resource.
#[derive(Default)]
struct Host {
    paths: HashMap<u32, String>,
    texts: HashMap<u32, String>,
    fonts: HashMap<u32, String>,
    images: HashMap<u32, String>,
    surfaces: HashMap<u32, Vec<String>>,
    /// The opcodes of the last resource section
    received: Vec<u32>,
}

fn f(word: u32) -> f32 {
    // Rounded, for tests that are easy to read
    (f32::from_bits(word) * 1000.0).round() / 1000.0
}

fn floats(words: &[u32]) -> String {
    words.iter().map(|w| f(*w).to_string()).collect::<Vec<_>>().join(" ")
}

fn string(words: &[u32]) -> String {
    let units: Vec<u16> = words[1..].iter().flat_map(|w| [*w as u16, (*w >> 16) as u16]).collect();
    assert_eq!(units.len().div_ceil(2), (words[0] as usize).div_ceil(2));
    String::from_utf16(&units[..words[0] as usize]).unwrap()
}

fn path(words: &[u32]) -> String {
    let mut segments = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let (name, count) = match words[i] {
            verb::MOVE => ("M", 2),
            verb::LINE => ("L", 2),
            verb::QUAD => ("Q", 4),
            verb::CUBIC => ("C", 6),
            verb::CLOSE => ("Z", 0),
            other => panic!("verb {other}"),
        };
        assert!(i > 0 || name == "M");
        segments.push(format!("{name}{}", floats(&words[i + 1..i + 1 + count])));
        i += 1 + count;
    }
    segments.concat()
}

impl Host {
    /// Returns the instructions of the frame.
    fn load(&mut self, frame: &[u32]) -> Vec<String> {
        assert_eq!(frame[..2], [MAGIC, VERSION]);
        let drawing = HEADER_WORDS + frame[6] as usize;
        assert_eq!(frame.len(), drawing + frame[7] as usize);
        self.received.clear();
        let mut i = HEADER_WORDS;
        while i < drawing {
            let (code, count) = (frame[i], frame[i + 1] as usize);
            let words = &frame[i + 2..i + 2 + count];
            let id = words[0];
            self.received.push(code);
            match code {
                resource::DEFINE_PATH => assert!(self.paths.insert(id, path(&words[1..])).is_none()),
                resource::DELETE_PATH => assert!(self.paths.remove(&id).is_some()),
                resource::DEFINE_TEXT => assert!(self.texts.insert(id, string(&words[1..])).is_none()),
                resource::DELETE_TEXT => assert!(self.texts.remove(&id).is_some()),
                resource::DEFINE_FONT => {
                    let font = format!("{} flags {} family {}{}", f(words[1]), words[2], words[3], string(&words[4..]));
                    assert!(self.fonts.insert(id, font).is_none());
                }
                resource::DELETE_FONT => assert!(self.fonts.remove(&id).is_some()),
                resource::DEFINE_IMAGE_URL => assert!(self.images.insert(id, string(&words[1..])).is_none()),
                resource::DEFINE_IMAGE_SCENE => {
                    let ops = self.instructions(&words[4..]).join("; ");
                    assert!(self.images.insert(id, format!("{} [{ops}]", floats(&words[1..4]))).is_none());
                }
                resource::DELETE_IMAGE => assert!(self.images.remove(&id).is_some()),
                resource::UPDATE_SURFACE => {
                    let ops = self.instructions(&words[3..]);
                    let surface = self.surfaces.entry(id).or_default();
                    if words[1] == 1 {
                        surface.clear();
                    }
                    surface.push(format!("fade {}", f(words[2])));
                    surface.extend(ops);
                }
                resource::DELETE_SURFACE => assert!(self.surfaces.remove(&id).is_some()),
                other => panic!("resource {other}"),
            }
            i += 2 + count;
        }
        self.instructions(&frame[drawing..])
    }

    fn instructions(&self, words: &[u32]) -> Vec<String> {
        let mut result = Vec::new();
        let mut depth = 0;
        let mut i = 0;
        while i < words.len() {
            let (code, count) = (words[i] & 0xff, (words[i] >> 8) as usize);
            let w = &words[i + 1..i + 1 + count];
            result.push(match code {
                op::SAVE => {
                    depth += 1;
                    "save".into()
                }
                op::RESTORE => {
                    depth -= 1;
                    assert!(depth >= 0);
                    "restore".into()
                }
                op::TRANSFORM => format!("transform {}", floats(w)),
                op::OPACITY => format!("opacity {}", floats(w)),
                op::SHADOW => format!("shadow {} {:08x}", floats(&w[..3]), w[3]),
                op::BLEND => format!("blend {}", w[0]),
                op::CLIP_PATH => format!("clip {} {}", self.paths[&w[0]], floats(&w[1..])),
                op::CLIP_ALL => "clip all".into(),
                op::PAINT_COLOR => format!("color {:08x}", w[0]),
                op::PAINT_LINEAR_GRADIENT | op::PAINT_RADIAL_GRADIENT => {
                    let n = if code == op::PAINT_LINEAR_GRADIENT { 4 } else { 3 };
                    let stops = w[n..].chunks(2).map(|s| format!(" {}:{:08x}", f(s[0]), s[1])).collect::<String>();
                    format!("gradient {}{stops}", floats(&w[..n]))
                }
                op::PAINT_PATTERN => format!("pattern {} repeat {} {}", self.images[&w[0]], w[1], floats(&w[2..])),
                op::STROKE_STYLE => {
                    format!("line {} cap {} join {} {}", f(w[0]), w[1] & 0xff, w[1] >> 8, floats(&w[2..]))
                }
                op::FILL_PATH => format!("fill {}", self.paths[&w[0]]),
                op::STROKE_PATH => format!("stroke {}", self.paths[&w[0]]),
                op::DRAW_TEXT => format!(
                    "text {} ({}) at {} align {} baseline {}{}",
                    self.texts[&w[0]], self.fonts[&w[1]], floats(&w[2..4]), w[4] & 0xff, w[4] >> 8,
                    if w[5] == 1 { " stroke" } else { "" }
                ),
                op::DRAW_IMAGE => format!("image {} {}", self.images[&w[0]], floats(&w[1..])),
                op::BEGIN_LAYER => "layer".into(),
                op::END_LAYER => "end layer".into(),
                op::DRAW_SURFACE => format!("surface [{}]", self.surfaces[&w[0]].join("; ")),
                other => panic!("instruction {other}"),
            });
            i += 1 + count;
        }
        assert_eq!((i, depth), (words.len(), 0));
        result
    }
}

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

    chart.zr.configLayer(1.0, &obj! { motionBlur: false }.into());
    assert_eq!(chart.frame().len(), 4 + 5);
    assert!(chart.host.surfaces.is_empty());
}

#[test]
fn incremental_elements_are_one_layer() {
    let mut chart = Chart::new();
    for i in 0..4 {
        let el = rect(i as f64, 0.0, 1.0, 1.0, obj! { fill: "red" });
        el.incremental.set((i == 1 || i == 2) as u32);
        chart.zr.add(&el);
    }
    let log = chart.frame();
    let begin = log.iter().position(|line| line == "layer").unwrap();
    let end = log.iter().position(|line| line == "end layer").unwrap();
    let fills = |log: &[String]| log.iter().filter(|line| line.starts_with("fill")).count();
    assert_eq!([&log[..begin], &log[begin..end], &log[end..]].map(fills), [1, 2, 1]);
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
fn a_compound_path_is_one_path() {
    let mut chart = Chart::new();
    let el = CompoundPath::new(vec![circle(1.0, "red"), circle(2.0, "red")]);
    el.setStyle(&obj! { fill: "red" });
    chart.zr.add(&el);
    let log = chart.frame();
    assert_eq!(log.len(), 4);
    assert_eq!(log[2].matches('M').count(), 2);
}
