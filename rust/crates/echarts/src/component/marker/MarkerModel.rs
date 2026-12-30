// Ported from echarts/src/component/marker/{MarkerModel,MarkPointModel,MarkLineModel,MarkAreaModel}.ts — keep in sync with upstream
//! The component of the option (the "master") has no data. It creates a model for each series that has markers, which
//! belongs to the series and has the component as its parent. All of them have these hooks.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::{Object, Value};

use crate::component::tooltip::{TooltipMarkupFragment, TooltipMarkupNameValueBlock, TooltipMarkupSection};
use crate::model::mixin::TooltipFormatResult;
use crate::model::{ComponentHooks, ComponentModel, GlobalModel, SeriesModel};
use crate::util::model::defaultEmphasis;

fn fillLabel(opt: &mut Value) {
    if let Some(opt) = opt.object_mut() {
        defaultEmphasis(opt, "label", &["show"]);
    }
}

/// upstream: `inner` of a series, { [componentType]: MarkerModel }
#[derive(Default)]
struct SeriesInner(RefCell<Vec<Rc<ComponentModel>>>);

impl SeriesInner {
    fn get(&self, componentType: &str) -> Option<Rc<ComponentModel>> {
        self.0.borrow().iter().find(|markerModel| *markerModel.mainType == *componentType).cloned()
    }

    fn remove(&self, componentType: &str) {
        self.0.borrow_mut().retain(|markerModel| *markerModel.mainType != *componentType);
    }
}

/// upstream: the members of `MarkerModel`
#[derive(Default)]
struct MarkerMembers {
    /// If marker model is created by self from series, it is the one that is set.
    __hostSeries: RefCell<Weak<SeriesModel>>,
}

fn hostSeriesOf(this: &ComponentModel) -> Option<Rc<SeriesModel>> {
    this.inner::<MarkerMembers>().__hostSeries.borrow().upgrade()
}

pub struct MarkerModelHooks;

impl ComponentHooks for MarkerModelHooks {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.preventAutoZ.set(true);
        self.mergeDefaultAndTheme(this, ecModel);
        _mergeOption(this, ecModel, true);
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, _newOpt: &Value, ecModel: &Rc<GlobalModel>) {
        // (The new option is not merged in upstream, either.)
        _mergeOption(this, ecModel, false);
    }

    fn isAnimationEnabled(&self, this: &ComponentModel) -> bool {
        this.getShallow("animation").truthy() && hostSeriesOf(this).is_some_and(|hostSeries| hostSeries.isAnimationEnabled())
    }

    fn formatTooltip(
        &self, this: &Rc<ComponentModel>, dataIndex: usize, _multipleSeries: bool, _dataType: Option<&str>,
    ) -> TooltipFormatResult {
        let data = this.getData();
        let value = this.getRawValue(dataIndex, None);
        let itemName = data.getName(dataIndex);

        TooltipFormatResult::Fragment(TooltipMarkupFragment::Section(TooltipMarkupSection {
            header: this.name().into(),
            blocks: vec![TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
                noName: itemName.is_empty(),
                noValue: value.is_nullish(),
                name: itemName.into(),
                value,
                ..Default::default()
            })],
            ..Default::default()
        }))
    }

    fn getDataParams(&self, this: &ComponentModel, dataIndex: usize, dataType: Option<&str>) -> Object {
        let mut params = this.baseDataParams(dataIndex, dataType);
        // A model for a series has the index of the series and no index of its own (the prototype has 0).
        params.set("componentIndex", 0.0);
        params.set("seriesIndex", this.componentIndex);
        if let Some(hostSeries) = hostSeriesOf(this) {
            params.set("seriesId", hostSeries.id.clone());
            params.set("seriesName", hostSeries.name());
            params.set("seriesType", hostSeries.subType.clone());
        }
        params
    }
}

fn _mergeOption(this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, isInit: bool) {
    let componentType = &this.mainType;
    ecModel.eachSeries(|seriesModel, _| {
        // mainType can be markPoint, markLine, markArea
        let markerOpt = seriesModel.getIgnoreParent([&**componentType]);

        let inner = seriesModel.inner::<SeriesInner>();
        if !markerOpt.get("data").truthy() {
            inner.remove(componentType);
            return;
        }
        // (In upstream the marker model shares its option with the series, so `mergeOption` of the series changes both.)
        if let Some(markerModel) = inner.get(componentType) {
            markerModel.setOption(markerOpt);
            return;
        }

        let mut markerOpt = markerOpt;
        if isInit {
            // Default label emphasis `position` and `show`
            fillLabel(&mut markerOpt);
        }
        let data = markerOpt.object_mut().and_then(|markerOpt| markerOpt.get_mut("data")?.array_mut());
        for item in data.into_iter().flatten() {
            // FIXME Overwrite fillLabel method ?
            match item.array_mut() {
                Some(item) => item.iter_mut().take(2).for_each(fillLabel),
                None => fillLabel(item),
            }
        }
        seriesModel.updateOption(|option| option.set(componentType.clone(), markerOpt.clone()));

        // Use the same series index and name
        let markerModel =
            ComponentModel::newWithParent(this.class.clone(), markerOpt, this, seriesModel.seriesIndex(), seriesModel.name());
        markerModel.preventAutoZ.set(true);
        markerModel.inner::<MarkerMembers>().__hostSeries.replace(Rc::downgrade(seriesModel));
        inner.0.borrow_mut().push(markerModel);
    });
}

/// upstream: `MarkerModel.getMarkerModelFromSeries`
///
/// @param componentType markLine, markPoint or markArea
pub fn getMarkerModelFromSeries(seriesModel: &SeriesModel, componentType: &str) -> Option<Rc<ComponentModel>> {
    seriesModel.inner::<SeriesInner>().get(componentType)
}

/// The items of the markers of a series after `transform`.
///
/// `transform` can change an item in place: in upstream `dataTransform` writes into the option, for example the number
/// instead of the `'max'` of a `coord`, and gets that when it is called again.
pub fn mapData(
    markerModel: &ComponentModel, seriesModel: &SeriesModel, mut transform: impl FnMut(&mut Value) -> Value,
) -> Vec<Value> {
    let original = markerModel.get("data");
    let mut items = original.as_array().unwrap_or(&[]).to_vec();
    let result = items.iter_mut().map(&mut transform).collect();

    let isSame = original.as_array().unwrap_or(&[]).iter().zip(&items).all(|(a, b)| a.strict_eq(b) || a == b);
    if !isSame {
        let items = Value::from(items);
        markerModel.updateOption(|option| option.set("data", items));
        let markerOpt = markerModel.option().clone();
        seriesModel.updateOption(|option| option.set(markerModel.mainType.clone(), markerOpt));
    }
    result
}
