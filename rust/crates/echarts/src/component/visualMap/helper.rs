// Ported from echarts/src/component/visualMap/helper.ts — keep in sync with upstream

use jsvalue::{Object, Str, Value};
use zrender::core::BoundingRect;

use crate::core::Api;
use crate::model::ComponentModel;
use crate::util::layout::getLayoutRect;

const paramsSet: [[&str; 3]; 2] = [["left", "right", "width"], ["top", "bottom", "height"]];

/// @param itemSize always [short, long]
/// @return 'left' or 'right' or 'top' or 'bottom'
pub fn getItemAlign(visualMapModel: &ComponentModel, api: &Api, itemSize: [f64; 2]) -> Str {
    let itemAlign = visualMapModel.get("align");

    if !itemAlign.is_nullish() && !itemAlign.is("auto") {
        return itemAlign.to_js_string().into();
    }

    // Auto decision align.
    let ecSize = [api.getWidth(), api.getHeight()]; // upstream: {width, height}
    let realIndex = if visualMapModel.get("orient").is("horizontal") { 1 } else { 0 };

    let reals = paramsSet[realIndex];
    let fakeValue: [Value; 3] = [0.0.into(), Value::Null, 10.0.into()];

    let mut layoutInput = Object::new();
    for i in 0..3 {
        layoutInput.set(paramsSet[1 - realIndex][i], fakeValue[i].clone());
        layoutInput.set(reals[i], if i == 2 { itemSize[0].into() } else { visualMapModel.get(reals[i]) });
    }

    // upstream: `rParam = [['x', 'width', 3], ['y', 'height', 0]][realIndex]`
    let rect = getLayoutRect(
        &layoutInput,
        &BoundingRect::new(0.0, 0.0, ecSize[0], ecSize[1]),
        &visualMapModel.get("padding"),
    );

    let (pos, size, margin) = if realIndex == 0 {
        (rect.rect.x, rect.rect.width, rect.margin[3])
    } else {
        (rect.rect.y, rect.rect.height, rect.margin[0])
    };
    let margin = if margin.is_nan() { 0.0 } else { margin }; // upstream: `|| 0`
    let ecSide = if realIndex == 0 { ecSize[0] } else { ecSize[1] };

    reals[if margin + pos + size * 0.5 < ecSide * 0.5 { 0 } else { 1 }].into()
}

/// Prepare dataIndex for outside usage, where dataIndex means rawIndex, and
/// dataIndexInside means filtered index.
// TODO: TYPE more specified payload types.
pub fn makeHighDownBatch(mut batch: Vec<Value>, visualMapModel: &ComponentModel) -> Vec<Value> {
    for batchItem in &mut batch {
        if let Some(batchItem) = batchItem.object_mut() {
            if !batchItem.at("dataIndex").is_nullish() {
                let dataIndex = batchItem.at("dataIndex").clone();
                batchItem.set("dataIndexInside", dataIndex);
                batchItem.set("dataIndex", Value::Null);
            }
            batchItem.set("highlightKey", format!("visualMap{}", visualMapModel.componentIndex));
        }
    }
    batch
}
