//! The resources that the host has: it gets paths, texts, fonts and images once and later frames only name them, so a frame
//! in which little changes is short.

use crate::font::Font;
use crate::format::{encode_string, float, resource};
use jsvalue::Value;
use std::borrow::Borrow;
use std::cell::Cell;
use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;
use zrender::core::{PathProxy, PathRebuilder};
use zrender::graphic::{PixelImage, SceneImage};

use crate::path::PathEncoder;

/// Resources that are found by a value.
struct Named<K> {
    entries: HashMap<K, (u32, u64)>,
    last: u32,
}

impl<K> Default for Named<K> {
    fn default() -> Self {
        Named { entries: HashMap::new(), last: 0 }
    }
}

impl<K: Hash + Eq> Named<K> {
    fn find<Q: Hash + Eq + ?Sized>(&mut self, key: &Q, frame: u64) -> Option<u32>
    where
        K: Borrow<Q>,
    {
        let entry = self.entries.get_mut(key)?;
        entry.1 = frame;
        Some(entry.0)
    }

    fn add(&mut self, key: K, frame: u64) -> u32 {
        self.last += 1;
        self.entries.insert(key, (self.last, frame));
        self.last
    }

    /// Forgets what no frame since `frame` has used, and returns the ids.
    fn forget(&mut self, frame: u64) -> Vec<u32> {
        let mut ids = Vec::new();
        self.entries.retain(|_, (id, last_use)| {
            let keeps = *last_use >= frame;
            if !keeps {
                ids.push(*id);
            }
            keeps
        });
        // The order of a `HashMap` is another one in each run.
        ids.sort_unstable();
        ids
    }

    fn clear(&mut self) {
        self.entries.clear();
    }
}

struct SharedPath {
    id: u32,
    last_use: Cell<u64>,
}

/// What the path of an element was when it was sent.
struct ElementPath {
    version: u32,
    percent: f64,
    threshold: [f64; 2],
    /// None for a path without segments
    path: Option<Rc<SharedPath>>,
    last_use: u64,
}

#[derive(Default)]
pub struct Resources {
    /// The resource section of the present frame
    pub words: Vec<u32>,
    frame: u64,

    /// Many elements have the same geometry: a symbol is a circle with the radius 1 and a transform.
    paths: HashMap<Vec<u32>, Rc<SharedPath>>,
    last_path: u32,
    /// By the id of the element
    element_paths: HashMap<u32, ElementPath>,

    texts: Named<String>,
    /// By the definition
    fonts: Named<Vec<u32>>,
    images: Named<String>,
    /// By the address of the image, which lives at least as long as its entry
    drawn_images: HashMap<*const (), (u32, u64, Rc<dyn Any>)>,

    /// The rects of the large series that are shown, by the id of the element: the id, or 0 if there are none, and the
    /// last frame that used them
    element_rects: HashMap<u32, (u32, u64)>,
    /// What elements had before their shape changed
    replaced_rects: Vec<u32>,
    /// Other single rects
    rects: HashMap<[u64; 4], (u32, u64)>,
    last_rects: u32,

    surfaces: HashSet<u32>,
}

/// A label that blinks is not sent again each time.
const KEPT_FRAMES: u64 = 32;

impl Resources {
    pub fn write(&mut self, op: u32, arguments: &[u32]) {
        self.words.push(op);
        self.words.push(arguments.len() as u32);
        self.words.extend_from_slice(arguments);
    }

    /// Ends the frame and returns its resource section.
    pub fn take(&mut self) -> Vec<u32> {
        let frame = self.frame;
        self.element_paths.retain(|_, path| path.last_use == frame);
        let mut unused = Vec::new();
        self.paths.retain(|_, path| {
            let keeps = path.last_use.get() == frame;
            if !keeps {
                unused.push(path.id);
            }
            keeps
        });
        unused.sort_unstable();
        for id in unused {
            self.write(resource::DELETE_PATH, &[id]);
        }

        if frame % KEPT_FRAMES == KEPT_FRAMES - 1 {
            for id in self.texts.forget(frame + 1 - KEPT_FRAMES) {
                self.write(resource::DELETE_TEXT, &[id]);
            }
            for id in self.fonts.forget(frame + 1 - KEPT_FRAMES) {
                self.write(resource::DELETE_FONT, &[id]);
            }
        }

        // Rects are large, and those that change are made again for each frame.
        let mut unused = std::mem::take(&mut self.replaced_rects);
        let mut keep = |(id, last_use): &(u32, u64)| {
            let keeps = *last_use == frame;
            if !keeps && *id != 0 {
                unused.push(*id);
            }
            keeps
        };
        self.element_rects.retain(|_, entry| keep(entry));
        self.rects.retain(|_, entry| keep(entry));
        unused.sort_unstable();
        for id in unused {
            self.write(resource::DELETE_RECTS, &[id]);
        }

        // Images are large.
        let mut unused = self.images.forget(frame);
        self.drawn_images.retain(|_, (id, last_use, _)| {
            let keeps = *last_use == frame;
            if !keeps {
                unused.push(*id);
            }
            keeps
        });
        for id in unused {
            self.write(resource::DELETE_IMAGE, &[id]);
        }

        self.frame += 1;
        std::mem::take(&mut self.words)
    }

    /// The host has lost everything. Ids are not used again.
    pub fn reset(&mut self) {
        self.paths.clear();
        self.element_paths.clear();
        self.texts.clear();
        self.fonts.clear();
        self.images.clear();
        self.drawn_images.clear();
        self.element_rects.clear();
        self.replaced_rects.clear();
        self.rects.clear();
        self.surfaces.clear();
        self.words.clear();
    }

    /// The rects that the element has had in its last frame
    pub fn element_rects(&mut self, element: u32) -> Option<u32> {
        let entry = self.element_rects.get_mut(&element)?;
        entry.1 = self.frame;
        Some(entry.0)
    }

    /// Rectangles in bulk, packed as x, y, width, height each. Returns 0 if there are none.
    pub fn define_element_rects(&mut self, element: u32, values: &[f64]) -> u32 {
        let id = self.define_rects(values);
        let replaced = self.element_rects.insert(element, (id, self.frame));
        self.replaced_rects.extend(replaced.map(|(id, _)| id).filter(|id| *id != 0));
        id
    }

    pub fn rects(&mut self, rect: [f64; 4]) -> u32 {
        let key = rect.map(f64::to_bits);
        if let Some(entry) = self.rects.get_mut(&key) {
            entry.1 = self.frame;
            return entry.0;
        }
        let id = self.define_rects(&rect);
        self.rects.insert(key, (id, self.frame));
        id
    }

    /// Equal sizes become squares, which are sent as their centers.
    fn define_rects(&mut self, values: &[f64]) -> u32 {
        let whole = &values[..values.len() / 4 * 4];
        let size = values.get(2).copied().unwrap_or(0.0);
        if whole.is_empty() {
            return 0;
        }
        self.last_rects += 1;
        let id = self.last_rects;
        let mut words = vec![id];
        if whole.chunks_exact(4).all(|rect| rect[2] == size && rect[3] == size) {
            words.push(float(size));
            for rect in whole.chunks_exact(4).filter(|rect| rect[0].is_finite() && rect[1].is_finite()) {
                words.extend([float(rect[0] + size / 2.0), float(rect[1] + size / 2.0)]);
            }
            self.write(resource::DEFINE_SQUARES, &words);
        } else {
            for rect in whole.chunks_exact(4).filter(|rect| rect.iter().all(|v| v.is_finite())) {
                words.extend(rect.iter().map(|v| float(*v)));
            }
            self.write(resource::DEFINE_RECTS, &words);
        }
        id
    }

    /// The first `percent` of the path of an element. 0 for a path without segments.
    pub fn path(&mut self, element: u32, proxy: &mut PathProxy, percent: f64) -> u32 {
        let frame = self.frame;
        let (version, threshold) = (proxy.getVersion(), proxy.getRebuildPathThreshold());
        let present = self.element_paths.get_mut(&element);
        if let Some(present) =
            present.filter(|p| p.version == version && p.percent == percent && p.threshold == threshold)
        {
            present.last_use = frame;
            return present.path.as_ref().map_or(0, |path| {
                path.last_use.set(frame);
                path.id
            });
        }

        let mut encoder = PathEncoder::default();
        proxy.rebuildPath(&mut encoder, percent);
        let path = self.shared_path(encoder);
        let id = path.as_ref().map_or(0, |path| path.id);
        self.element_paths.insert(element, ElementPath { version, percent, threshold, path, last_use: frame });
        id
    }

    /// The rectangle of an area, which belongs to no element
    pub fn rect_path(&mut self, [width, height]: [f64; 2]) -> u32 {
        let mut encoder = PathEncoder::default();
        encoder.rect(0.0, 0.0, width, height);
        self.shared_path(encoder).map_or(0, |path| path.id)
    }

    /// None if the path is empty
    fn shared_path(&mut self, encoder: PathEncoder) -> Option<Rc<SharedPath>> {
        if encoder.words.is_empty() {
            return None;
        }
        if let Some(path) = self.paths.get(&encoder.words) {
            path.last_use.set(self.frame);
            return Some(path.clone());
        }
        self.last_path += 1;
        let path = Rc::new(SharedPath { id: self.last_path, last_use: Cell::new(self.frame) });
        self.words.extend([resource::DEFINE_PATH, encoder.words.len() as u32 + 1, path.id]);
        self.words.extend_from_slice(&encoder.words);
        self.paths.insert(encoder.words, path.clone());
        Some(path)
    }

    pub fn text(&mut self, text: &str) -> u32 {
        // TODO: look it up without a copy
        let key = text.to_string();
        if let Some(id) = self.texts.find(&key, self.frame) {
            return id;
        }
        let id = self.texts.add(key, self.frame);
        self.write_string(resource::DEFINE_TEXT, &[id], text);
        id
    }

    pub fn font(&mut self, font: &Font) -> u32 {
        let (family, name) = font.family_code();
        let mut key = vec![float(font.size), font.flags(), family];
        encode_string(name, &mut key);
        if let Some(id) = self.fonts.find(&key, self.frame) {
            return id;
        }
        let id = self.fonts.add(key.clone(), self.frame);
        key.insert(0, id);
        self.write(resource::DEFINE_FONT, &key);
        id
    }

    fn write_string(&mut self, op: u32, arguments: &[u32], string: &str) {
        let mut words = arguments.to_vec();
        encode_string(string, &mut words);
        self.write(op, &words);
    }

    /// The id of an image that the host has, or what has to be drawn to define it.
    /// `has` tells whether the host has loaded an image from a URL.
    pub fn image(&mut self, image: &Value, has: impl FnOnce() -> bool) -> Result<u32, Option<Rc<SceneImage>>> {
        if let Some(scene) = image.native::<SceneImage>() {
            return self.drawn_image(&scene).ok_or(Some(scene));
        }
        if let Some(image) = image.native::<PixelImage>() {
            if let Some(id) = self.drawn_image(&image) {
                return Ok(id);
            }
            if image.width == 0 || image.height == 0 {
                return Err(None);
            }
            let id = self.add_drawn_image(&image);
            let mut words = vec![id, image.width as u32, image.height as u32];
            words.extend_from_slice(&image.pixels);
            self.write(resource::DEFINE_IMAGE_PIXELS, &words);
            return Ok(id);
        }
        // A URL, or an object that has one
        let url = image.as_str().or_else(|| image.get("src").as_str()).ok_or(None)?;
        if let Some(id) = self.images.find(url, self.frame) {
            return Ok(id);
        }
        if !has() {
            return Err(None);
        }
        let id = self.images.add(url.to_string(), self.frame);
        self.write_string(resource::DEFINE_IMAGE_URL, &[id], url);
        Ok(id)
    }

    fn drawn_image<T>(&mut self, image: &Rc<T>) -> Option<u32> {
        let entry = self.drawn_images.get_mut(&Rc::as_ptr(image).cast())?;
        entry.1 = self.frame;
        Some(entry.0)
    }

    fn add_drawn_image<T: Any>(&mut self, image: &Rc<T>) -> u32 {
        // One range of ids for all images
        self.images.last += 1;
        let id = self.images.last;
        self.drawn_images.insert(Rc::as_ptr(image).cast(), (id, self.frame, image.clone()));
        id
    }

    pub fn define_scene(&mut self, scene: &Rc<SceneImage>, ops: &[u32]) -> u32 {
        let id = self.add_drawn_image(scene);
        let mut words = vec![id, float(scene.width), float(scene.height), float(scene.dpr)];
        words.extend_from_slice(ops);
        self.write(resource::DEFINE_IMAGE_SCENE, &words);
        id
    }

    pub fn update_surface(&mut self, id: u32, clear: bool, fade: f64, ops: &[u32]) {
        if ops.is_empty() && !clear && fade == 1.0 && self.surfaces.contains(&id) {
            return;
        }
        self.surfaces.insert(id);
        let mut words = vec![id, clear as u32, float(fade)];
        words.extend_from_slice(ops);
        self.write(resource::UPDATE_SURFACE, &words);
    }

    pub fn delete_surface(&mut self, id: u32) {
        if self.surfaces.remove(&id) {
            self.write(resource::DELETE_SURFACE, &[id]);
        }
    }
}
