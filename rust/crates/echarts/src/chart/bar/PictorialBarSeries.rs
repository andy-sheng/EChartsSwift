// Ported from echarts/src/chart/bar/PictorialBarSeries.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use super::base_bar_series;
use crate::chart::helper::createSeriesData::{createSeriesData, CreateSeriesDataOpt, UseEncodeDefaulter};
use crate::coord::Axis;
use crate::data::SeriesData;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, SeriesProps};

struct PictorialBarSeriesModel;

impl ComponentHooks for PictorialBarSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps { hasSymbolVisual: true, defaultSymbol: "roundRect", ..SeriesProps::default() }
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        // Disable stack.
        this.updateOption(|option| option.set("stack", Value::Null));
        let opt = CreateSeriesDataOpt { useEncodeDefaulter: UseEncodeDefaulter::Yes, ..Default::default() };
        Some(createSeriesData(None, this, opt))
    }

    fn getMarkerPosition(
        &self, this: &ComponentModel, value: &[Value], dims: Option<[&str; 2]>, startingAtTick: bool,
    ) -> Option<[f64; 2]> {
        base_bar_series::getMarkerPosition(this, value, dims, startingAtTick)
    }

    fn __requireStartValue(&self, this: &ComponentModel, axis: &Axis) -> bool {
        base_bar_series::requireStartValue(this, axis)
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.pictorialBar".into(),
        dependencies: &["grid"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.pictorialBar.json"),
        hooks: || Box::new(PictorialBarSeriesModel),
    });
}
