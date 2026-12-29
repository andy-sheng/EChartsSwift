// Ported from echarts/src/chart/themeRiver/ThemeRiverSeries.ts — keep in sync with upstream
//!
//! (`nameMap` of upstream is left out, because nothing uses it.)

use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::core::jsMath;

use crate::model::mixin::TooltipFormatResult;
use crate::component::tooltip::tooltipMarkup::{TooltipMarkupFragment, TooltipMarkupNameValueBlock};
use crate::coord::Axis;
use crate::data::helper::createDimensions::{prepareSeriesDataSchema, PrepareSeriesDataSchemaParams};
use crate::data::helper::dimensionHelper::getDimensionTypeByAxis;
use crate::data::{createSourceFromSeriesDataOption, DimensionDefinition};
use crate::data::SeriesData;
use crate::model::{
    registerClass, AxisTooltipData, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, SeriesModel,
};
use crate::util::model::{groupData, SINGLE_REFERRING};
use crate::util::types::DimensionType;
use crate::visual::LegendVisualProvider;

pub const SERIES_TYPE_THEME_RIVER: &str = "themeRiver";

const DATA_NAME_INDEX: usize = 2;

pub struct LayerSeries {
    pub name: Value,
    pub indices: Vec<usize>,
}

struct ThemeRiverSeriesModel;

impl ComponentHooks for ThemeRiverSeriesModel {
    /// @override
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.superInit(ecModel);

        // Put this function here is for the sake of consistency of code style.
        // Enable legend selection for each data item
        // Use a function instead of direct access because data reference may changed
        let weakData = Rc::downgrade(this);
        let weakRawData = weakData.clone();
        this.series.legendVisualProvider.replace(Some(Rc::new(LegendVisualProvider::new(
            move || weakData.upgrade().expect("the legend asks for a series that exists").getData(),
            move || weakRawData.upgrade().expect("the legend asks for a series that exists").getRawData(),
        ))));
    }

    /// @override
    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        let singleAxisModels = this.getReferringComponents("singleAxis", SINGLE_REFERRING).models;

        // (Upstream throws an error if there is no such axis.)
        let axisType = singleAxisModels.first().map_or(Value::Undefined, |singleAxisModel| singleAxisModel.get("type"));

        // filter the data item with the value of label is undefined
        let filterData = this.get("data");
        let filterData = filterData.as_array().unwrap_or(&[]).iter();
        let filterData = filterData.filter(|dataItem| !matches!(dataItem.at(DATA_NAME_INDEX), Value::Undefined)).cloned().collect();

        // ??? TODO design a stage to transfer data for themeRiver and lines?
        let data = fixData(filterData);

        let define = |name: &'static str, type_: DimensionType| DimensionDefinition {
            name: Some(name.into()),
            type_: Some(type_),
            ..Default::default()
        };
        let source = createSourceFromSeriesDataOption(&data.into());
        let schema = prepareSeriesDataSchema(
            &source,
            PrepareSeriesDataSchemaParams {
                coordDimensions: vec!["single".into()],
                dimensionsDefine: Some(vec![
                    define("time", getDimensionTypeByAxis(&axisType.to_js_string())),
                    define("value", DimensionType::Float),
                    define("name", DimensionType::Ordinal),
                ]),
                encodeDefine: Some(obj! { single: 0, value: 1, itemName: 2 }),
                ..Default::default()
            },
        );

        let list = Rc::new(SeriesData::fromDimensions(schema.dimensions, Rc::downgrade(this)));
        list.initData(source, Vec::new(), None);

        Some(list)
    }

    /// Get data indices for show tooltip content
    fn getAxisTooltipData(&self, this: &ComponentModel, dim: &[Str], value: f64, _: &Axis) -> Option<AxisTooltipData> {
        let data = this.getData();
        let layerSeries = getLayerSeries(this);
        let mut indices = Vec::new();
        let mut nestestValue = Value::Undefined;

        for layer in &layerSeries {
            let mut minDist = f64::MAX;
            let mut nearestIdx = None;
            for index in &layer.indices {
                let theValue = data.getValues(&dim[..dim.len().min(1)], *index).pop().unwrap_or_default();
                let dist = (theValue.to_number() - value).abs();
                if dist <= minDist {
                    nestestValue = theValue;
                    minDist = dist;
                    nearestIdx = Some(*index);
                }
            }
            // (Upstream has the index -1 if there is none, for which the tooltip has no content.)
            indices.extend(nearestIdx);
        }

        Some(AxisTooltipData { dataIndices: indices, nestestValue })
    }

    fn formatTooltip(&self, this: &Rc<ComponentModel>, dataIndex: usize, _: bool, _: Option<&str>) -> TooltipFormatResult {
        let data = this.getData();
        let name = data.getName(dataIndex);
        let value = data.mapDimension("value").map_or(f64::NAN, |valueDim| data.get(&valueDim, dataIndex));

        TooltipFormatResult::Fragment(TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
            name: name.into(),
            value: value.into(),
            ..Default::default()
        }))
    }
}

/// The names of the layers, which are the keys of the `Map` of upstream: `1` and `'1'` are different.
fn nameKey(name: &Value) -> (bool, Str) {
    (name.as_str().is_some(), name.to_js_string().into())
}

/// The order in which `for in` visits the keys of an object: integers first
fn forInOrder(mut keys: Vec<Str>) -> Vec<Str> {
    let arrayIndex = |key: &Str| key.parse::<u32>().ok().filter(|index| *index != u32::MAX && *index.to_string() == **key);
    // (The sort is stable.)
    keys.sort_by_key(|key| arrayIndex(key).map_or((1, 0), |index| (0, index)));
    keys
}

/// If there is no value of a certain point in the time for some event,set it value to 0.
///
/// @param {Array} data  initial data in the option
/// @return {Array}
fn fixData(mut data: Vec<Value>) -> Vec<Value> {
    // Make sure every layer data get the same keys.
    // (Upstream also marks which layer has visited a key.)
    let mut timeValueKeys: Vec<Str> = Vec::new();
    let mut knownTimeValues = std::collections::HashSet::new();

    // grouped data by name
    let groupResult = groupData(data.clone(), |item| nameKey(item.at(DATA_NAME_INDEX)));
    for item in &data {
        let timeValue: Str = item.at(0).to_js_string().into();
        if knownTimeValues.insert(timeValue.clone()) {
            timeValueKeys.push(timeValue);
        }
    }
    let timeValueKeys = forInOrder(timeValueKeys);

    for (_, dataList) in &groupResult {
        let name = dataList[0].at(DATA_NAME_INDEX);
        let visited: std::collections::HashSet<Str> =
            dataList.iter().map(|item| item.at(0).to_js_string().into()).collect();

        for timeValue in timeValueKeys.iter().filter(|timeValue| !visited.contains(*timeValue)) {
            data.push(vec![timeValue.clone().into(), 0.0.into(), name.clone()].into());
        }
    }
    data
}

/// The raw data is divided into multiple layers and each layer
///     has same name.
pub fn getLayerSeries(seriesModel: &SeriesModel) -> Vec<LayerSeries> {
    let data = seriesModel.getData();

    let timeDim = data.mapDimension("single").unwrap_or_default();
    let time = |index: usize| data.getValues(std::slice::from_ref(&timeDim), index)[0].to_number();
    let name = |index: usize| data.getValues(&["name".into()], index).remove(0);

    // data group by name
    let groupResult = groupData(0..data.count(), |index| nameKey(&name(*index)));
    let toLayer = |(_, mut items): (_, Vec<usize>)| {
        jsMath::sort(&mut items, |index1, index2| time(*index1) - time(*index2));
        LayerSeries { name: name(items[0]), indices: items }
    };
    groupResult.into_iter().map(toLayer).collect()
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.themeRiver".into(),
        dependencies: &["singleAxis"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.themeRiver.json"),
        hooks: || Box::new(ThemeRiverSeriesModel),
    });
}
