// Ported from echarts/src/chart/bar/BarSeries.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use super::base_bar_series;
use crate::chart::helper::createSeriesData::{createSeriesData, CreateSeriesDataOpt, UseEncodeDefaulter};
use crate::coord::Axis;
use crate::core::Pipeline;
use crate::data::SeriesData;
use crate::model::{
    registerClass, BrushSelector, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, PipelineContext,
};
use crate::util::model::preparePipelineContext;
use crate::view::View;

struct BarSeriesModel;

impl ComponentHooks for BarSeriesModel {
    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        let opt = CreateSeriesDataOpt {
            useEncodeDefaulter: UseEncodeDefaulter::Yes,
            createInvertedIndices: this.getShallowIgnoreParent("realtimeSort", true).truthy(),
            ..Default::default()
        };
        Some(createSeriesData(None, this, opt))
    }

    fn getProgressive(&self, this: &ComponentModel) -> f64 {
        // Do not support progressive in normal mode.
        if this.get("large").truthy() { this.get("progressive").to_number() } else { 0.0 }
    }

    fn __preparePipelineContext(&self, this: &ComponentModel, view: &View, pipeline: &Pipeline) -> PipelineContext {
        let mut context = preparePipelineContext(this, view, pipeline);
        // Do not support progressive in normal mode.
        if context.progressiveRender {
            context.large = true;
        }
        context
    }

    fn getMarkerPosition(
        &self, this: &ComponentModel, value: &[Value], dims: Option<[&str; 2]>, startingAtTick: bool,
    ) -> Option<[f64; 2]> {
        base_bar_series::getMarkerPosition(this, value, dims, startingAtTick)
    }

    fn brushSelector(&self) -> Option<BrushSelector> {
        Some(|dataIndex, data, selectors| selectors.rect(&data.getItemLayout(dataIndex)))
    }

    fn __requireStartValue(&self, this: &ComponentModel, axis: &Axis) -> bool {
        base_bar_series::requireStartValue(this, axis)
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.bar".into(),
        dependencies: &["grid", "polar"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.bar.json"),
        hooks: || Box::new(BarSeriesModel),
    });
}
