// Ported from echarts/src/chart/candlestick/CandlestickSeries.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Str;

use crate::chart::helper::whiskerBoxCommon::{whiskerBoxGetBaseAxis, whiskerBoxGetInitialData};
use crate::coord::Axis;
use crate::data::helper::createDimensions::DimsDefItem;
use crate::data::SeriesData;
use crate::model::{registerClass, BrushSelector, ComponentClass, ComponentHooks, ComponentModel, GlobalModel};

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

    /// Get dimension for shadow in dataZoom
    fn getShadowDim(&self, _this: &ComponentModel) -> Option<Str> {
        Some("open".into())
    }

    fn brushSelector(&self) -> Option<BrushSelector> {
        Some(|dataIndex, data, selectors| selectors.rect(data.getItemLayout(dataIndex).get("brushRect")))
    }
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
