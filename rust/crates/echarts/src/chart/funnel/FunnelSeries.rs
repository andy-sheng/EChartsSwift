// Ported from echarts/src/chart/funnel/FunnelSeries.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Object, Value};

use crate::chart::helper::createSeriesDataSimply::createSeriesDataSimply;
use crate::data::helper::createDimensions::PrepareSeriesDataSchemaParams;
use crate::data::helper::sourceHelper::makeSeriesEncodeForNameBased;
use crate::data::SeriesData;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel};
use crate::util::model::defaultEmphasis;
use crate::visual::LegendVisualProvider;

pub const SERIES_TYPE_FUNNEL: &str = "funnel";

struct FunnelSeriesModel;

impl ComponentHooks for FunnelSeriesModel {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.superInit(ecModel);

        // Enable legend selection for each data item
        // Use a function instead of direct access because data reference may changed
        let weakData = Rc::downgrade(this);
        let weakRawData = weakData.clone();
        this.series.legendVisualProvider.replace(Some(Rc::new(LegendVisualProvider::new(
            move || weakData.upgrade().expect("the legend asks for a series that exists").getData(),
            move || weakRawData.upgrade().expect("the legend asks for a series that exists").getRawData(),
        ))));
        // Extend labelLine emphasis
        _defaultLabelLine(this);
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        Some(createSeriesDataSimply(
            this,
            PrepareSeriesDataSchemaParams {
                coordDimensions: vec!["value".into()],
                encodeDefaulter: Some(&|source, dimCount| makeSeriesEncodeForNameBased(this, source, dimCount)),
                ..Default::default()
            },
        ))
    }

    // Overwrite
    fn getDataParams(&self, this: &ComponentModel, dataIndex: usize, dataType: Option<&str>) -> Object {
        let data = this.getData();
        let mut params = this.baseDataParams(dataIndex, dataType);
        let valueDim = data.mapDimension("value");
        let sum = valueDim.as_ref().map_or(f64::NAN, |valueDim| data.getSum(valueDim.clone()));
        // Percent is 0 if sum is 0
        let percent = if sum == 0.0 || sum.is_nan() {
            0.0
        } else {
            let value = valueDim.map_or(f64::NAN, |valueDim| data.get(&valueDim, dataIndex));
            jsvalue::to_fixed(value / sum * 100.0, 2).parse().unwrap_or(f64::NAN)
        };
        params.set("percent", percent);

        if let Some(vars) = params.get_mut("$vars").and_then(Value::array_mut) {
            vars.push("percent".into());
        }
        params
    }
}

fn _defaultLabelLine(this: &ComponentModel) {
    this.updateOption(|option| {
        // Extend labelLine emphasis
        defaultEmphasis(option, "labelLine", &["show"]);

        // Not show label line if `label.normal.show = false`
        let normal = option.at("labelLine").get("show").truthy() && option.at("label").get("show").truthy();
        let emphasis = option.at("emphasis");
        let emphasis = emphasis.get("labelLine").get("show").truthy() && emphasis.get("label").get("show").truthy();

        if let Some(labelLineNormalOpt) = option.get_mut("labelLine").and_then(Value::object_mut) {
            labelLineNormalOpt.set("show", normal);
        }
        let emphasisOpt = option.get_mut("emphasis").and_then(Value::object_mut);
        if let Some(labelLineEmphasisOpt) =
            emphasisOpt.and_then(|emphasis| emphasis.get_mut("labelLine")).and_then(Value::object_mut)
        {
            labelLineEmphasisOpt.set("show", emphasis);
        }
    });
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.funnel".into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.funnel.json"),
        hooks: || Box::new(FunnelSeriesModel),
    });
}
