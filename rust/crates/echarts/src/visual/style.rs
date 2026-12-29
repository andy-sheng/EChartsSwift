// Ported from echarts/src/visual/style.ts — keep in sync with upstream

use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use crate::core::{Api, StageHandler, StageHandlerProgressExecutor};
use crate::model::mixin::{makeStyleMapper, PaletteScope, StyleMapper, ITEM_STYLE_KEY_MAP, LINE_STYLE_KEY_MAP};
use crate::model::{GlobalModel, Model, SeriesModel};

fn itemStyleMapper(model: &Model, excludes: &[&str], includes: Option<&[&str]>) -> Object {
    makeStyleMapper(ITEM_STYLE_KEY_MAP, model, excludes, includes, true)
}

fn lineStyleMapper(model: &Model, excludes: &[&str], includes: Option<&[&str]>) -> Object {
    makeStyleMapper(LINE_STYLE_KEY_MAP, model, excludes, includes, true)
}

fn getStyleMapper(seriesModel: &SeriesModel, stylePath: &str) -> StyleMapper {
    let default: StyleMapper = if stylePath == "lineStyle" { lineStyleMapper } else { itemStyleMapper };
    seriesModel.hooks.seriesProps().visualStyleMapper.unwrap_or(default)
}

/// (upstream looks at the style path if the series has no `visualDrawType`. In Rust it always has one.)
fn getDefaultColorKey(seriesModel: &SeriesModel) -> &'static str {
    seriesModel.hooks.seriesProps().visualDrawType.as_str()
}

fn resetSeriesStyle(
    seriesModel: &Rc<SeriesModel>, ecModel: &Rc<GlobalModel>, _: &Api, _: &Value,
) -> Option<StageHandlerProgressExecutor> {
    let data = seriesModel.getData();
    let stylePath = seriesModel.hooks.seriesProps().visualStyleAccessPath;
    // Set in itemStyle
    let styleModel = seriesModel.getModel(stylePath);
    let mapper = getStyleMapper(seriesModel, stylePath);

    let mut globalStyle = mapper(&styleModel, &[], None);

    let decalOption = styleModel.getShallow("decal");
    if decalOption.truthy() {
        data.setVisual("decal", decalOption);
    }

    // TODO
    let colorKey = getDefaultColorKey(seriesModel);
    let color = globalStyle.at(colorKey).clone();

    // TODO style callback
    let colorCallback = color.as_func().cloned();
    let hasAutoColor = globalStyle.at("fill").is("auto") || globalStyle.at("stroke").is("auto");
    // Get from color palette by default.
    if !color.truthy() || colorCallback.is_some() || hasAutoColor {
        // Note: If some series has color specified (e.g., by itemStyle.color), we DO NOT
        // make it effect palette. Because some scenarios users need to make some series
        // transparent or as background, which should better not effect the palette.
        // TODO series count changed.
        let colorPalette =
            seriesModel.getColorFromPalette(&seriesModel.name(), None, Some(ecModel.getSeriesCount()));
        if !color.truthy() {
            globalStyle.set(colorKey, colorPalette.clone());
            data.setVisual("colorFromPalette", true);
        }
        for key in ["fill", "stroke"] {
            let own = globalStyle.at(key);
            if own.is("auto") || own.as_func().is_some() {
                globalStyle.set(key, colorPalette.clone());
            }
        }
    }

    data.setVisual("style", globalStyle.clone());
    data.setVisual("drawType", colorKey);

    // Only visible series has each data be visual encoded
    if let (false, Some(colorCallback)) = (ecModel.isSeriesFiltered(seriesModel), colorCallback) {
        data.setVisual("colorFromPalette", false);

        let seriesModel = seriesModel.clone();
        return Some(StageHandlerProgressExecutor::dataEach(move |data, idx| {
            let dataParams = seriesModel.getDataParams(idx, None);
            let mut itemStyle = globalStyle.clone();
            itemStyle.set(colorKey, (colorCallback.0)(&[dataParams.into()]));
            data.setItemVisual(idx, "style", itemStyle);
        }));
    }
    None
}

pub fn seriesStyleTask() -> StageHandler {
    StageHandler::series(None, resetSeriesStyle).performRawSeries()
}

fn resetDataStyle(
    seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value,
) -> Option<StageHandlerProgressExecutor> {
    let props = seriesModel.hooks.seriesProps();
    let data = seriesModel.getData();
    if props.ignoreStyleOnData || !data.hasItemOption.get() {
        return None;
    }

    let stylePath = props.visualStyleAccessPath;
    // Set in itemStyle
    let mapper = getStyleMapper(seriesModel, stylePath);

    let colorKey = data.getVisual("drawType").as_str().map(Str::new).unwrap_or_default();

    Some(StageHandlerProgressExecutor::dataEach(move |data, idx| {
        // Not use getItemModel for performance considuration
        let rawItem = data.getRawDataItem(idx);
        let itemStyleOption = rawItem.get(stylePath);
        if !itemStyleOption.truthy() {
            return;
        }
        let sharedModel = Model::new(itemStyleOption.clone(), None, <_>::default());
        let style = mapper(&sharedModel, &[], None);

        data.updateItemVisual(idx, "style", |existsStyle| existsStyle.extend(&style));

        let decal = itemStyleOption.get("decal");
        if decal.truthy() {
            data.setItemVisual(idx, "decal", decal.clone());
        }

        if style.contains_key(&colorKey) {
            data.setItemVisual(idx, "colorFromPalette", false);
        }
    }))
}

pub fn dataStyleTask() -> StageHandler {
    StageHandler::series(None, resetDataStyle)
}

// Pick color from palette for the data which has not been set with color yet.
// Note: do not support stream rendering. No such cases yet.
fn resetDataColorPalette(ecModel: &Rc<GlobalModel>, _: &Api, _: &Value) {
    // Each type of series uses one scope.
    // Pie and funnel are using different scopes.
    let mut paletteScopeGroupByType: HashMap<String, PaletteScope> = HashMap::new();

    ecModel.eachSeries(|seriesModel, _| {
        if seriesModel.isColorBySeries() {
            return;
        }
        let key = format!("{}-{}", seriesModel.type_(), seriesModel.get("colorBy").to_js_string());
        let colorScope = paletteScopeGroupByType.entry(key).or_default();

        let dataAll = seriesModel.getRawData();
        let data = seriesModel.getData();

        let colorKey = getDefaultColorKey(seriesModel);

        let idxMap: HashMap<usize, usize> = (0..data.count()).map(|idx| (data.getRawIndex(idx), idx)).collect();

        // Iterate on data before filtered. To make sure color from palette can be
        // Consistent when toggling legend.
        for rawIdx in 0..dataAll.count() {
            let idx = idxMap.get(&rawIdx).copied();
            // Get color from palette for each data only when the color is inherited from series color, which is
            // also picked from color palette. So following situation is not in the case:
            // 1. series.itemStyle.color is set
            // 2. color is encoded by visualMap
            let fromPalette = match idx {
                Some(idx) => data.getItemVisual(idx, "colorFromPalette"),
                None => data.getVisual("colorFromPalette"),
            };
            if fromPalette.truthy() {
                let name = match dataAll.getName(rawIdx) {
                    name if name.is_empty() => Str::from(rawIdx.to_string()),
                    name => name,
                };
                let color = seriesModel.getColorFromPalette(&name, Some(colorScope), Some(dataAll.count()));
                if let Some(idx) = idx {
                    data.updateItemVisual(idx, "style", |itemStyle| itemStyle.set(colorKey, color));
                }
            }
        }
    });
}

pub fn dataColorPaletteTask() -> StageHandler {
    StageHandler::overall(resetDataColorPalette).performRawSeries()
}
