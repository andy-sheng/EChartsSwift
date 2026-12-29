// Ported from echarts/src/component/timeline/TimelineModel.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Str, Value};

use crate::component::tooltip::{TooltipMarkupFragment, TooltipMarkupNameValueBlock};
use crate::coord::Axis;
use crate::data::{SeriesData, SeriesDimensionDefine};
use crate::model::mixin::TooltipFormatResult;
use crate::model::{ComponentHooks, ComponentModel, GlobalModel};
use crate::scale::ScaleTick;
use crate::util::model::{convertOptionIdName, getDataItemValue};
use crate::util::types::DimensionType;

#[derive(Default)]
pub(super) struct TimelineModelInner {
    _names: RefCell<Vec<Str>>,

    /// What the view gives to the model, for `formatTooltip`
    pub axis: RefCell<Option<Rc<Axis>>>,
}

pub struct TimelineModelHooks;

impl ComponentHooks for TimelineModelHooks {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.superInit(ecModel);
        _initData(this);
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, option: &Value, ecModel: &Rc<GlobalModel>) {
        this.superMergeOption(option, ecModel);
        _initData(this);
    }

    /// upstream: `SliderTimelineView['render']` sets this method.
    fn formatTooltip(&self, this: &Rc<ComponentModel>, dataIndex: usize, _: bool, _: Option<&str>) -> TooltipFormatResult {
        let axis = this.inner::<TimelineModelInner>().axis.borrow().clone();
        let name = axis.map(|axis| axis.scale.getLabel(&ScaleTick::new(dataIndex as f64))).unwrap_or_default();
        TooltipFormatResult::Fragment(TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
            noName: true,
            value: name.into(),
            ..Default::default()
        }))
    }
}

pub fn setCurrentIndex(this: &ComponentModel, currentIndex: Option<f64>) {
    let mut currentIndex = currentIndex.unwrap_or_else(|| getCurrentIndex(this));
    let count = this.getData().count() as f64;

    if this.option().get("loop").truthy() {
        currentIndex = (currentIndex % count + count) % count;
    } else {
        if currentIndex >= count {
            currentIndex = count - 1.0;
        }
        if currentIndex < 0.0 {
            currentIndex = 0.0;
        }
    }

    this.updateOption(|option| option.set("currentIndex", currentIndex));
}

pub fn getCurrentIndex(this: &ComponentModel) -> f64 {
    this.option().get("currentIndex").to_number()
}

pub fn isIndexMax(this: &ComponentModel) -> bool {
    getCurrentIndex(this) >= this.getData().count() as f64 - 1.0
}

/// @param state true: play, false: stop
pub fn setPlayState(this: &ComponentModel, state: bool) {
    this.updateOption(|option| option.set("autoPlay", state));
}

/// @return true: play, false: stop
pub fn getPlayState(this: &ComponentModel) -> bool {
    this.option().get("autoPlay").truthy()
}

fn _initData(this: &Rc<ComponentModel>) {
    let dataArr = this.option().get("data").clone();
    let axisType = this.option().get("axisType").clone();
    let mut names: Vec<Str> = Vec::new();

    let processedDataArr = if axisType.is("category") {
        let mut processedDataArr = Vec::new();
        for (index, item) in dataArr.as_array().unwrap_or_default().iter().enumerate() {
            let value = convertOptionIdName(getDataItemValue(item)).unwrap_or_default();
            let mut newItem = item.clone();
            match newItem.object_mut() {
                Some(newItem) => newItem.set("value", index),
                None => newItem = index.into(),
            }

            processedDataArr.push(newItem);

            names.push(value);
        }
        processedDataArr.into()
    } else {
        dataArr.or_falsy(Vec::<Value>::new())
    };

    this.inner::<TimelineModelInner>()._names.replace(names.clone());

    let dimType = match axisType.as_str() {
        Some("category") => DimensionType::Ordinal,
        Some("time") => DimensionType::Time,
        _ => DimensionType::Number,
    };

    let dimension = SeriesDimensionDefine { type_: Some(dimType), ..SeriesDimensionDefine::named("value") };
    let data = SeriesData::fromDimensions(vec![dimension], Rc::downgrade(this));

    data.initData(&processedDataArr, names.into_iter().map(Some).collect(), None);
    this.setData(Rc::new(data));
}

/// (It is only called for an axis with categories, or for another model, which does not have any.)
pub fn getCategories(this: &ComponentModel) -> Vec<Value> {
    this.inner::<TimelineModelInner>()._names.borrow().iter().cloned().map(Value::from).collect()
}
