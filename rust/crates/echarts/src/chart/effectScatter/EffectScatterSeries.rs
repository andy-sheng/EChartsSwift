// Ported from echarts/src/chart/effectScatter/EffectScatterSeries.ts — keep in sync with upstream

use std::rc::Rc;

use crate::chart::helper::createSeriesData::{createSeriesData, CreateSeriesDataOpt, UseEncodeDefaulter};
use crate::data::SeriesData;
use crate::model::{registerClass, BrushSelector, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, SeriesProps};

struct EffectScatterSeriesModel;

impl ComponentHooks for EffectScatterSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps { hasSymbolVisual: true, ..SeriesProps::default() }
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        let opt = CreateSeriesDataOpt { useEncodeDefaulter: UseEncodeDefaulter::Yes, ..Default::default() };
        Some(createSeriesData(None, this, opt))
    }

    fn brushSelector(&self) -> Option<BrushSelector> {
        Some(|dataIndex, data, selectors| selectors.point(&data.getItemLayout(dataIndex)))
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.effectScatter".into(),
        dependencies: &["grid", "polar"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.effectScatter.json"),
        hooks: || Box::new(EffectScatterSeriesModel),
    });
}
