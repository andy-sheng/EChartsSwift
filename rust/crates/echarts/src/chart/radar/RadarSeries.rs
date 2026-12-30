// Ported from echarts/src/chart/radar/RadarSeries.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::chart::helper::createSeriesDataSimply::createSeriesDataSimply;
use crate::component::tooltip::{
    retrieveVisualColorForTooltipMarker, TooltipMarkupFragment, TooltipMarkupNameValueBlock, TooltipMarkupSection,
};
use crate::coord::radar::{radarOf, IndicatorAxis};
use crate::data::helper::createDimensions::PrepareSeriesDataSchemaParams;
use crate::data::SeriesData;
use crate::model::mixin::TooltipFormatResult;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, SeriesProps};
use crate::visual::LegendVisualProvider;

pub const SERIES_TYPE_RADAR: &str = "radar";

struct RadarSeriesModel;

impl ComponentHooks for RadarSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps { hasSymbolVisual: true, ..SeriesProps::default() }
    }

    // Overwrite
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
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        Some(createSeriesDataSimply(
            this,
            PrepareSeriesDataSchemaParams {
                generateCoord: Some("indicator_".into()),
                generateCoordCount: Some(isize::MAX as usize),
                ..Default::default()
            },
        ))
    }

    fn formatTooltip(
        &self,
        this: &Rc<ComponentModel>,
        dataIndex: usize,
        _multipleSeries: bool,
        _dataType: Option<&str>,
    ) -> TooltipFormatResult {
        let data = this.getData();
        let coordSys = radarOf(this);
        let indicatorAxes = coordSys.as_ref().map_or(&[][..], |coordSys| coordSys.getIndicatorAxes());
        let name = data.getName(dataIndex);
        let nameToDisplay = if name.is_empty() { this.name() } else { name };
        let markerColor = retrieveVisualColorForTooltipMarker(this, dataIndex);

        TooltipFormatResult::Fragment(TooltipMarkupFragment::Section(TooltipMarkupSection {
            header: nameToDisplay.into(),
            sortBlocks: true,
            blocks: indicatorAxes
                .iter()
                .map(|axis| {
                    let val = Value::from(data.mapDimension(&axis.dim).map(|dim| data.get(&dim, dataIndex)));
                    TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
                        markerType: "subItem".into(),
                        markerColor: markerColor.clone().into(),
                        name: axis.inner::<IndicatorAxis>().name.borrow().clone(),
                        value: val.clone(),
                        sortParam: val,
                        ..Default::default()
                    })
                })
                .collect(),
            ..Default::default()
        }))
    }

    fn getTooltipPosition(&self, this: &ComponentModel, dataIndex: usize) -> Option<Vec<f64>> {
        let data = this.getData();
        let coordSys = radarOf(this)?;
        coordSys.getIndicatorAxes().iter().enumerate().find_map(|(i, axis)| {
            let value = data.mapDimension(&axis.dim).map_or(f64::NAN, |dim| data.get(&dim, dataIndex));
            (!value.is_nan()).then(|| coordSys.valueToPoint(value, i).to_vec())
        })
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.radar".into(),
        dependencies: &["radar"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.radar.json"),
        hooks: || Box::new(RadarSeriesModel),
    });
}
