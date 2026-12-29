// Ported from echarts/src/chart/custom/customSeriesRegister.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;

use jsvalue::{Str, Value};

thread_local!(static customRenderers: RefCell<HashMap<Str, Value>> = RefCell::default());

/// @param renderItem The function that a series with `renderItem: type` uses
pub fn registerCustomSeries(type_: &str, renderItem: Value) {
    customRenderers.with_borrow_mut(|renderers| renderers.insert(Str::new(type_), renderItem));
}

pub fn getCustomSeries(type_: &str) -> Option<Value> {
    customRenderers.with_borrow(|renderers| renderers.get(type_).cloned())
}
