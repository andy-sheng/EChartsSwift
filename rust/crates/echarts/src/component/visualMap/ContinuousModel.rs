// Ported from echarts/src/component/visualMap/ContinuousModel.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::jsMath;

use super::visual_map_model as visualMapModel;
use super::visual_map_model::{inner, STATE_LIST};
use crate::model::{ComponentClass, ComponentHooks, ComponentModel, LayoutMode};
use crate::util::number::asc;

// Constant
const DEFAULT_BAR_BOUND: [f64; 2] = [20.0, 140.0];

pub struct ContinuousModelHooks;

impl ComponentHooks for ContinuousModelHooks {
    fn optionUpdated(&self, this: &Rc<ComponentModel>, newCptOption: Option<&Value>, isInit: bool) {
        visualMapModel::baseOptionUpdated(this, newCptOption, isInit);

        visualMapModel::resetExtent(this);

        visualMapModel::resetVisual(this, |mappingOption, _state| {
            mappingOption.mappingMethod = "linear".into();
            mappingOption.dataExtent = visualMapModel::getExtent(this);
        });

        _resetRange(this);
    }
}

pub fn register() {
    crate::model::registerClass(ComponentClass {
        type_: "visualMap.continuous".into(),
        dependencies: &["series"],
        layoutMode: Some(LayoutMode { ignoreSize: [true, true] }),
        defaultOption: include_str!("../../defaults/visualMap.continuous.json"),
        hooks: || Box::new(ContinuousModelHooks),
    });
}

pub fn resetItemSize(this: &ComponentModel) {
    visualMapModel::resetItemSize(this);

    let mut itemSize = inner(this).itemSize.get();

    if itemSize[0].is_nan() {
        itemSize[0] = DEFAULT_BAR_BOUND[0];
    }
    if itemSize[1].is_nan() {
        itemSize[1] = DEFAULT_BAR_BOUND[1];
    }
    inner(this).itemSize.set(itemSize);
}

fn _resetRange(this: &Rc<ComponentModel>) {
    let dataExtent = visualMapModel::getExtent(this);
    let range = this.get("range");
    let inner = inner(this);

    // upstream: `!range || (range as RangeWithAuto).auto`; the auto mark is the
    // remembered array instance, see `VisualMapInner::autoRange`.
    let isAuto = !range.truthy()
        || match (&range, &*inner.autoRange.borrow()) {
            (Value::Array(range), Some(Value::Array(auto))) => Rc::ptr_eq(range, auto),
            _ => false,
        };

    if isAuto {
        // `range` should always be array (so we don't use other
        // value like 'auto') for user-friend. (consider getOption).
        let newRange = Value::from(vec![dataExtent[0], dataExtent[1]]);
        *inner.autoRange.borrow_mut() = Some(newRange.clone());
        this.updateOption(|option| option.set("range", newRange));
    } else if range.is_array() {
        let mut range = [range.at(0).to_number(), range.at(1).to_number()];
        if range[0] > range[1] {
            range.reverse();
        }
        range[0] = jsMath::max(range[0], dataExtent[0]);
        range[1] = jsMath::min(range[1], dataExtent[1]);
        this.updateOption(|option| option.set("range", vec![range[0], range[1]]));
    }
}

pub fn completeVisualOption(this: &Rc<ComponentModel>) {
    visualMapModel::completeVisualOption(this);

    this.updateOption(|option| {
        for state in STATE_LIST {
            let symbolSize = option.at("controller").get(state).get("symbolSize").clone();
            if symbolSize.truthy() && symbolSize.at(0).to_number() != symbolSize.at(1).to_number() {
                let newSize = vec![symbolSize.at(1).to_number() / 3.0, symbolSize.at(1).to_number()]; // For good looking.
                if let Some(visuals) =
                    option.get_mut("controller").and_then(Value::object_mut).and_then(|c| c.get_mut(state)).and_then(Value::object_mut)
                {
                    visuals.set("symbolSize", newSize);
                }
            }
        }
    });
}

pub fn setSelected(this: &Rc<ComponentModel>, selected: &Value) {
    this.updateOption(|option| option.set("range", selected.clone()));
    _resetRange(this);
}

pub fn getSelected(this: &ComponentModel) -> [f64; 2] {
    let dataExtent = visualMapModel::getExtent(this);

    let range = this.get("range");
    let mut dataInterval = [range.at(0).to_number(), range.at(1).to_number()];
    asc(&mut dataInterval);

    // Clamp
    if dataInterval[0] > dataExtent[1] {
        dataInterval[0] = dataExtent[1];
    }
    if dataInterval[1] > dataExtent[1] {
        dataInterval[1] = dataExtent[1];
    }
    if dataInterval[0] < dataExtent[0] {
        dataInterval[0] = dataExtent[0];
    }
    if dataInterval[1] < dataExtent[0] {
        dataInterval[1] = dataExtent[0];
    }

    dataInterval
}

pub fn getValueState(this: &ComponentModel, value: f64) -> &'static str {
    let range = this.get("range");
    let range = [range.at(0).to_number(), range.at(1).to_number()];
    let dataExtent = visualMapModel::getExtent(this);
    let unboundedRange = {
        let option = this.get("unboundedRange");
        if option.is_nullish() {
            true
        } else {
            option.truthy()
        }
    };

    if ((unboundedRange && range[0] <= dataExtent[0]) || range[0] <= value)
        && ((unboundedRange && range[1] >= dataExtent[1]) || value <= range[1])
    {
        "inRange"
    } else {
        "outOfRange"
    }
}

/// @return `[{seriesId, dataIndex: number[]}]`
pub fn findTargetDataIndices(this: &ComponentModel, range: [f64; 2]) -> Vec<Value> {
    let mut result: Vec<Value> = Vec::new();

    visualMapModel::eachTargetSeries(this, |seriesModel| {
        let mut dataIndices: Vec<Value> = Vec::new();
        let data = seriesModel.getData();

        if let Some(dimIndex) = visualMapModel::getDataDimensionIndex(this, &data) {
            data.each(&[dimIndex], |values, dataIndex| {
                let value = values.first().copied().unwrap_or(f64::NAN);
                if range[0] <= value && value <= range[1] {
                    dataIndices.push((dataIndex as f64).into());
                }
            });
        }

        result.push(Value::from(obj! {
            seriesId: seriesModel.id.clone(),
            dataIndex: dataIndices,
        }));
    });

    result
}

pub fn getVisualMeta(this: &ComponentModel, getColorVisual: &dyn Fn(f64, &str) -> Value) -> Value {
    let range = this.get("range");
    let oVals = getColorStopValues(this, "outOfRange", visualMapModel::getExtent(this));
    let iVals = getColorStopValues(this, "inRange", [range.at(0).to_number(), range.at(1).to_number()]);
    let mut stops: Vec<(f64, Value)> = Vec::new();

    let setStop = |stops: &mut Vec<(f64, Value)>, value: f64, valueState: &str| {
        stops.push((value, getColorVisual(value, valueState)));
    };

    // Format to: outOfRange -- inRange -- outOfRange.
    let mut iIdx = 0;
    let mut oIdx = 0;
    let iLen = iVals.len();
    let oLen = oVals.len();

    while oIdx < oLen && (iVals.is_empty() || oVals[oIdx] <= iVals[0]) {
        // If oVal[oIdx] === iVals[iIdx], oVal[oIdx] should be ignored.
        if iIdx < iLen && oVals[oIdx] < iVals[iIdx] {
            setStop(&mut stops, oVals[oIdx], "outOfRange");
        }
        oIdx += 1;
    }
    let mut first = true;
    while iIdx < iLen {
        // If range is full, value beyond min, max will be clamped.
        // make a singularity
        if first && !stops.is_empty() {
            setStop(&mut stops, iVals[iIdx], "outOfRange");
        }
        setStop(&mut stops, iVals[iIdx], "inRange");
        iIdx += 1;
        first = false;
    }
    let mut first = true;
    while oIdx < oLen {
        if iVals.is_empty() || iVals[iLen - 1] < oVals[oIdx] {
            // make a singularity
            if first {
                if !stops.is_empty() {
                    let value = stops[stops.len() - 1].0;
                    setStop(&mut stops, value, "outOfRange");
                }
                first = false;
            }
            setStop(&mut stops, oVals[oIdx], "outOfRange");
        }
        oIdx += 1;
    }

    let stopsLen = stops.len();

    obj! {
        stops: stops
            .iter()
            .map(|(value, color)| Value::from(obj! { value: *value, color: color.clone() }))
            .collect::<Vec<Value>>(),
        outerColors: vec![
            if stopsLen != 0 { stops[0].1.clone() } else { "transparent".into() },
            if stopsLen != 0 { stops[stopsLen - 1].1.clone() } else { "transparent".into() },
        ],
    }
    .into()
}

fn getColorStopValues(_visualMapModel: &ComponentModel, _valueState: &str, dataExtent: [f64; 2]) -> Vec<f64> {
    if dataExtent[0] == dataExtent[1] {
        return dataExtent.to_vec();
    }

    // When using colorHue mapping, it is not linear color any more.
    // Moreover, canvas gradient seems not to be accurate linear.
    // FIXME
    // Should be arbitrary value 100? or based on pixel size?
    let count = 200;
    let step = (dataExtent[1] - dataExtent[0]) / count as f64;

    let mut value = dataExtent[0];
    let mut stopValues = Vec::new();
    let mut i = 0;
    while i <= count && value < dataExtent[1] {
        stopValues.push(value);
        value += step;
        i += 1;
    }
    stopValues.push(dataExtent[1]);

    stopValues
}
