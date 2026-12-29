// Ported from echarts/src/visual/helper.ts — keep in sync with upstream
//! A mapping of visual provided to developer and visual stored in the List module.
//! To developer:
//!  'color', 'opacity', 'symbol', 'symbolSize'...
//! In the List module storage:
//!  'style', 'symbol', 'symbolSize'...

use jsvalue::{Str, Value};

use crate::data::SeriesData;

pub fn getItemVisualFromData(data: &SeriesData, dataIndex: usize, key: &str) -> Value {
    match key {
        "color" => {
            let drawType = data.getVisual("drawType");
            data.getItemVisual(dataIndex, "style").get(drawType.as_str().unwrap_or("")).clone()
        }
        "opacity" => data.getItemVisual(dataIndex, "style").get("opacity").clone(),
        "symbol" | "symbolSize" | "liftZ" => data.getItemVisual(dataIndex, key),
        _ => Value::Undefined,
    }
}

pub fn getVisualFromData(data: &SeriesData, key: &str) -> Value {
    match key {
        "color" => data.getVisual("style").get(data.getVisual("drawType").as_str().unwrap_or("")).clone(),
        "opacity" => data.getVisual("style").get("opacity").clone(),
        "symbol" | "symbolSize" | "liftZ" => data.getVisual(key),
        _ => Value::Undefined,
    }
}

pub fn setItemVisualFromData(data: &SeriesData, dataIndex: usize, key: &str, value: Value) {
    match key {
        "color" => {
            let drawType = Str::new(data.getVisual("drawType").as_str().unwrap_or(""));
            // Make sure not sharing style object.
            data.updateItemVisual(dataIndex, "style", |style| style.set(drawType, value));
            // Mark the color has been changed, not from palette anymore
            data.setItemVisual(dataIndex, "colorFromPalette", false);
        }
        "opacity" => data.updateItemVisual(dataIndex, "style", |style| style.set("opacity", value)),
        "symbol" | "symbolSize" | "liftZ" => data.setItemVisual(dataIndex, Str::new(key), value),
        _ => {}
    }
}
