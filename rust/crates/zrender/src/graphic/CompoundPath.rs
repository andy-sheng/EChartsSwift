// Ported from zrender/src/graphic/CompoundPath.ts — keep in sync with upstream
//! CompoundPath to improve performance

use super::shape::{BuildOptions, Shape};
use super::path::Path;
use crate::core::PathProxy;
use crate::element::{El, Element};
use jsvalue::Value;
use std::any::Any;

#[derive(Clone, Default)]
pub struct CompoundPathShape {
    pub paths: Vec<El>,
}

impl Shape for CompoundPathShape {
    fn type_name(&self) -> &'static str {
        "compound"
    }
    fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
        for path in &self.paths {
            path.buildPath(ctx);
        }
    }
    fn get(&self, _key: &str) -> Option<Value> {
        None
    }
    fn set(&mut self, _key: &str, _value: &Value) -> bool {
        false
    }
    fn keys(&self) -> &'static [&'static str] {
        &[]
    }
    fn clone_shape(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub struct CompoundPath;

impl CompoundPath {
    pub fn new(paths: Vec<El>) -> El {
        Path::new(CompoundPathShape { paths })
    }
}

impl Element {
    /// A painter calls it before it draws the element.
    // (Upstream gives the scale to the parts of a compound path here, too. It only matters for a
    // `segmentIgnoreThreshold` of theirs, which nothing sets; the painter applies the one of the compound path itself.)
    pub fn beforeBrush(&self, contentRetained: bool) {
        if let Some(path) = self.asPath() {
            self._updateCompoundDirty(path);
        }
        if let Some(hooks) = self.hooks() {
            hooks.beforeBrush(&self.el(), contentRetained);
        }
    }

    /// A painter calls it after it has drawn the element.
    pub fn afterBrush(&self) {
        // Otherwise the parts of a compound path stay dirty, and every question for its rect paints it again.
        if let Some(shape) = self.shape::<CompoundPathShape>() {
            shape.paths.iter().for_each(|path| path.pathUpdated());
        }
        if let Some(hooks) = self.hooks() {
            hooks.afterBrush(&self.el());
        }
    }
}
