// Ported from echarts/src/chart/pie/PieSeries.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::{Object, Value};

use crate::chart::helper::createSeriesDataSimply::createSeriesDataSimply;
use crate::core::coordinateSystem::registerLayOutOnCoordSysUsage;
use crate::data::helper::createDimensions::PrepareSeriesDataSchemaParams;
use crate::data::helper::sourceHelper::makeSeriesEncodeForNameBased;
use crate::data::SeriesData;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel};
use crate::util::model::defaultEmphasis;
use crate::util::number::getPercentSeats;
use crate::visual::LegendVisualProvider;

pub const SERIES_TYPE_PIE: &str = "pie";

/// upstream: `innerData`, but with the data that the seats are for
#[derive(Default)]
struct Seats {
    data: Weak<SeriesData>,
    seats: Vec<f64>,
}

struct PieSeriesModel;

impl ComponentHooks for PieSeriesModel {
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

    fn getDataParams(&self, this: &ComponentModel, dataIndex: usize, dataType: Option<&str>) -> Object {
        let data = this.getData();
        // update seats when data is changed
        let dataInner = this.inner::<RefCell<Seats>>();
        let mut dataInner = dataInner.borrow_mut();
        if !std::ptr::eq(dataInner.data.as_ptr(), &*data) {
            let mut valueList = Vec::new();
            if let Some(valueDim) = data.mapDimension("value") {
                data.each(&[valueDim], |value, _| valueList.push(value[0]));
            }
            let seats = getPercentSeats(&valueList, this.get("percentPrecision").to_number() as i32);
            *dataInner = Seats { data: Rc::downgrade(&data), seats };
        }
        let mut params = this.baseDataParams(dataIndex, dataType);
        // seats may be empty when sum is 0
        params.set("percent", dataInner.seats.get(dataIndex).copied().unwrap_or(0.0));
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
        let isShown = |labelLine: &Value, label: &Value| labelLine.get("show").truthy() && label.get("show").truthy();
        let normal = isShown(option.at("labelLine"), option.at("label"));
        let emphasis = option.at("emphasis");
        let emphasis = isShown(emphasis.get("labelLine"), emphasis.get("label"));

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
        type_: "series.pie".into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.pie.json"),
        hooks: || Box::new(PieSeriesModel),
    });
    // Not able to validate `center` type here.
    // But percentage center, such as '12%', is not allowed in this case.
    registerLayOutOnCoordSysUsage("series.pie", Some(|model| model.getShallow("center")));
}
