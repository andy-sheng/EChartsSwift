//! The painter of a chart whose host replays draw lists.
//!
//! A zlevel with motion blur keeps its pixels from frame to frame (canvas/Layer.ts). So does the layer of its
//! incremental elements, which is cleared only when one of them starts over (canvas/Painter.ts `_doPaintList`).
//! Both are surfaces of the host.

use crate::paint::argb;
use crate::recorder::Recorder;
use jsvalue::Value;
use std::cell::{Cell, RefCell};
use zrender::storage::Storage;
use zrender::{El, PainterBase};

struct Layer {
    zlevel: f64,
    last_frame_alpha: f64,
    surface: u32,
    /// `clearLayer` was called: the next frame starts without the previous ones.
    cleared: bool,
}

/// The surface that keeps the incremental elements of one zlevel, between the normal elements below and above them.
///
/// upstream: the `zlevel2: 1` layer and its `LayerDrawCursor`s of canvas/Painter.ts
struct IncrementalLayer {
    zlevel: f64,
    surface: u32,
    /// The elements that are on the surface, in their order, with how much of each one is there:
    /// the cursor of an incremental displayable, 1 for a plain element.
    drawn: Vec<(u32, usize)>,
}

pub struct DrawListPainter {
    recorder: RefCell<Recorder>,
    background: Cell<u32>,
    /// A background that is a gradient or a pattern. It is drawn under the frame instead of filling the header word.
    background_image: RefCell<Value>,
    /// The zlevels with motion blur
    layers: RefCell<Vec<Layer>>,
    incremental: RefCell<Vec<IncrementalLayer>>,
    last_surface: Cell<u32>,
    present: Box<dyn Fn(&[u32])>,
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
        }
    }

    /// The host has lost what it got so far, for example with its window. The next frame has everything again.
    pub fn reset_resources(&self) {
        self.recorder.borrow_mut().reset_resources();
        // The pixels of the incremental surfaces are gone with the resources.
        self.incremental.borrow_mut().clear();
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
        for layer in self.incremental.borrow_mut().drain(..) {
            resources.delete_surface(layer.surface);
        }
    }

    fn new_surface(&self) -> u32 {
        self.last_surface.set(self.last_surface.get() + 1);
        self.last_surface.get()
    }

    /// The incremental elements of a zlevel draw on a surface that keeps its pixels, so each one only adds
    /// what is new. The surface starts over when one of them wants that, or when its elements changed.
    ///
    /// upstream: `updateLayerDrawCursors` and `_paintPerCursorInRect` of canvas/Painter.ts
    fn draw_incremental_zlevel(&self, recorder: &mut Recorder, elements: &[El]) {
        use zrender::graphic::constants::REDRAW_BIT;
        let zlevel = elements[0].zlevel.get();
        let is_incremental = |el: &&El| el.incremental.get() != 0;
        let first = elements.iter().position(|el| is_incremental(&el)).unwrap_or(elements.len());
        recorder.draw_list(&elements[..first]);
        if first == elements.len() {
            return;
        }
        let run: Vec<&El> = elements[first..].iter().filter(is_incremental).collect();

        let mut layers = self.incremental.borrow_mut();
        if !layers.iter().any(|layer| layer.zlevel == zlevel) {
            layers.push(IncrementalLayer { zlevel, surface: self.new_surface(), drawn: Vec::new() });
        }
        let layer = layers.iter_mut().find(|layer| layer.zlevel == zlevel).unwrap();

        // Whether the surface has to start over. A new one starts empty.
        let mut clear = layer.drawn.is_empty() || layer.drawn.len() > run.len();
        for (i, el) in run.iter().enumerate() {
            match layer.drawn.get(i) {
                Some(&(id, progress)) if id == el.id => {
                    if el.__dirty.get() & REDRAW_BIT != 0 {
                        clear |= match el.asIncremental() {
                            // `clearDisplayables` starts over; additions keep the pixels (`notClear`)
                            Some(data) => !data.notClear.get(),
                            // A plain element that is already there and changed
                            None => progress > 0,
                        };
                    }
                }
                Some(_) => clear = true,
                None => {}
            }
        }

        let (width, height) = (recorder.width, recorder.height);
        let mut drawn = Vec::with_capacity(run.len());
        recorder.update_surface(layer.surface, clear, 1.0, |recorder| {
            for (i, el) in run.iter().enumerate() {
                if !el.shouldBePainted(width, height, false, false) {
                    el.__dirty.set(el.__dirty.get() & !REDRAW_BIT);
                    drawn.push((el.id, layer.drawn.get(i).map_or(0, |(_, progress)| *progress)));
                    continue;
                }
                if let Some(data) = el.asIncremental() {
                    recorder.draw_incremental(el, if clear { 0 } else { el.getCursor() });
                    el.innerAfterBrush();
                    el.clearTemporalDisplayables();
                    data.notClear.set(true);
                    el.__dirty.set(0);
                    el.__isRendered.set(true);
                    drawn.push((el.id, el.getCursor()));
                } else {
                    let there = !clear && layer.drawn.get(i).is_some_and(|&(id, progress)| id == el.id && progress > 0);
                    if there {
                        el.__dirty.set(0);
                    } else {
                        recorder.draw_element(el);
                    }
                    drawn.push((el.id, 1));
                }
            }
        });
        layer.drawn = drawn;
        recorder.draw_surface(layer.surface);

        let rest: Vec<El> = elements[first..].iter().filter(|el| el.incremental.get() == 0).cloned().collect();
        recorder.draw_list(&rest);
    }
}

impl PainterBase for DrawListPainter {
    /// A frame is always complete, so `_refreshHover` needs nothing else.
    fn refresh(&self, storage: &Storage, _refresh: bool, _refreshHover: bool) {
        {
            let list = storage.getDisplayList(true, false);
            let mut recorder = self.recorder.borrow_mut();
            recorder.draw_background(&self.background_image.borrow());
            let mut seen = Vec::new();
            for elements in list.chunk_by(|a, b| a.zlevel.get() == b.zlevel.get()) {
                let zlevel = elements[0].zlevel.get();
                let blur = self.layers.borrow_mut().iter_mut().find(|layer| layer.zlevel == zlevel).map(|layer| {
                    (layer.surface, layer.last_frame_alpha, std::mem::take(&mut layer.cleared))
                });
                if let Some((surface, fade, cleared)) = blur {
                    recorder.update_surface(surface, cleared || fade <= 0.0, fade, |layer| layer.draw_list(elements));
                    recorder.draw_surface(surface);
                } else if elements.iter().any(|el| el.incremental.get() != 0) {
                    seen.push(zlevel);
                    self.draw_incremental_zlevel(&mut recorder, elements);
                } else {
                    recorder.draw_list(elements);
                }
            }
            recorder.draw_hover_list(&list);
            // The zlevels that have no incremental elements any more
            let resources = recorder.resources.clone();
            self.incremental.borrow_mut().retain(|layer| {
                let keep = seen.contains(&layer.zlevel);
                if !keep {
                    resources.borrow_mut().delete_surface(layer.surface);
                }
                keep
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
