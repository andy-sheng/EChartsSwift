//! The painter of a chart whose host replays draw lists.
//!
//! A zlevel with motion blur keeps its pixels from frame to frame (canvas/Layer.ts). So does a run of incremental elements
//! that comes in parts (canvas/Painter.ts `_paintPerCursorInRect`). Both are surfaces of the host.

use crate::paint::{argb, blend, Style};
use crate::recorder::Recorder;
use jsvalue::Value;
use std::cell::{Cell, RefCell};
use zrender::graphic::constants::{REDRAW_BIT, SHAPE_CHANGED_BIT, STYLE_CHANGED_BIT};
use zrender::core::platform::ChartsImage;
use zrender::core::BoundingRect;
use zrender::storage::Storage;
use zrender::{El, PainterBase};

struct Layer {
    zlevel: f64,
    last_frame_alpha: f64,
    surface: u32,
    /// `clearLayer` was called: the next frame starts without the previous ones.
    cleared: bool,
}

/// The elements of a zlevel with the same `incremental`, which are those of one series.
///
/// Upstream has one canvas for all runs of a zlevel, because canvases are expensive in a browser. There, a part of the first
/// series covers the earlier parts of the second one.
///
/// upstream: `LayerDrawCursor` of canvas/Painter.ts
struct IncrementalRun {
    zlevel: f64,
    key: u32,
    /// The ids of the elements that the last frame had, in their order
    drawn: Vec<u32>,
    /// Keeps the pixels as soon as the run has got more after a frame. Until then its elements are drawn like all others:
    /// many small series are marked as incremental and never come in parts.
    surface: Option<u32>,
    /// The host has not got the surface yet, or has lost it.
    empty: bool,
    used: bool,
}

/// `__inHover`: the change is only in the hover layer.
fn is_dirty(el: &El) -> bool {
    el.__dirty.get() & REDRAW_BIT != 0 && !el.__inHover.get()
}

/// Whether the change of an element that has been drawn only adds to what is there. Another style, or a mere `REDRAW_BIT`
/// (another transform, for example), concerns all of it.
fn only_grows(el: &El) -> bool {
    let changed = el.__dirty.get() & (SHAPE_CHANGED_BIT | STYLE_CHANGED_BIT);
    el.notClear.get() && (changed == SHAPE_CHANGED_BIT || el.asIncremental().is_some())
}

pub struct DrawListPainter {
    recorder: RefCell<Recorder>,
    background: Cell<u32>,
    /// A background that is a gradient or a pattern. It is drawn under the frame instead of filling the header word.
    background_image: RefCell<Value>,
    /// The zlevels with motion blur
    layers: RefCell<Vec<Layer>>,
    incremental: RefCell<Vec<IncrementalRun>>,
    last_surface: Cell<u32>,
    present: Box<dyn Fn(&[u32])>,
    place: Box<dyn Fn() -> [f64; 2]>,
}

impl DrawListPainter {
    /// `present` gets each frame.
    pub fn new(width: f64, height: f64, dpr: f64, present: impl Fn(&[u32]) + 'static) -> DrawListPainter {
        DrawListPainter {
            recorder: RefCell::new(Recorder::new(width, height, dpr)),
            background: Cell::new(0),
            background_image: RefCell::new(Value::Undefined),
            layers: RefCell::default(),
            incremental: RefCell::default(),
            last_surface: Cell::new(0),
            present: Box::new(present),
            place: Box::new(|| [0.0; 2]),
        }
    }

    /// `place` tells where the chart is on the screen, for an image of connected charts.
    pub fn set_place(&mut self, place: impl Fn() -> [f64; 2] + 'static) {
        self.place = Box::new(place);
    }

    /// The host has lost what it got so far, for example with its window. The next frame has everything again.
    pub fn reset_resources(&self) {
        self.recorder.borrow_mut().reset_resources();
        // The pixels of the incremental surfaces are gone with the resources.
        self.incremental.borrow_mut().iter_mut().for_each(|run| run.empty = true);
    }

    fn end_frame(&self) {
        let frame = self.recorder.borrow_mut().take_frame(self.background.get());
        (self.present)(&frame);
    }

    /// The surfaces have the pixels of the old size. They are created again when they are needed.
    fn drop_surfaces(&self) {
        let recorder = self.recorder.borrow();
        let mut resources = recorder.resources.borrow_mut();
        for layer in self.layers.borrow_mut().iter_mut() {
            resources.delete_surface(layer.surface);
            layer.surface = self.new_surface();
        }
        for run in self.incremental.borrow_mut().iter_mut() {
            if let Some(surface) = &mut run.surface {
                resources.delete_surface(*surface);
                *surface = self.new_surface();
                run.empty = true;
            }
        }
    }

    fn new_surface(&self) -> u32 {
        self.last_surface.set(self.last_surface.get() + 1);
        self.last_surface.get()
    }

    fn draw_list(&self, recorder: &mut Recorder, list: &[El]) {
        for elements in list.chunk_by(|a, b| a.zlevel.get() == b.zlevel.get()) {
            let zlevel = elements[0].zlevel.get();
            let blur = self.layers.borrow_mut().iter_mut().find(|layer| layer.zlevel == zlevel).map(|layer| {
                (layer.surface, layer.last_frame_alpha, std::mem::take(&mut layer.cleared))
            });
            if let Some((surface, fade, cleared)) = blur {
                recorder.update_surface(surface, cleared || fade <= 0.0, fade, |layer| layer.draw_list(elements));
                recorder.draw_surface(surface);
            } else if elements.iter().any(|el| el.incremental.get() != 0) {
                self.draw_incremental_zlevel(recorder, elements);
            } else {
                recorder.draw_list(elements);
            }
        }
        recorder.draw_hover_list(list);
    }

    /// The incremental elements of a zlevel are between the other ones before and after the first of them. Where a series
    /// has both, its symbols and their labels for example, the others are above.
    ///
    /// upstream: `_updateLayerStatus` of canvas/Painter.ts, see LIMITED_TO_3_CANVAS_LAYERS_PER_ZLEVEL
    fn draw_incremental_zlevel(&self, recorder: &mut Recorder, elements: &[El]) {
        let first = elements.iter().position(|el| el.incremental.get() != 0).unwrap_or(elements.len());
        let (below, elements) = elements.split_at(first);
        recorder.draw_list(below);

        let mut above = Vec::new();
        let mut runs: Vec<(u32, Vec<&El>)> = Vec::new();
        let mut current = 0;
        for el in elements {
            let key = el.incremental.get();
            if key == 0 {
                above.push(el.clone());
                continue;
            }
            if runs.get(current).is_none_or(|run| run.0 != key) {
                current = runs.iter().position(|run| run.0 == key).unwrap_or(runs.len());
                if current == runs.len() {
                    runs.push((key, Vec::new()));
                }
            }
            runs[current].1.push(el);
        }
        for (key, elements) in &runs {
            self.draw_run(recorder, elements[0].zlevel.get(), *key, elements);
        }
        recorder.draw_list(&above);
    }

    /// Draws only what is new if nothing else has changed since the last frame, and everything otherwise.
    ///
    /// upstream: the rules for `__dirty` in `_updateLayerStatus`, and `_paintPerCursorInRect` of canvas/Painter.ts
    fn draw_run(&self, recorder: &mut Recorder, zlevel: f64, key: u32, elements: &[&El]) {
        let mut runs = self.incremental.borrow_mut();
        let position = runs.iter().position(|run| run.zlevel == zlevel && run.key == key).unwrap_or_else(|| {
            runs.push(IncrementalRun { zlevel, key, drawn: Vec::new(), surface: None, empty: true, used: false });
            runs.len() - 1
        });
        let run = &mut runs[position];
        run.used = true;

        // The view has started again.
        if run.drawn.first() != Some(&elements[0].id) {
            if let Some(surface) = run.surface.take() {
                recorder.resources.borrow_mut().delete_surface(surface);
            }
        }
        let drawn = run.drawn.len();
        let retained = (1..=elements.len()).contains(&drawn)
            && run.drawn.iter().zip(elements).all(|(id, el)| *id == el.id && (!is_dirty(el) || only_grows(el)));
        if run.surface.is_none() {
            let grows = || retained && (drawn < elements.len() || elements.iter().any(|el| is_dirty(el)));
            // What blends does so only with its own run, and temporary displayables are given once and stay.
            let needs_surface = |el: &&El| {
                el.asIncremental().is_some() || blend(Style { el, values: &el.style() }) != 0
            };
            if grows() || elements.iter().any(needs_surface) {
                run.surface = Some(self.new_surface());
                run.empty = true;
            }
        }
        if let Some(surface) = run.surface {
            let retained = !std::mem::take(&mut run.empty) && retained;
            recorder.update_surface(surface, !retained, 1.0, |recorder| {
                for (i, el) in elements.iter().enumerate() {
                    if !retained || i >= drawn || is_dirty(el) {
                        recorder.draw_element(el, retained);
                    }
                }
            });
            recorder.draw_surface(surface);
        } else {
            elements.iter().for_each(|el| recorder.draw_element(el, false));
        }
        run.drawn = elements.iter().map(|el| el.id).collect();
    }
}

impl PainterBase for DrawListPainter {
    /// A frame is always complete, so `_refreshHover` needs nothing else.
    fn refresh(&self, storage: &Storage, _refresh: bool, _refreshHover: bool) {
        {
            let list = storage.getDisplayList(true, false);
            let mut recorder = self.recorder.borrow_mut();
            recorder.draw_background(&self.background_image.borrow());
            self.draw_list(&mut recorder, &list);
            // The series that have no incremental elements any more
            self.incremental.borrow_mut().retain_mut(|run| {
                let used = std::mem::take(&mut run.used);
                if let Some(surface) = run.surface.filter(|_| !used) {
                    recorder.resources.borrow_mut().delete_surface(surface);
                }
                used
            });
        }
        self.end_frame();
    }

    fn resize(&self, width: f64, height: f64, devicePixelRatio: f64) {
        let mut recorder = self.recorder.borrow_mut();
        (recorder.width, recorder.height, recorder.dpr) = (width, height, devicePixelRatio);
        drop(recorder);
        self.drop_surfaces();
    }

    fn clear(&self) {
        self.drop_surfaces();
        self.end_frame();
    }

    fn getWidth(&self) -> f64 {
        self.recorder.borrow().width
    }

    fn getHeight(&self) -> f64 {
        self.recorder.borrow().height
    }

    fn getDevicePixelRatio(&self) -> f64 {
        self.recorder.borrow().dpr
    }

    fn getBoundingClientRect(&self) -> BoundingRect {
        let [x, y] = (self.place)();
        BoundingRect::new(x, y, self.getWidth(), self.getHeight())
    }

    fn setBackgroundColor(&self, backgroundColor: &Value) {
        self.background.set(backgroundColor.as_str().and_then(|css| argb(css, 1.0)).unwrap_or(0));
        let image = if backgroundColor.is_object() { backgroundColor.clone() } else { Value::Undefined };
        *self.background_image.borrow_mut() = image;
    }

    fn configLayer(&self, zlevel: f64, config: &Value) {
        let mut layers = self.layers.borrow_mut();
        let present = layers.iter().position(|layer| layer.zlevel == zlevel);
        if !config.get("motionBlur").truthy() {
            if let Some(i) = present {
                let layer = layers.remove(i);
                self.recorder.borrow().resources.borrow_mut().delete_surface(layer.surface);
            }
            return;
        }
        let last_frame_alpha = config.get("lastFrameAlpha").clone().or(0.7).to_number();
        match present {
            Some(i) => layers[i].last_frame_alpha = last_frame_alpha,
            None => layers.push(Layer { zlevel, last_frame_alpha, surface: self.new_surface(), cleared: false }),
        }
    }

    fn clearLayer(&self, zlevel: f64) {
        for layer in self.layers.borrow_mut().iter_mut().filter(|layer| layer.zlevel == zlevel) {
            layer.cleared = true;
        }
    }
}

/// An image of a chart, or of the charts of a group at their places, as one frame. It has all resources that it needs, so
/// the host reads it with a new reader. The charts go on as if nothing had happened.
///
/// upstream: `getRenderedCanvas` of canvas/Painter.ts. A layer with motion blur has only its present frame here.
pub fn record_image(image: &ChartsImage) -> Vec<u32> {
    let ratio = image.charts.iter().map(|chart| chart.pixelRatio).fold(0.0, f64::max);
    if ratio.is_nan() || ratio <= 0.0 {
        return Vec::new();
    }
    let painter = DrawListPainter::new(image.width / ratio, image.height / ratio, ratio, |_| {});
    painter.setBackgroundColor(&image.connectedBackgroundColor);
    let mut recorder = painter.recorder.borrow_mut();
    recorder.draw_background(&painter.background_image.borrow());
    for chart in &image.charts {
        let list = chart.zr.storage.getDisplayList(true, false);
        // Drawing an element clears what the painter of the chart still has to know.
        let states: Vec<_> = list.iter().map(|el| (el.__dirty.get(), el.__isRendered.get(), el.notClear.get())).collect();
        painter.incremental.borrow_mut().clear();

        if image.charts.len() == 1 {
            recorder.fill_background(&chart.backgroundColor);
            painter.draw_list(&mut recorder, &list);
        } else {
            let scale = chart.pixelRatio / ratio;
            let matrix = [scale, 0.0, 0.0, scale, chart.x / ratio, chart.y / ratio];
            recorder.draw_part(matrix, [chart.zr.getWidth(), chart.zr.getHeight()], |recorder| {
                recorder.fill_background(&chart.backgroundColor);
                painter.draw_list(recorder, &list);
            });
        }

        for (el, (dirty, is_rendered, not_clear)) in list.iter().zip(states) {
            el.__dirty.set(dirty);
            el.__isRendered.set(is_rendered);
            el.notClear.set(not_clear);
        }
    }
    recorder.take_frame(painter.background.get())
}
