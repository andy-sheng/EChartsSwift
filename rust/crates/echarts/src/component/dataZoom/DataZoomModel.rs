// Ported from echarts/src/component/dataZoom/DataZoomModel.ts — keep in sync with upstream

// (Upstream `DataZoomModel` is an abstract class; `InsideZoomModel` etc. inherit it. The Rust
// `ComponentModel` is not subclassed, so the mutable members live in `model.inner::<DataZoomModelStore>()`
// and the methods are free functions taking the model; the subclasses' `ComponentHooks` delegate here.)

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use crate::model::{ComponentModel, ComponentQuery, GlobalModel};
use crate::util::model::{MULTIPLE_REFERRING, SINGLE_REFERRING};

use super::helper::{getAxisMainType, getAxisProxyFromModel, DATA_ZOOM_AXIS_DIMENSIONS};
use super::AxisProxy;

pub const DATA_ZOOM_DEPENDENCIES: &[&str] =
    &["xAxis", "yAxis", "radiusAxis", "angleAxis", "singleAxis", "series", "toolbox"];

#[derive(Default)]
pub struct DataZoomAxisInfo {
    pub indexList: Vec<usize>,
    pub indexMap: Vec<bool>,
}

impl DataZoomAxisInfo {
    pub fn add(&mut self, axisCmptIdx: usize) {
        // Remove duplication.
        if !self.indexMap.get(axisCmptIdx).copied().unwrap_or(false) {
            self.indexList.push(axisCmptIdx);
            if self.indexMap.len() <= axisCmptIdx {
                self.indexMap.resize(axisCmptIdx + 1, false);
            }
            self.indexMap[axisCmptIdx] = true;
        }
    }
}

/// Key: `DataZoomAxisDimension`; upstream: `DataZoomTargetAxisInfoMap` (a `HashMap`, which
/// preserves the insertion order).
pub type DataZoomTargetAxisInfoMap = Vec<(Str, DataZoomAxisInfo)>;

/// The mutable members of upstream's `DataZoomModel` class.
pub struct DataZoomModelStore {
    _autoThrottle: Cell<bool>,

    _orient: RefCell<Str>,

    _targetAxisInfoMap: RefCell<DataZoomTargetAxisInfoMap>,

    _noTarget: Cell<bool>,

    /// It is `[rangeModeForMin, rangeModeForMax]`.
    /// The optional values for `rangeMode`:
    /// + `'value'` mode: the axis extent will always be determined by
    ///     `dataZoom.startValue` and `dataZoom.endValue`, despite
    ///     how data like and how `axis.min` and `axis.max` are.
    /// + `'percent'` mode: `100` represents 100% of the `[dMin, dMax]`,
    ///     where `dMin` is `axis.min` if `axis.min` specified, otherwise `data.extent[0]`,
    ///     and `dMax` is `axis.max` if `axis.max` specified, otherwise `data.extent[1]`.
    ///     Axis extent will be determined by the result of the percent of `[dMin, dMax]`.
    ///
    /// For example, when users are using dynamic data (update data periodically via `setOption`),
    /// if in `'value`' mode, the window will be kept in a fixed value range despite how
    /// data are appended, while if in `'percent'` mode, whe window range will be changed alone with
    /// the appended data (suppose `axis.min` and `axis.max` are not specified).
    _rangePropMode: RefCell<[Str; 2]>,

    /// @readonly
    pub settledOption: RefCell<Object>,
}

impl Default for DataZoomModelStore {
    fn default() -> DataZoomModelStore {
        DataZoomModelStore {
            _autoThrottle: Cell::new(true),
            _orient: RefCell::new("".into()),
            _targetAxisInfoMap: RefCell::new(Vec::new()),
            _noTarget: Cell::new(true),
            _rangePropMode: RefCell::new(["percent".into(), "percent".into()]),
            settledOption: RefCell::new(Object::new()),
        }
    }
}

fn store(this: &ComponentModel) -> Rc<DataZoomModelStore> {
    this.inner::<DataZoomModelStore>()
}

pub fn init(this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
    let inputRawOption = retrieveRawOption(&this.option().clone());

    /*
     * Suppose a "main process" start at the point that model prepared (that is,
     * model initialized or merged or method called in `action`).
     * We should keep the `main process` idempotent, that is, given a set of values
     * on `option`, we get the same result.
     *
     * But sometimes, values on `option` will be updated for providing users
     * a "final calculated value" (`dataZoomProcessor` will do that). Those value
     * should not be the base/input of the `main process`.
     *
     * So in that case we should save and keep the input of the `main process`
     * separately, called `settledOption`.
     *
     * For example, consider the case:
     * (Step_1) brush zoom the grid by `toolbox.dataZoom`,
     *     where the original input `option.startValue`, `option.endValue` are earsed by
     *     calculated value.
     * (Step)2) click the legend to hide and show a series,
     *     where the new range is calculated by the earsed `startValue` and `endValue`,
     *     which brings incorrect result.
     */
    store(this).settledOption.replace(inputRawOption.clone());

    // upstream: `this.mergeDefaultAndTheme(option, ecModel)`
    this.hooks.mergeDefaultAndTheme(this, ecModel);

    _doInit(this, &inputRawOption);
}

pub fn mergeOption(this: &Rc<ComponentModel>, newOption: &Value) {
    let inputRawOption = retrieveRawOption(newOption);

    // FIX #2591
    this.model.mergeOption(newOption);
    {
        let store = store(this);
        let mut settledOption = store.settledOption.borrow_mut();
        settledOption.merge(&inputRawOption, true);
    }

    _doInit(this, &inputRawOption);
}

fn _doInit(this: &Rc<ComponentModel>, inputRawOption: &Object) {
    _setDefaultThrottle(this, inputRawOption);

    _updateRangeUse(this, inputRawOption);

    let store = store(this);
    for (index, names) in [["start", "startValue"], ["end", "endValue"]].iter().enumerate() {
        // start/end has higher priority over startValue/endValue if they
        // both set, but we should make chart.setOption({endValue: 1000})
        // effective, rather than chart.setOption({endValue: 1000, end: null}).
        if &*store._rangePropMode.borrow()[index] == "value" {
            this.updateOption(|option| option.set(names[0], Value::Null));
            store.settledOption.borrow_mut().set(names[0], Value::Null);
        }
        // Otherwise do nothing and use the merge result.
    }

    _resetTarget(this);
}

fn _resetTarget(this: &Rc<ComponentModel>) {
    let store = store(this);
    let optionOrient = this.getShallowIgnoreParent("orient", true);
    store._targetAxisInfoMap.replace(Vec::new());

    let hasAxisSpecified = _fillSpecifiedTargetAxis(this);

    let orient: Str;
    if hasAxisSpecified {
        orient = if optionOrient.truthy() {
            optionOrient.to_js_string().into()
        } else {
            _makeAutoOrientByTargetAxis(this)
        };
    } else {
        orient = if optionOrient.truthy() { optionOrient.to_js_string().into() } else { "horizontal".into() };
        _fillAutoTargetAxisByOrient(this, &orient);
    }
    store._orient.replace(orient);

    store._noTarget.set(true);
    for (_, axisInfo) in store._targetAxisInfoMap.borrow().iter() {
        if !axisInfo.indexList.is_empty() {
            store._noTarget.set(false);
        }
    }
}

/// upstream: `targetAxisIndexMap.set(axisDim, axisInfo)`
fn targetAxisInfoMapSet(map: &mut DataZoomTargetAxisInfoMap, axisDim: Str, axisInfo: DataZoomAxisInfo) {
    match map.iter_mut().find(|(dim, _)| *dim == axisDim) {
        Some((_, existing)) => *existing = axisInfo,
        None => map.push((axisDim, axisInfo)),
    }
}

fn _fillSpecifiedTargetAxis(this: &Rc<ComponentModel>) -> bool {
    let store = store(this);
    let mut hasAxisSpecified = false;

    for axisDim in DATA_ZOOM_AXIS_DIMENSIONS {
        let refering = this.getReferringComponents(&getAxisMainType(axisDim), MULTIPLE_REFERRING);
        // When user set axisIndex as a empty array, we think that user specify axisIndex
        // but do not want use auto mode. Because empty array may be encountered when
        // some error occurred.
        if !refering.specified {
            continue;
        }
        hasAxisSpecified = true;
        let mut axisInfo = DataZoomAxisInfo::default();
        for axisModel in &refering.models {
            axisInfo.add(axisModel.componentIndex);
        }
        targetAxisInfoMapSet(&mut store._targetAxisInfoMap.borrow_mut(), axisDim.into(), axisInfo);
    }

    hasAxisSpecified
}

fn _fillAutoTargetAxisByOrient(this: &Rc<ComponentModel>, orient: &str) {
    let store = store(this);
    let ecModel = this.ecModel();
    let mut needAuto = true;

    fn setParallelAxis(
        targetAxisInfoMap: &RefCell<DataZoomTargetAxisInfoMap>,
        needAuto: &mut bool,
        axisModels: &[Rc<ComponentModel>],
        axisDim: &'static str,
    ) {
        // At least use the first parallel axis as the target axis.
        let Some(axisModel) = axisModels.first() else {
            return;
        };

        let mut axisInfo = DataZoomAxisInfo::default();
        axisInfo.add(axisModel.componentIndex);
        *needAuto = false;

        // Find parallel axes in the same grid.
        if axisDim == "x" || axisDim == "y" {
            let gridModel = axisModel.getReferringComponents("grid", SINGLE_REFERRING).models.into_iter().next();
            if let Some(gridModel) = gridModel {
                for axModel in axisModels {
                    if axisModel.componentIndex != axModel.componentIndex
                        && axModel
                            .getReferringComponents("grid", SINGLE_REFERRING)
                            .models
                            .first()
                            .is_some_and(|model| Rc::ptr_eq(&gridModel, model))
                    {
                        axisInfo.add(axModel.componentIndex);
                    }
                }
            }
        }

        targetAxisInfoMapSet(&mut targetAxisInfoMap.borrow_mut(), axisDim.into(), axisInfo);
    }

    // Find axis that parallel to dataZoom as default.
    if needAuto {
        let axisDim = if orient == "vertical" { "y" } else { "x" };
        let axisModels = ecModel.queryComponents(&ComponentQuery {
            mainType: getAxisMainType(axisDim).into(),
            ..ComponentQuery::default()
        });
        setParallelAxis(&store._targetAxisInfoMap, &mut needAuto, &axisModels, axisDim);
    }
    // Find axis that parallel to dataZoom as default.
    if needAuto {
        let axisModels: Vec<Rc<ComponentModel>> = ecModel
            .queryComponents(&ComponentQuery { mainType: "singleAxis".into(), ..ComponentQuery::default() })
            .into_iter()
            .filter(|axisModel| axisModel.getShallowIgnoreParent("orient", true).as_str() == Some(orient))
            .collect();
        setParallelAxis(&store._targetAxisInfoMap, &mut needAuto, &axisModels, "single");
    }

    if needAuto {
        // If no parallel axis, find the first category axis as default. (Also consider polar).
        for axisDim in DATA_ZOOM_AXIS_DIMENSIONS {
            if !needAuto {
                continue;
            }
            let axisModels: Vec<Rc<ComponentModel>> = ecModel
                .queryComponents(&ComponentQuery {
                    mainType: getAxisMainType(axisDim).into(),
                    ..ComponentQuery::default()
                })
                .into_iter()
                .filter(|axisModel| axisModel.getShallowIgnoreParent("type", true).as_str() == Some("category"))
                .collect();
            if let Some(axisModel) = axisModels.first() {
                let mut axisInfo = DataZoomAxisInfo::default();
                axisInfo.add(axisModel.componentIndex);
                targetAxisInfoMapSet(&mut store._targetAxisInfoMap.borrow_mut(), axisDim.into(), axisInfo);
                needAuto = false;
            }
        }
    }
}

fn _makeAutoOrientByTargetAxis(this: &Rc<ComponentModel>) -> Str {
    let mut dim: Option<Str> = None;

    // Find the first axis
    eachTargetAxis(this, |axisDim, _axisIndex| {
        if dim.is_none() {
            dim = Some(axisDim.clone());
        }
    });

    if dim.as_deref() == Some("y") { "vertical".into() } else { "horizontal".into() }
}

fn _setDefaultThrottle(this: &Rc<ComponentModel>, inputRawOption: &Object) {
    let store = store(this);
    // When first time user set throttle, auto throttle ends.
    if inputRawOption.get("throttle").is_some() {
        store._autoThrottle.set(false);
    }
    if store._autoThrottle.get() {
        let ecModel = this.ecModel();
        let throttle = if ecModel.get("animation").truthy() && ecModel.get("animationDurationUpdate").to_number() > 0.0
        {
            100.0
        } else {
            20.0
        };
        this.updateOption(|option| option.set("throttle", throttle));
    }
}

fn _updateRangeUse(this: &Rc<ComponentModel>, inputRawOption: &Object) {
    let store = store(this);
    let mut rangePropMode = store._rangePropMode.borrow_mut();
    let rangeModeInOption = this.get("rangeMode");

    for (index, names) in [["start", "startValue"], ["end", "endValue"]].iter().enumerate() {
        let percentSpecified = !inputRawOption.at(names[0]).is_nullish();
        let valueSpecified = !inputRawOption.at(names[1]).is_nullish();
        if percentSpecified && !valueSpecified {
            rangePropMode[index] = "percent".into();
        } else if !percentSpecified && valueSpecified {
            rangePropMode[index] = "value".into();
        } else if rangeModeInOption.truthy() {
            rangePropMode[index] = rangeModeInOption.at(index).to_js_string().into();
        } else if percentSpecified {
            // percentSpecified && valueSpecified
            rangePropMode[index] = "percent".into();
        }
        // else remain its original setting.
    }
}

pub fn noTarget(this: &ComponentModel) -> bool {
    store(this)._noTarget.get()
}

pub fn getFirstTargetAxisModel(this: &Rc<ComponentModel>) -> Option<Rc<ComponentModel>> {
    let mut firstAxisModel: Option<Rc<ComponentModel>> = None;
    let ecModel = this.ecModel();
    eachTargetAxis(this, |axisDim, axisIndex| {
        if firstAxisModel.is_none() {
            firstAxisModel = ecModel.getComponent(&getAxisMainType(axisDim), Some(axisIndex));
        }
    });

    firstAxisModel
}

/// @param callback param: axisDim, axisIndex
pub fn eachTargetAxis(this: &ComponentModel, mut callback: impl FnMut(&Str, usize)) {
    for (axisDim, axisInfo) in store(this)._targetAxisInfoMap.borrow().iter() {
        for axisIndex in &axisInfo.indexList {
            callback(axisDim, *axisIndex);
        }
    }
}

/// @return If not found, return `None`.
pub fn getAxisProxy(this: &ComponentModel, axisDim: &str, axisIndex: usize) -> Option<Rc<AxisProxy>> {
    // An axis model has no axis if the grid lacks the other one. (Upstream throws then, here the axis is skipped.)
    let axisModel = getAxisModel(this, axisDim, axisIndex).filter(|axisModel| axisModel.axis().is_some());
    getAxisProxyFromModel(axisModel.as_ref())
}

/// @return If not found, return `None`.
pub fn getAxisModel(this: &ComponentModel, axisDim: &str, axisIndex: usize) -> Option<Rc<ComponentModel>> {
    debug_assert!(!axisDim.is_empty());
    let store = store(this);
    let map = store._targetAxisInfoMap.borrow();
    let axisInfo = map.iter().find(|(dim, _)| &**dim == axisDim).map(|(_, axisInfo)| axisInfo);
    if axisInfo.is_some_and(|axisInfo| axisInfo.indexMap.get(axisIndex).copied().unwrap_or(false)) {
        this.ecModel().getComponent(&getAxisMainType(axisDim), Some(axisIndex))
    } else {
        None
    }
}

/// If not specified, set to undefined.
///
/// `opt` is `RangeOption`: `start`, `end`, `startValue`, `endValue`.
pub fn setRawRange(this: &Rc<ComponentModel>, opt: &Object) {
    let store = store(this);
    for names in [["start", "startValue"], ["end", "endValue"]] {
        // Consider the pair <start, startValue>:
        // If one has value and the other one is `null/undefined`, we both set them
        // to `settledOption`. This strategy enables the feature to clear the original
        // value in `settledOption` to `null/undefined`.
        // But if both of them are `null/undefined`, we do not set them to `settledOption`
        // and keep `settledOption` with the original value. This strategy enables users to
        // only set <end or endValue> but not set <start or startValue> when calling
        // `dispatchAction`.
        // The pair <end, endValue> is treated in the same way.
        if !opt.at(names[0]).is_nullish() || !opt.at(names[1]).is_nullish() {
            this.updateOption(|option| {
                option.set(names[0], opt.at(names[0]).clone());
                option.set(names[1], opt.at(names[1]).clone());
            });
            let mut settledOption = store.settledOption.borrow_mut();
            settledOption.set(names[0], opt.at(names[0]).clone());
            settledOption.set(names[1], opt.at(names[1]).clone());
        }
    }

    _updateRangeUse(this, opt);
}

pub fn setCalculatedRange(this: &Rc<ComponentModel>, opt: &Object) {
    this.updateOption(|option| {
        for name in ["start", "startValue", "end", "endValue"] {
            option.set(name, opt.at(name).clone());
        }
    });
}

pub fn getPercentRange(this: &Rc<ComponentModel>) -> Option<[f64; 2]> {
    let axisProxy = findRepresentativeAxisProxy(this, None)?;
    Some(axisProxy.getWindow().percent)
}

/// For example, chart.getModel().getComponent('dataZoom').getValueRange('y', 0);
///
/// @return [startValue, endValue] value can only be '-' or finite number.
pub fn getValueRange(this: &Rc<ComponentModel>, axisDim: Option<&str>, axisIndex: Option<usize>) -> Option<[f64; 2]> {
    if axisDim.is_none() && axisIndex.is_none() {
        let axisProxy = findRepresentativeAxisProxy(this, None)?;
        Some(axisProxy.getWindow().value)
    } else {
        Some(getAxisProxy(this, axisDim?, axisIndex?)?.getWindow().value)
    }
}

/// @param axisModel If axisModel given, find axisProxy
///      corresponding to the axisModel
pub fn findRepresentativeAxisProxy(
    this: &Rc<ComponentModel>,
    axisModel: Option<&Rc<ComponentModel>>,
) -> Option<Rc<AxisProxy>> {
    if axisModel.is_some() {
        return getAxisProxyFromModel(axisModel.filter(|axisModel| axisModel.axis().is_some()));
    }

    // Find the first hosted axisProxy
    let mut firstProxy: Option<Rc<AxisProxy>> = None;
    let store = store(this);
    let map = store._targetAxisInfoMap.borrow();
    for (axisDim, axisInfo) in map.iter() {
        for axisIndex in &axisInfo.indexList {
            if let Some(proxy) = getAxisProxy(this, axisDim, *axisIndex) {
                if proxy.hostedBy(this) {
                    return Some(proxy);
                }
                if firstProxy.is_none() {
                    firstProxy = Some(proxy);
                }
            }
        }
    }

    // If no hosted proxy found, still need to return a proxy.
    // This case always happens in toolbox dataZoom, where axes are all hosted by
    // other dataZooms.
    firstProxy
}

pub fn getRangePropMode(this: &ComponentModel) -> [Str; 2] {
    store(this)._rangePropMode.borrow().clone()
}

pub fn getOrient(this: &ComponentModel) -> Str {
    let orient = store(this)._orient.borrow().clone();
    // Should not be called before initialized.
    debug_assert!(!orient.is_empty());
    orient
}

/// Retrieve those raw params from option, which will be cached separately,
/// because they will be overwritten by normalized/calculated values in the main
/// process.
fn retrieveRawOption(option: &Value) -> Object {
    let mut ret = Object::new();
    if let Some(option) = option.as_object() {
        for name in ["start", "end", "startValue", "endValue", "throttle"] {
            if let Some(value) = option.get(name) {
                ret.set(name, value.clone());
            }
        }
    }
    ret
}
