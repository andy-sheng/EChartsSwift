// Ported from echarts/src/chart/graph/categoryVisual.ts — keep in sync with upstream

use std::collections::HashMap;

use jsvalue::{Str, Value};

use super::graphHelper::toArrayIndex;
use super::graph_series::{getCategoriesData, SERIES_TYPE_GRAPH};
use crate::core::StageHandler;
use crate::model::mixin::PaletteScope;
use crate::util::model::createSimpleOverallStageHandler;

const SYMBOL_VISUAL_LIST: [&str; 3] = ["symbol", "symbolSize", "symbolKeepAspect"];

pub fn graphCategoryVisualStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_GRAPH, |ecModel, _, _| {
        let paletteScope = PaletteScope::default();
        ecModel.eachSeriesByType(SERIES_TYPE_GRAPH, |seriesModel, _| {
            let categoriesData = getCategoriesData(seriesModel);
            let data = seriesModel.getData();

            let mut categoryNameIdxMap: HashMap<Str, usize> = HashMap::new();

            for idx in 0..categoriesData.count() {
                let name = categoriesData.getName(idx);
                let itemModel = categoriesData.getItemModel(idx);

                let mut style = itemModel.getModel("itemStyle").getItemStyle(&[], None);
                if !style.at("fill").truthy() {
                    // Get color from palette.
                    style.set("fill", seriesModel.getColorFromPalette(&name, Some(&paletteScope), None));
                }
                categoriesData.setItemVisual(idx, "style", style);
                categoryNameIdxMap.insert(name, idx);

                for symbolVisual in SYMBOL_VISUAL_LIST {
                    let value = itemModel.getShallowIgnoreParent(symbolVisual, true);
                    if !value.is_nullish() {
                        categoriesData.setItemVisual(idx, symbolVisual, value);
                    }
                }
            }

            // Assign category color to visual
            if categoriesData.count() == 0 {
                return;
            }
            for idx in 0..data.count() {
                let model = data.getItemModel(idx);
                let category = model.getShallow("category");
                if category.is_nullish() {
                    continue;
                }
                let categoryIdx = match category.as_str() {
                    Some(name) => categoryNameIdxMap.get(name).copied(),
                    None => toArrayIndex(&category),
                };
                let categoryVisual = |key: &str| match categoryIdx {
                    Some(categoryIdx) => categoriesData.getItemVisual(categoryIdx, key),
                    None => Value::Undefined,
                };

                let categoryStyle = categoryVisual("style");
                data.updateItemVisual(idx, "style", |style| {
                    if let Some(categoryStyle) = categoryStyle.as_object() {
                        style.extend(categoryStyle);
                    }
                });

                for symbolVisual in SYMBOL_VISUAL_LIST {
                    data.setItemVisual(idx, symbolVisual, categoryVisual(symbolVisual));
                }
            }
        });
    })
}
