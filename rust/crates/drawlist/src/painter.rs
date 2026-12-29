//! The painter of a chart whose host replays draw lists.
//!
//! A zlevel with motion blur keeps its pixels from frame to frame (canvas/Layer.ts). It is a surface of the host.

// TODO: IncrementalDisplayable

use crate::paint::argb;
use crate::recorder::Recorder;
use jsvalue::Value;
use std::cell::{Cell, RefCell};
use zrender::storage::Storage;
use zrender::PainterBase;

struct Layer {
    zlevel: f64,
    last_frame_alpha: f64,
    surface: u32,
}

pub struct DrawListPainter {
    recorder: RefCell<Recorder>,
    background: Cell<u32>,
    /// The zlevels with motion blur
    layers: RefCell<Vec<Layer>>,
    last_surface: Cell<u32>,
    present: Box<dyn Fn(&[u32])>,
}

impl DrawListPainter {
    /// `present` gets each frame.
    pub fn new(width: f64, height: f64, dpr: f64, present: impl Fn(&[u32]) + 'static) -> DrawListPainter {
        DrawListPainter {
            recorder: RefCell::new(Recorder::new(width, height, dpr)),
            background: Cell::new(0),
            layers: RefCell::default(),
            last_surface: Cell::new(0),
            present: Box::new(present),
        }
    }

    /// The host has lost what it got so far, for example with its window. The next frame has everything again.
    pub fn reset_resources(&self) {
        self.recorder.borrow_mut().reset_resources();
    }

    fn end_frame(&self) {
        let frame = self.recorder.borrow_mut().take_frame(self.background.get());
        (self.present)(&frame);
    }

    /// The surfaces have the pixels of the old size. They are created again when they are needed.
    fn drop_surfaces(&self) {
        let recorder = self.recorder.borrow();
        for layer in self.layers.borrow_mut().iter_mut() {
            recorder.resources.borrow_mut().delete_surface(layer.surface);
            layer.surface = self.new_surface();
        }
    }

    fn new_surface(&self) -> u32 {
        self.last_surface.set(self.last_surface.get() + 1);
        self.last_surface.get()
    }
}

impl PainterBase for DrawListPainter {
    /// A frame is always complete, so `_refreshHover` needs nothing else.
    fn refresh(&self, storage: &Storage, _refresh: bool, _refreshHover: bool) {
        {
            let list = storage.getDisplayList(true, false);
            let mut recorder = self.recorder.borrow_mut();
            let layers = self.layers.borrow();
            if layers.is_empty() {
                recorder.draw_list(&list);
            } else {
                for elements in list.chunk_by(|a, b| a.zlevel.get() == b.zlevel.get()) {
                    let zlevel = elements[0].zlevel.get();
                    let Some(layer) = layers.iter().find(|layer| layer.zlevel == zlevel) else {
                        recorder.draw_list(elements);
                        continue;
                    };
                    let fade = layer.last_frame_alpha;
                    recorder.update_surface(layer.surface, fade <= 0.0, fade, |layer| layer.draw_list(elements));
                    recorder.draw_surface(layer.surface);
                }
            }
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

    /// TODO: upstream also accepts a gradient or pattern here (canvas/Layer.ts `clear`). ECharts' scene background element
    /// still draws those.
    fn setBackgroundColor(&self, backgroundColor: &Value) {
        self.background.set(backgroundColor.as_str().and_then(|css| argb(css, 1.0)).unwrap_or(0));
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
            None => layers.push(Layer { zlevel, last_frame_alpha, surface: self.new_surface() }),
        }
    }
}
