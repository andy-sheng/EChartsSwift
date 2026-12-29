// Ported from echarts/src/model/mixin/palette.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};

use jsvalue::{Object, Value};

use crate::model::{GlobalModel, Model};
use crate::util::model::normalizeToArray;

/// upstream: the `inner` of an object that is used as the scope of a palette.
/// Each scope is used for colors or for decals, never for both.
#[derive(Default)]
pub struct PaletteScope {
    paletteIdx: Cell<usize>,
    paletteNameMap: RefCell<Object>,
}

impl PaletteScope {
    /// upstream: `clearColorPalette`
    pub fn clear(&self) {
        self.paletteIdx.set(0);
        self.paletteNameMap.replace(Object::new());
    }
}

/// upstream: `PaletteMixin['getColorFromPalette']`
pub fn getColorFromPalette(that: &Model, name: &str, scope: &PaletteScope, requestNum: Option<usize>) -> Value {
    let defaultPalette = normalizeToArray(&that.getIgnoreParent("color"));
    let layeredPalette = that.getIgnoreParent("colorLayer");
    getFromPalette(defaultPalette, layeredPalette.as_array(), name, scope, requestNum)
}

pub fn getDecalFromPalette(ecModel: &GlobalModel, name: &str, scope: &PaletteScope, requestNum: Option<usize>) -> Value {
    let defaultDecals = normalizeToArray(&ecModel.get(["aria", "decal", "decals"]));
    getFromPalette(defaultDecals, None, name, scope, requestNum)
}

fn getNearestPalette(palettes: &[Value], requestColorNum: usize) -> Option<Vec<Value>> {
    // TODO palettes must be in order
    let isEnough = |palette: &&Value| palette.as_array().is_some_and(|palette| palette.len() > requestColorNum);
    palettes.iter().find(isEnough).or(palettes.last())?.as_array().map(<[Value]>::to_vec)
}

/// @param name MUST NOT be null/undefined. Otherwise call this function
///             twise with the same parameters will get different result.
/// @return Can be null/undefined
fn getFromPalette(
    defaultPalette: Vec<Value>,
    layeredPalette: Option<&[Value]>,
    name: &str,
    scope: &PaletteScope,
    requestNum: Option<usize>,
) -> Value {
    if let Some(color) = scope.paletteNameMap.borrow().get(name) {
        return color.clone();
    }
    let palette = match (requestNum, layeredPalette) {
        (Some(requestNum), Some(layeredPalette)) => getNearestPalette(layeredPalette, requestNum),
        _ => None,
    };

    // In case can't find in layered color palette.
    let palette = palette.unwrap_or(defaultPalette);
    if palette.is_empty() {
        return Value::Undefined;
    }

    let paletteIdx = scope.paletteIdx.get();
    let pickedPaletteItem = palette.get(paletteIdx).cloned().unwrap_or_default();
    if !name.is_empty() {
        scope.paletteNameMap.borrow_mut().set(jsvalue::Str::new(name), pickedPaletteItem.clone());
    }
    scope.paletteIdx.set((paletteIdx + 1) % palette.len());

    pickedPaletteItem
}
