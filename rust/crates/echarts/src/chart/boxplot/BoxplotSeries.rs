// Ported from echarts/src/chart/boxplot/BoxplotSeries.ts — keep in sync with upstream

use std::rc::Rc;

use crate::chart::helper::whiskerBoxCommon::{whiskerBoxGetBaseAxis, whiskerBoxGetInitialData};
use crate::coord::Axis;
use crate::data::helper::createDimensions::DimsDefItem;
use crate::data::SeriesData;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, DrawType, GlobalModel, SeriesProps};

pub const SERIES_TYPE_BOXPLOT: &str = "boxplot";

// TODO
// box width represents group size, so dimension should have 'size'.

/// The meanings of 'min' and 'max' depend on user,
/// and echarts do not need to know it.
///
/// See <https://en.wikipedia.org/wiki/Box_plot>
fn defaultValueDimensions() -> Vec<DimsDefItem> {
    ["min", "Q1", "median", "Q3", "max"]
        .map(|name| DimsDefItem { name: name.into(), defaultTooltip: true })
        .to_vec()
}

struct BoxplotSeriesModel;

impl ComponentHooks for BoxplotSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps { visualDrawType: DrawType::Stroke, ..SeriesProps::default() }
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, ecModel: &GlobalModel) -> Option<Rc<SeriesData>> {
        Some(whiskerBoxGetInitialData(this, ecModel, &defaultValueDimensions()))
    }

    fn getBaseAxis(&self, this: &ComponentModel) -> Option<Rc<Axis>> {
        whiskerBoxGetBaseAxis(this)
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.boxplot".into(),
        dependencies: &["xAxis", "yAxis", "grid"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.boxplot.json"),
        hooks: || Box::new(BoxplotSeriesModel),
    });
}
