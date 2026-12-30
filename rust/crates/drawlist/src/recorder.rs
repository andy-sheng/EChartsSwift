//! Writes the instructions that draw a display list.

use crate::font::Font;
use crate::format::{self, float, op};
use crate::paint::{self, Style};
use crate::resources::Resources;
use jsvalue::Value;
use std::cell::RefCell;
use std::rc::Rc;
use zrender::element::Kind;
use zrender::graphic::constants::REDRAW_BIT;
use zrender::graphic::helper::image::{sizeOf, sizeOfLoading};
use zrender::graphic::SceneImage;
use zrender::storage::Storage;
use zrender::{El, Element};

pub struct Recorder {
    pub width: f64,
    pub height: f64,
    pub dpr: f64,
    pub resources: Rc<RefCell<Resources>>,

    /// Where the drawing instructions go: the frame, or a scene or surface that is recorded for the resource section.
    ops: Vec<u32>,
    /// Where the open `SAVE`s are
    saves: Vec<usize>,
    /// Where the last instruction ends that is visible
    drawn_end: usize,

    /// What the host has as its paint and stroke style, to not send them again for each element.
    sent_paint: Vec<u32>,
    sent_stroke: Vec<u32>,

    /// The clip paths in effect. The host has one saved state for them if there are any.
    clips: Vec<El>,
    /// Nothing can show through the clip, so the elements are skipped.
    all_clipped: bool,

    /// The transform of a chart that is a part of the frame
    part: Option<[f64; 6]>,
}

impl Recorder {
    pub fn new(width: f64, height: f64, dpr: f64) -> Recorder {
        Recorder::with(width, height, dpr, Rc::default())
    }

    fn with(width: f64, height: f64, dpr: f64, resources: Rc<RefCell<Resources>>) -> Recorder {
        Recorder {
            width,
            height,
            dpr,
            resources,
            ops: Vec::new(),
            saves: Vec::new(),
            drawn_end: 0,
            sent_paint: Vec::new(),
            sent_stroke: Vec::new(),
            clips: Vec::new(),
            all_clipped: false,
            part: None,
        }
    }

    // ------------------------------------------------------------------ Frames

    /// Ends the frame and returns it.
    pub fn take_frame(&mut self, background: u32) -> Vec<u32> {
        self.finish_clips();
        let resources = self.resources.borrow_mut().take();
        let mut frame = Vec::with_capacity(format::HEADER_WORDS + resources.len() + self.ops.len());
        frame.extend([format::MAGIC, format::VERSION, float(self.width), float(self.height), float(self.dpr), background]);
        frame.extend([resources.len() as u32, self.ops.len() as u32]);
        frame.extend_from_slice(&resources);
        frame.extend_from_slice(&self.ops);
        self.start_section();
        frame
    }

    /// The host has lost all resources and surfaces. The next frame has everything again.
    pub fn reset_resources(&mut self) {
        self.resources.borrow_mut().reset();
        self.start_section();
    }

    fn start_section(&mut self) {
        self.ops.clear();
        self.saves.clear();
        self.drawn_end = 0;
        self.forget_paint();
    }

    fn forget_paint(&mut self) {
        self.sent_paint.clear();
        self.sent_stroke.clear();
    }

    /// Draws on the surface `id`, whose pixels stay from frame to frame. An update that would neither
    /// clear nor draw is not sent.
    pub fn update_surface(&mut self, id: u32, clear: bool, fade: f64, draw: impl FnOnce(&mut Recorder)) {
        let mut recorder = Recorder::with(self.width, self.height, self.dpr, self.resources.clone());
        if let Some(matrix) = self.part {
            // The surface is as large as the frame.
            recorder.put(op::TRANSFORM, &matrix.map(float));
        }
        draw(&mut recorder);
        recorder.finish_clips();
        self.resources.borrow_mut().update_surface(id, clear, fade, &recorder.ops);
    }

    pub fn draw_surface(&mut self, id: u32) {
        self.finish_clips();
        self.draw(op::DRAW_SURFACE, &[id]);
    }

    // ------------------------------------------------------------------ Instructions

    fn put(&mut self, op: u32, arguments: &[u32]) {
        self.ops.push(op | (arguments.len() as u32) << 8);
        self.ops.extend_from_slice(arguments);
    }

    fn draw(&mut self, op: u32, arguments: &[u32]) {
        self.put(op, arguments);
        self.drawn_end = self.ops.len();
    }

    fn save(&mut self) {
        self.saves.push(self.ops.len());
        self.put(op::SAVE, &[]);
    }

    fn restore(&mut self) {
        match self.saves.pop() {
            // Many elements have an empty path or no paint. Nothing is left of them.
            Some(start) if self.drawn_end <= start => {
                self.ops.truncate(start);
                // The host does not get the paints that were in there.
                self.forget_paint();
            }
            _ => self.put(op::RESTORE, &[]),
        }
    }

    // ------------------------------------------------------------------ Elements

    /// Draws elements in their order. The painter has already split them into layers.
    pub fn draw_list(&mut self, list: &[El]) {
        for el in list {
            self.draw_element(el, false);
        }
        self.finish_clips();
    }

    /// Draws the elements of the hover layer, which is above everything.
    pub fn draw_hover_list(&mut self, list: &[El]) {
        for el in list {
            if let Some(style) = el.__hoverStyle.borrow().as_ref().filter(|_| el.__inHover.get()) {
                self.draw_with(el, style);
            }
        }
        self.finish_clips();
    }

    /// Draws what an incremental displayable has beyond `from`: its displayables from there on and the temporary ones.
    /// The displayables carry their own transforms; the element itself only contributes its clip.
    ///
    /// upstream: `brushIncremental` of canvas/graphic.ts
    fn draw_incremental(&mut self, el: &El, from: usize) {
        self.set_clips(el);
        if self.all_clipped {
            return;
        }
        for displayable in el.pendingDisplayables(from) {
            self.draw_element(&displayable, false);
        }
    }

    /// `retained`: what the element has drawn before is still there, so one that grows only adds its new part.
    pub(crate) fn draw_element(&mut self, el: &El, retained: bool) {
        if !el.shouldBePainted(self.width, self.height, false, false) {
            // Other dirty bits should not be cleared, otherwise it cause the shape can not be updated in this case.
            el.__dirty.set(el.__dirty.get() & !REDRAW_BIT);
            el.__isRendered.set(false);
            return;
        }
        self.set_clips(el);
        if self.all_clipped {
            // The path still has to be updated when something of it can be seen.
            el.__dirty.set(el.__dirty.get() & !REDRAW_BIT);
            el.__isRendered.set(false);
            return;
        }
        el.beforeBrush(retained);
        if el.asIncremental().is_some() {
            self.draw_incremental(el, if retained { el.getCursor() } else { 0 });
            el.innerAfterBrush();
            el.clearTemporalDisplayables();
            el.notClear.set(true);
        } else {
            let style = el.style().clone();
            self.draw_with(el, &style);
        }
        el.afterBrush();
        el.__dirty.set(0);
        el.__isRendered.set(true);
    }

    fn draw_with(&mut self, el: &El, style: &jsvalue::Object) {
        self.set_clips(el);
        if self.all_clipped {
            return;
        }
        let style = Style { el, values: style };
        self.save();
        self.bind_state(style);
        match &el.kind {
            Kind::Path(_) => self.draw_path(style),
            Kind::TSpan => self.draw_text(style),
            Kind::Image(_) => self.draw_image(style),
            Kind::Group(_) | Kind::Text(_) | Kind::Incremental(_) => {}
        }
        self.restore();
    }

    /// Keeps the clip of the previous element while the next one has the same clip paths. A clip that is not a rectangle
    /// costs far more than a typical element, so the clip of a group must not be applied again for each child.
    fn set_clips(&mut self, el: &Element) {
        let clips = el.__clipPaths.borrow();
        if clips.len() == self.clips.len() && clips.iter().zip(&self.clips).all(|(a, b)| Rc::ptr_eq(a, b)) {
            return;
        }
        self.finish_clips();
        if clips.is_empty() {
            return;
        }
        // The clips are in global space, so this runs at the base transform, before that of any element.
        self.save();
        self.clips = clips.clone();
        for clip in clips.iter() {
            self.all_clipped |= clip.isZeroArea();
            match self.path_of(clip, 1.0) {
                0 => {
                    self.all_clipped = true;
                    self.put(op::CLIP_ALL, &[]);
                }
                id => {
                    let mut words = vec![id];
                    words.extend(clip.transform().iter().flatten().map(|v| float(*v)));
                    self.put(op::CLIP_PATH, &words);
                }
            }
        }
    }

    fn finish_clips(&mut self) {
        if !self.clips.is_empty() {
            self.clips.clear();
            self.restore();
        }
        self.all_clipped = false;
    }

    /// Sets the state that every kind of element has.
    fn bind_state(&mut self, style: Style) {
        if let Some(m) = style.el.transform() {
            self.put(op::TRANSFORM, &m.map(float));
        }
        let opacity = style.number("opacity", 1.0);
        if opacity != 1.0 {
            self.put(op::OPACITY, &[float(opacity)]);
        }
        if let Some(shadow) = paint::shadow(style) {
            self.put(op::SHADOW, &shadow);
        }
        let blend = paint::blend(style);
        if blend != 0 {
            self.put(op::BLEND, &[blend]);
        }
    }

    fn path_of(&mut self, el: &Element, percent: f64) -> u32 {
        let threshold = el.asPath().map_or(0.0, |path| path.segmentIgnoreThreshold.get());
        let [sx, sy] = if threshold > 0.0 { el.tf().getGlobalScale() } else { [1.0, 1.0] };
        let dpr = self.dpr;
        let id = el.withPath(|path| {
            // A line with many points leaves out the segments that are shorter than the threshold. Upstream sets the dpr
            // after the scale, so its first draw of a path still takes 1 for it; here it is like the following ones.
            path.setDPR(dpr);
            path.setScale(sx, sy, threshold);
            self.resources.borrow_mut().path(el.id, path, percent)
        });
        id.unwrap_or(0)
    }

    fn draw_path(&mut self, style: Style) {
        let has_paint = |key: &str| !matches!(style.get(key), Value::Undefined | Value::Null) && !style.get(key).is("none");
        if !(has_paint("fill") || has_paint("stroke") && style.number("lineWidth", 0.0) > 0.0) {
            // The path has to be up to date after it was painted.
            style.el.withPath(|_| {});
            return;
        }
        // The symbols of a large series are rects in bulk, not a path. The boost issues no stroke. A decal is a pattern on
        // the same rects.
        let el = style.el.decalHost().unwrap_or_else(|| style.el.el());
        if let Some(hooks) = el.hooks() {
            let sent = if el.shapeChanged() { None } else { self.resources.borrow_mut().element_rects(el.id) };
            let rects = sent.or_else(|| {
                let rects = hooks.largeSymbolBoostRects(&el)?;
                Some(self.resources.borrow_mut().define_element_rects(el.id, &rects))
            });
            if let Some(rects) = rects {
                return self.fill_rects(style, rects, hooks.largeRectsAreCompound(&el));
            }
        }
        // Fill and stroke both follow the part that is left of the path: "Not support separate fill and stroke".
        let percent = style.number("strokePercent", 1.0);
        let path = self.path_of(style.el, if percent < 1.0 { percent } else { 1.0 });
        if path == 0 {
            return;
        }
        // 20 000 symbols that overlap take seconds in Core Graphics, if it does not draw them in parts.
        let subpaths = if percent < 1.0 { 0 } else { style.el.hooks().map_or(0, |hooks| hooks.largeSymbolSubpaths(&style.el.el())) };
        let arguments: &[u32] = if subpaths > 0 { &[path, subpaths] } else { &[path] };
        let order = if style.get("strokeFirst").truthy() { [true, false] } else { [false, true] };
        for stroking in order {
            if stroking {
                let Some(stroke) = paint::stroke(style) else { continue };
                if self.set_paint(style, "stroke", "strokeOpacity") {
                    self.set_stroke(stroke);
                    self.draw(op::STROKE_PATH, arguments);
                }
            } else if self.set_paint(style, "fill", "fillOpacity") {
                self.draw(op::FILL_PATH, arguments);
            }
        }
    }

    /// Fills rectangles in bulk, as one path where they overlap when `compound`.
    fn fill_rects(&mut self, style: Style, rects: u32, compound: bool) {
        if rects != 0 && self.set_paint(style, "fill", "fillOpacity") {
            self.draw(op::FILL_RECTS, &[rects, compound as u32]);
        }
    }

    /// ECharts' background when it is a gradient or a pattern, under everything (canvas/Layer.ts `clear`).
    pub fn draw_background(&mut self, background: &Value) {
        let Some(words) = paint::background(self, background) else { return };
        self.put(words[0], &words[1..]);
        self.sent_paint = words;
        let id = self.resources.borrow_mut().rects([0.0, 0.0, self.width, self.height]);
        self.draw(op::FILL_RECTS, &[id, 0]);
    }

    /// A background of any kind, for a chart that is a part of a frame
    pub fn fill_background(&mut self, background: &Value) {
        let Some(color) = background.as_str() else { return self.draw_background(background) };
        let Some(color) = paint::argb(color, 1.0).filter(|color| color >> 24 != 0) else { return };
        let words = vec![op::PAINT_COLOR, color];
        self.put(words[0], &words[1..]);
        self.sent_paint = words;
        let id = self.resources.borrow_mut().rects([0.0, 0.0, self.width, self.height]);
        self.draw(op::FILL_RECTS, &[id, 0]);
    }

    /// Draws a chart of this size on a part of the frame. `matrix`: from the units of the chart to those of the frame.
    pub fn draw_part(&mut self, matrix: [f64; 6], [width, height]: [f64; 2], draw: impl FnOnce(&mut Recorder)) {
        self.finish_clips();
        let of_frame = [self.width, self.height];
        [self.width, self.height] = [width, height];
        self.part = Some(matrix);
        self.save();
        self.put(op::TRANSFORM, &matrix.map(float));
        let clip = self.resources.borrow_mut().rect_path([width, height]);
        self.put(op::CLIP_PATH, &[clip]);
        draw(self);
        self.finish_clips();
        self.restore();
        self.part = None;
        [self.width, self.height] = of_frame;
    }

    fn draw_text(&mut self, style: Style) {
        let text = style.get("text");
        if text.is_nullish() {
            return;
        }
        let text = text.to_js_string();
        let (x, y) = (style.number("x", 0.0), style.number("y", 0.0));
        let font = Font::parse(style.get("font").as_str().unwrap_or(""));
        if text.is_empty() || !x.is_finite() || !y.is_finite() || font.size <= 0.0 {
            return;
        }
        let placement = paint::text_placement(style);
        let order = if style.get("strokeFirst").truthy() { [true, false] } else { [false, true] };
        for stroking in order {
            let (key, opacity_key) = if stroking { ("stroke", "strokeOpacity") } else { ("fill", "fillOpacity") };
            // Upstream does not paint a text with a gradient or a pattern either: it takes the color set before.
            if style.get(key).as_str().is_none() {
                continue;
            }
            let stroke = if stroking { paint::stroke(style) } else { None };
            if stroking && stroke.is_none() || !self.set_paint(style, key, opacity_key) {
                continue;
            }
            if let Some(stroke) = stroke {
                self.set_stroke(stroke);
            }
            let (text, font) = {
                let mut resources = self.resources.borrow_mut();
                (resources.text(&text), resources.font(&font))
            };
            self.draw(op::DRAW_TEXT, &[text, font, float(x), float(y), placement, stroking as u32]);
        }
    }

    fn draw_image(&mut self, style: Style) {
        let [width, height] = style.el.getImageSize();
        if !(width > 0.0 && height > 0.0) {
            return;
        }
        let Some(image) = self.image(&style.get("image"), Some(style.el)) else { return };
        let number = |key: &str| style.number(key, 0.0);
        let [sx, sy, source_width, source_height] = ["sx", "sy", "sWidth", "sHeight"].map(number);
        let source = if source_width != 0.0 && source_height != 0.0 {
            [sx, sy, source_width, source_height]
        } else if sx != 0.0 && sy != 0.0 {
            [sx, sy, width - sx, height - sy]
        } else {
            [0.0; 4]
        };
        let mut words = vec![image];
        words.extend(source.into_iter().chain([number("x"), number("y"), width, height]).map(float));
        self.draw(op::DRAW_IMAGE, &words);
    }

    // ------------------------------------------------------------------ Paint

    /// Returns false if there is nothing to paint with.
    fn set_paint(&mut self, style: Style, key: &str, opacity_key: &str) -> bool {
        let Some(words) = paint::paint(self, style, key, opacity_key) else { return false };
        if words != self.sent_paint {
            self.put(words[0], &words[1..]);
            self.sent_paint = words;
        }
        true
    }

    fn set_stroke(&mut self, words: Vec<u32>) {
        if words != self.sent_stroke {
            self.put(words[0], &words[1..]);
            self.sent_stroke = words;
        }
    }

    /// The id of the image, or None as long as the host does not have it. `el` is painted again then.
    pub(crate) fn image(&mut self, image: &Value, el: Option<&Element>) -> Option<u32> {
        let has = || match el {
            Some(el) => sizeOfLoading(image, el).is_some(),
            None => sizeOf(image).is_some(),
        };
        let found = self.resources.borrow_mut().image(image, has);
        match found {
            Ok(id) => Some(id),
            Err(None) => None,
            Err(Some(scene)) => {
                let ops = self.record_scene(&scene);
                Some(self.resources.borrow_mut().define_scene(&scene, &ops))
            }
        }
    }

    fn record_scene(&self, scene: &SceneImage) -> Vec<u32> {
        let mut recorder = Recorder::with(scene.width, scene.height, scene.dpr, self.resources.clone());
        let storage = Storage::default();
        storage.addRoot(&scene.scene);
        recorder.draw_list(&storage.getDisplayList(true, false));
        recorder.ops
    }
}
