//! Reads frames like a host does.

use drawlist::format::{op, resource, verb, HEADER_WORDS, MAGIC, VERSION};
use std::collections::HashMap;

/// What a host has, with a text for each resource.
#[derive(Default)]
pub struct Host {
    pub paths: HashMap<u32, String>,
    pub texts: HashMap<u32, String>,
    pub fonts: HashMap<u32, String>,
    pub images: HashMap<u32, String>,
    pub rects: HashMap<u32, String>,
    pub surfaces: HashMap<u32, Vec<String>>,
    /// The opcodes of the last resource section
    pub received: Vec<u32>,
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
    pub fn load(&mut self, frame: &[u32]) -> Vec<String> {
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
                resource::DEFINE_RECTS => assert!(self.rects.insert(id, floats(&words[1..])).is_none()),
                resource::DEFINE_SQUARES => {
                    let squares = format!("size {} at {}", f(words[1]), floats(&words[2..]));
                    assert!(self.rects.insert(id, squares).is_none());
                }
                resource::DELETE_RECTS => assert!(self.rects.remove(&id).is_some()),
                resource::DEFINE_IMAGE_URL => assert!(self.images.insert(id, string(&words[1..])).is_none()),
                resource::DEFINE_IMAGE_SCENE => {
                    let ops = self.instructions(&words[4..]).join("; ");
                    assert!(self.images.insert(id, format!("{} [{ops}]", floats(&words[1..4]))).is_none());
                }
                resource::DEFINE_IMAGE_PIXELS => {
                    assert_eq!(words.len(), 3 + (words[1] * words[2]) as usize);
                    let pixels = words[3..].iter().map(|pixel| format!(" {pixel:08x}")).collect::<String>();
                    assert!(self.images.insert(id, format!("{}x{}{pixels}", words[1], words[2])).is_none());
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
                op::FILL_RECTS => {
                    format!("rects {}{}", self.rects[&w[0]], if w[1] == 1 { " compound" } else { "" })
                }
                op::FILL_PATH | op::STROKE_PATH => {
                    let name = if code == op::FILL_PATH { "fill" } else { "stroke" };
                    let shapes = w.get(1).map_or(String::new(), |subpaths| format!("shapes of {subpaths} "));
                    format!("{name} {shapes}{}", self.paths[&w[0]])
                }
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
