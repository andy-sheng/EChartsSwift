// Ported from echarts/src/chart/lines/linesVisual.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::core::{StageHandler, StageHandlerProgressExecutor};
use crate::data::SeriesData;

fn normalize(a: Value) -> [Value; 2] {
    if a.is_array() { [a.at(0).clone(), a.at(1).clone()] } else { [a.clone(), a] }
}

pub fn linesVisual() -> StageHandler {
    StageHandler::series(Some("lines"), |seriesModel, _, _, _| {
        let [fromSymbol, toSymbol] = normalize(seriesModel.get("symbol"));
        let [fromSymbolSize, toSymbolSize] = normalize(seriesModel.get("symbolSize"));
        let data = seriesModel.getData();

        data.setVisual("fromSymbol", fromSymbol);
        data.setVisual("toSymbol", toSymbol);
        data.setVisual("fromSymbolSize", fromSymbolSize);
        data.setVisual("toSymbolSize", toSymbolSize);

        let dataEach = |data: &Rc<SeriesData>, idx: usize| {
            let itemModel = data.getItemModel(idx);
            let [fromSymbol, toSymbol] = normalize(itemModel.getShallowIgnoreParent("symbol", true));
            let [fromSymbolSize, toSymbolSize] = normalize(itemModel.getShallowIgnoreParent("symbolSize", true));

            for (key, value) in [
                ("fromSymbol", fromSymbol),
                ("toSymbol", toSymbol),
                ("fromSymbolSize", fromSymbolSize),
                ("toSymbolSize", toSymbolSize),
            ] {
                if value.truthy() {
                    data.setItemVisual(idx, key, value);
                }
            }
        };

        data.hasItemOption.get().then(|| StageHandlerProgressExecutor::dataEach(dataEach))
    })
}
