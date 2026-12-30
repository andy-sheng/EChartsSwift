// Ported from echarts/src/visual/symbol.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Func, Value};

use crate::core::{Api, StageHandler, StageHandlerProgressExecutor};
use crate::model::{GlobalModel, SeriesModel};

const SYMBOL_PROPS_WITH_CB: [&str; 4] = ["symbol", "symbolSize", "symbolRotate", "symbolOffset"];
const SYMBOL_PROPS: [&str; 5] = ["symbol", "symbolSize", "symbolRotate", "symbolOffset", "symbolKeepAspect"];

// Encoding visual for all series include which is filtered for legend drawing
fn resetSeriesSymbol(
    seriesModel: &Rc<SeriesModel>, ecModel: &Rc<GlobalModel>, _: &Api, _: &Value,
) -> Option<StageHandlerProgressExecutor> {
    let data = seriesModel.getData();

    let legendIcon = seriesModel.series.legendIcon.borrow().clone();
    if legendIcon.truthy() {
        data.setVisual("legendIcon", legendIcon.clone());
    }

    let props = seriesModel.hooks.seriesProps();
    if !props.hasSymbolVisual {
        return None;
    }

    let mut symbolOptions = obj! {};
    let mut symbolOptionsCb: Vec<(&'static str, Func)> = Vec::new();
    for symbolPropName in SYMBOL_PROPS_WITH_CB {
        match seriesModel.get(symbolPropName) {
            Value::Func(val) => symbolOptionsCb.push((symbolPropName, val)),
            val => symbolOptions.set(symbolPropName, val),
        }
    }
    let symbol = symbolOptions.at("symbol").clone().or_falsy(props.defaultSymbol);
    symbolOptions.set("symbol", symbol.clone());

    let mut visual = obj! {
        legendIcon: legendIcon.or_falsy(symbol),
        symbolKeepAspect: seriesModel.get("symbolKeepAspect"),
    };
    visual.extend(&symbolOptions);
    data.setVisuals(&visual);

    // Only visible series has each data be visual encoded
    if symbolOptionsCb.is_empty() || ecModel.isSeriesFiltered(seriesModel) {
        return None;
    }

    let seriesModel = seriesModel.clone();
    Some(StageHandlerProgressExecutor::dataEach(move |data, idx| {
        let args = [seriesModel.getRawValue(idx, None), seriesModel.getDataParams(idx, None).into()];
        for (symbolPropName, callback) in &symbolOptionsCb {
            data.setItemVisual(idx, *symbolPropName, (callback.0)(&args));
        }
    }))
}

// For legend.
pub fn seriesSymbolTask() -> StageHandler {
    StageHandler::series(None, resetSeriesSymbol).performRawSeries()
}

fn resetDataSymbol(
    seriesModel: &Rc<SeriesModel>, ecModel: &Rc<GlobalModel>, _: &Api, _: &Value,
) -> Option<StageHandlerProgressExecutor> {
    if !seriesModel.hooks.seriesProps().hasSymbolVisual {
        return None;
    }
    // Only visible series has each data be visual encoded
    if ecModel.isSeriesFiltered(seriesModel) {
        return None;
    }

    let data = seriesModel.getData();

    data.hasItemOption.get().then(|| {
        StageHandlerProgressExecutor::dataEach(|data, idx| {
            let itemModel = data.getItemModel(idx);

            for symbolPropName in SYMBOL_PROPS {
                let val = itemModel.getShallowIgnoreParent(symbolPropName, true);
                if !val.is_nullish() {
                    data.setItemVisual(idx, symbolPropName, val);
                }
            }
        })
    })
}

// For legend.
pub fn dataSymbolTask() -> StageHandler {
    StageHandler::series(None, resetDataSymbol).performRawSeries()
}
