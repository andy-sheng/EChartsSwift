// Ported from echarts/src/chart/scatter/ScatterSeries.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Str;

use crate::chart::helper::createSeriesData::{createSeriesData, CreateSeriesDataOpt, UseEncodeDefaulter};
use crate::data::SeriesData;
use crate::model::{registerClass, BrushSelector, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, SeriesProps};

struct ScatterSeriesModel;

impl ComponentHooks for ScatterSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps { hasSymbolVisual: true, ..SeriesProps::default() }
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        let opt = CreateSeriesDataOpt { useEncodeDefaulter: UseEncodeDefaulter::Yes, ..Default::default() };
        Some(createSeriesData(None, this, opt))
    }

    fn getProgressive(&self, this: &ComponentModel) -> f64 {
        let progressive = this.getShallowIgnoreParent("progressive", true);
        if progressive.is_nullish() {
            // PENDING
            let large = this.getShallowIgnoreParent("large", true).truthy();
            return if large { 5e3 } else { this.get("progressive").to_number() };
        }
        progressive.to_number()
    }

    fn getProgressiveThreshold(&self, this: &ComponentModel) -> f64 {
        let progressiveThreshold = this.getShallowIgnoreParent("progressiveThreshold", true);
        if progressiveThreshold.is_nullish() {
            // PENDING
            let large = this.getShallowIgnoreParent("large", true).truthy();
            return if large { 1e4 } else { this.get("progressiveThreshold").to_number() };
        }
        progressiveThreshold.to_number()
    }

    fn brushSelector(&self) -> Option<BrushSelector> {
        Some(|dataIndex, data, selectors| selectors.point(&data.getItemLayout(dataIndex)))
    }

    fn getZLevelKey(&self, this: &ComponentModel) -> Str {
        // PENDING: See `GET_ZLEVEL_KEY_FOR_PROGRESSIVE`
        if this.getData().count() as f64 > self.getProgressiveThreshold(this) { this.id.clone() } else { "".into() }
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.scatter".into(),
        dependencies: &["grid", "polar", "geo", "singleAxis", "calendar", "matrix"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.scatter.json"),
        hooks: || Box::new(ScatterSeriesModel),
    });
}
