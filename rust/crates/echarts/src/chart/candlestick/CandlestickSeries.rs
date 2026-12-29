// Ported from echarts/src/chart/candlestick/CandlestickSeries.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Str;

use crate::chart::helper::whiskerBoxCommon::{whiskerBoxGetBaseAxis, whiskerBoxGetInitialData};
use crate::coord::Axis;
use crate::data::helper::createDimensions::DimsDefItem;
use crate::data::SeriesData;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel};

pub const SERIES_TYPE_CANDLESTICK: &str = "candlestick";

fn defaultValueDimensions() -> Vec<DimsDefItem> {
    ["open", "close", "lowest", "highest"]
        .map(|name| DimsDefItem { name: name.into(), defaultTooltip: true })
        .to_vec()
}

struct CandlestickSeriesModel;

impl ComponentHooks for CandlestickSeriesModel {
    fn getInitialData(&self, this: &Rc<ComponentModel>, ecModel: &GlobalModel) -> Option<Rc<SeriesData>> {
        Some(whiskerBoxGetInitialData(this, ecModel, &defaultValueDimensions()))
    }

    fn getBaseAxis(&self, this: &ComponentModel) -> Option<Rc<Axis>> {
        whiskerBoxGetBaseAxis(this)
    }

    // TODO: `getShadowDim` (the dataZoom data shadow)
    // TODO: brushSelector (the brush component is not ported)
}

/// upstream: `getShadowDim` of `CandlestickSeriesModel`: get dimension for shadow in dataZoom
pub fn getShadowDim() -> Str {
    "open".into()
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.candlestick".into(),
        dependencies: &["xAxis", "yAxis", "grid"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.candlestick.json"),
        hooks: || Box::new(CandlestickSeriesModel),
    });
}
