// Ported from echarts/src/component/visualMap/VisualMapModel.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{obj, parse_float, to_fixed, Object, Str, Value};

use crate::data::SeriesData;
use crate::model::{ComponentModel, SeriesModel};
use crate::util::model::{queryReferringComponents, QueryReferringOpt};
use crate::util::number::{asc, linearMap};
use crate::visual::visualDefault;
use crate::visual::visualSolution::{createVisualMappings, replaceVisualOption, VisualMappingCollection};
use crate::visual::VisualMapping::{eachVisual, isValidType, mapVisual, VisualMappingOption, VisualMappingPiece};

pub const STATE_LIST: [&str; 2] = ["inRange", "outOfRange"];

pub const REPLACABLE_OPTION_KEYS: [&str; 5] = ["inRange", "outOfRange", "target", "controller", "color"];

/// [lowerBound, upperBound]
pub const DATA_BOUND: [f64; 2] = [f64::NEG_INFINITY, f64::INFINITY];

/// The instance members of upstream's `VisualMapModel` and its subclasses,
/// on `model.inner::<VisualMapInner>()`
#[derive(Default)]
pub struct VisualMapInner {
    /// upstream: `_dataExtent`
    pub dataExtent: Cell<[f64; 2]>,
    pub itemSize: Cell<[f64; 2]>,
    pub targetVisuals: RefCell<VisualMappingCollection>,
    pub controllerVisuals: RefCell<VisualMappingCollection>,
    /// upstream: `PiecewiseModel['_pieceList']`. The order is always [low, ..., high].
    pub pieceList: RefCell<Vec<VisualMappingPiece>>,
    /// upstream: `PiecewiseModel['_mode']`: 'pieces', 'categories' or 'splitNumber'
    pub mode: RefCell<Str>,
    /// upstream `ContinuousModel['_resetRange']` marks the auto-set `option.range` array with
    /// an `auto: 1` property. An array here cannot carry extra properties, so the exact array
    /// instance that was auto-set is remembered instead and compared by pointer.
    pub autoRange: RefCell<Option<Value>>,
}

pub fn inner(this: &ComponentModel) -> Rc<VisualMapInner> {
    this.inner::<VisualMapInner>()
}

/// The shared part of upstream's `optionUpdated`
pub fn baseOptionUpdated(this: &Rc<ComponentModel>, newCptOption: Option<&Value>, isInit: bool) {
    if !isInit {
        if let Some(newOption) = newCptOption {
            this.updateOption(|option| replaceVisualOption(option, newOption, &REPLACABLE_OPTION_KEYS));
        }
    }

    // upstream caches `this.textStyleModel = this.getModel('textStyle')` here;
    // models are cheap handles here, got on demand.

    // upstream calls through the virtual `this.resetItemSize()` / `this.completeVisualOption()`
    if this.subType == "continuous" {
        super::continuous_model::resetItemSize(this);
        super::continuous_model::completeVisualOption(this);
    } else {
        resetItemSize(this);
        super::piecewise_model::completeVisualOption(this);
    }
}

/// upstream: `resetVisual(supplementVisualOption)`
pub fn resetVisual(this: &Rc<ComponentModel>, supplementVisualOption: impl Fn(&mut VisualMappingOption, &str)) {
    let inner = inner(this);
    *inner.controllerVisuals.borrow_mut() =
        createVisualMappings(&this.get("controller"), &STATE_LIST, &supplementVisualOption);
    *inner.targetVisuals.borrow_mut() =
        createVisualMappings(&this.get("target"), &STATE_LIST, &supplementVisualOption);
}

/// Piecewise overrides it with the `itemSymbol` option.
pub fn getItemSymbol(this: &ComponentModel) -> Value {
    if this.subType == "piecewise" {
        this.get("itemSymbol")
    } else {
        Value::Null
    }
}

/// @return An array of series indices.
fn getTargetSeriesIndices(this: &ComponentModel) -> Vec<usize> {
    let ecModel = this.ecModel();
    let seriesTargets = this.get("seriesTargets");
    if let Some(targets) = seriesTargets.as_array() {
        // When seriesTargets is provided, collect all target series indices
        let mut indices = Vec::new();
        for target in targets {
            let seriesIndex = target.get("seriesIndex");
            let seriesId = target.get("seriesId");
            if !seriesIndex.is_nullish() {
                indices.push(seriesIndex.to_number() as usize);
            } else if !seriesId.is_nullish() {
                // Find series by ID
                let mut seriesModel: Option<Rc<SeriesModel>> = None;
                ecModel.eachSeries(|series, _| {
                    if series.id == seriesId.to_js_string().as_str() {
                        seriesModel = Some(series.clone());
                    }
                });
                if let Some(seriesModel) = seriesModel {
                    indices.push(seriesModel.componentIndex);
                }
            }
        }
        return indices;
    }

    let optionSeriesId = this.get("seriesId");
    let mut optionSeriesIndex = this.get("seriesIndex");
    if optionSeriesIndex.is_nullish() && optionSeriesId.is_nullish() {
        optionSeriesIndex = "all".into();
    }

    let seriesModels = queryReferringComponents(
        &ecModel,
        "series",
        optionSeriesIndex,
        optionSeriesId,
        Value::Undefined,
        QueryReferringOpt { useDefault: false, enableAll: true, enableNone: false },
    )
    .models;

    seriesModels.iter().map(|seriesModel| seriesModel.componentIndex).collect()
}

pub fn eachTargetSeries(this: &ComponentModel, mut callback: impl FnMut(&Rc<SeriesModel>)) {
    let ecModel = this.ecModel();
    for seriesIndex in getTargetSeriesIndices(this) {
        if let Some(seriesModel) = ecModel.getSeriesByIndex(seriesIndex) {
            callback(&seriesModel);
        }
    }
}

pub fn isTargetSeries(this: &ComponentModel, seriesModel: &Rc<SeriesModel>) -> bool {
    let mut is = false;
    eachTargetSeries(this, |model| {
        if Rc::ptr_eq(model, seriesModel) {
            is = true;
        }
    });
    is
}

/// [CAVEAT]
///  For `visualMap.type: 'continuous'`, the input `value` can only be an `number[]`.
///  For `visualMap.type: 'piecewise'`, the input `value` can only be an `number | string`.
///  Otherwise a breaking change will be introduced to `visualMap.formatter: function() {}`.
///
/// @param value Real value, or `DATA_BOUND[0]` / `DATA_BOUND[1]`.
/// @param isCategory Only available when value is number.
/// @param edgeSymbols Open-close symbol when value is interval. upstream default: `['<', '>']`.
pub fn formatValueText(this: &ComponentModel, value: &Value, isCategory: bool, edgeSymbols: [&str; 2]) -> Str {
    let precision = this.option().get("precision").to_number();
    let formatter = this.get("formatter");
    let isMinMax = value.is_array();

    let toFixed = |val: &Value| -> String {
        let val = val.to_number();
        if val == DATA_BOUND[0] {
            "min".into()
        } else if val == DATA_BOUND[1] {
            "max".into()
        } else {
            to_fixed(val, precision.min(20.0) as usize)
        }
    };

    let textValue: [String; 2] = if isCategory && isMinMax {
        [value.at(0).to_js_string(), value.at(1).to_js_string()]
    } else if isCategory {
        [value.to_js_string(), String::new()]
    } else if isMinMax {
        [toFixed(value.at(0)), toFixed(value.at(1))]
    } else {
        [toFixed(value), String::new()]
    };

    if let Value::Str(formatter) = &formatter {
        let value2 = if isMinMax { &textValue[1] } else { &textValue[0] };
        return formatter.replacen("{value}", &textValue[0], 1).replacen("{value2}", value2, 1).into();
    } else if let Value::Func(formatter) = &formatter {
        let result = if isMinMax {
            (formatter.0)(&[value.at(0).clone(), value.at(1).clone()])
        } else {
            (formatter.0)(std::slice::from_ref(value))
        };
        return if result.is_nullish() { Str::default() } else { result.to_js_string().into() };
    }

    if isMinMax {
        if value.at(0).to_number() == DATA_BOUND[0] {
            format!("{} {}", edgeSymbols[0], textValue[1]).into()
        } else if value.at(1).to_number() == DATA_BOUND[1] {
            format!("{} {}", edgeSymbols[1], textValue[0]).into()
        } else {
            format!("{} - {}", textValue[0], textValue[1]).into()
        }
    } else if isCategory && value.is_nullish() {
        // (Upstream returns the category itself: there is no text.)
        Str::default()
    } else {
        // Format single value (includes category case).
        textValue[0].clone().into()
    }
}

pub fn resetExtent(this: &ComponentModel) {
    // Can not calculate data extent by data here.
    // Because series and data may be modified in processing stage.
    // So we do not support the feature "auto min/max".

    let mut extent = [this.get("min").to_number(), this.get("max").to_number()];
    asc(&mut extent);
    inner(this).dataExtent.set(extent);
}

/// Series targets with specific dimensions ignore `option.dimension`.
pub fn getDimension(this: &ComponentModel, seriesIndex: usize) -> Value {
    let seriesTargets = this.get("seriesTargets");
    if let Some(targets) = seriesTargets.as_array() {
        let ecModel = this.ecModel();
        let target = targets.iter().find(|target| {
            let targetSeriesIndex = target.get("seriesIndex");
            let targetSeriesId = target.get("seriesId");
            (!targetSeriesIndex.is_nullish() && targetSeriesIndex.to_number() as usize == seriesIndex)
                || (!targetSeriesId.is_nullish()
                    && ecModel
                        .getSeriesByIndex(seriesIndex)
                        .is_some_and(|series| series.id == targetSeriesId.to_js_string().as_str()))
        });
        if let Some(target) = target {
            return target.get("dimension").clone();
        }
    }
    this.get("dimension")
}

/// The index of a dimension that does not exist, -1 in upstream. All its values are NaN.
pub const UNKNOWN_DIMENSION: usize = usize::MAX;

/// @return Concrete dimension. If null/undefined, no dimension used.
pub fn getDataDimensionIndex(this: &ComponentModel, data: &Rc<SeriesData>) -> Option<usize> {
    let seriesIndex = data.hostModel.upgrade().map_or(0, |hostModel| hostModel.seriesIndex());
    let optDim = getDimension(this, seriesIndex);

    if !optDim.is_nullish() {
        return Some(data.getDimensionIndex(&optDim).unwrap_or(UNKNOWN_DIMENSION));
    }

    let dimNames = data.dimensions.clone();
    for dimName in dimNames.iter().rev() {
        if let Some(dimInfo) = data.getDimensionInfo(dimName) {
            if !dimInfo.isCalculationCoord {
                return Some(dimInfo.storeDimIndex);
            }
        }
    }
    None
}

pub fn getExtent(this: &ComponentModel) -> [f64; 2] {
    inner(this).dataExtent.get()
}

pub fn completeVisualOption(this: &Rc<ComponentModel>) {
    let ecModel = this.ecModel();
    let isCategory = self::isCategory(this);
    let inactiveColor = this.get("inactiveColor");
    let itemSymbol = getItemSymbol(this);
    let itemSize = inner(this).itemSize.get();
    let gradientColor = ecModel.get("gradientColor");

    this.updateOption(|option| {
        let base = obj! {
            inRange: option.at("inRange").clone(),
            outOfRange: option.at("outOfRange").clone(),
        };

        if !option.at("target").is_object() {
            option.set("target", Object::new());
        }
        if !option.at("controller").is_object() {
            option.set("controller", Object::new());
        }

        let color = option.at("color").clone();

        let completeSingle = |base: &mut Object| {
            // Compatible with ec2 dataRange.color.
            // The mapping order of dataRange.color is: [high value, ..., low value]
            // whereas inRange.color and outOfRange.color is [low value, ..., high value]
            // Notice: ec2 has no inverse.
            if let Some(colors) = color.as_array() {
                // If there has been inRange: {symbol: ...}, adding color is a mistake.
                // So adding color only when no inRange defined.
                if !base.at("inRange").truthy() {
                    let reversed: Vec<Value> = colors.iter().rev().cloned().collect();
                    base.set("inRange", obj! { color: reversed });
                }
            }

            // Compatible with previous logic, always give a default color, otherwise
            // simple config with no inRange and outOfRange will not work.
            // If user do not want the default color, set inRange: {color: null}.
            if !base.at("inRange").truthy() {
                base.set("inRange", obj! { color: gradientColor.clone() });
            }
        };

        let completeInactive = |base: &mut Object, stateExist: &str, stateAbsent: &str| {
            let optExist = base.at(stateExist).clone();
            if !optExist.truthy() || base.at(stateAbsent).truthy() {
                return;
            }
            let mut optAbsent = Object::new();
            if let Some(optExist) = optExist.as_object() {
                for (visualType, _) in optExist.iter() {
                    if !isValidType(visualType) {
                        continue;
                    }
                    let defa = visualDefault::get(visualType, "inactive", isCategory);
                    if !defa.is_nullish() {
                        optAbsent.set(visualType.clone(), defa);

                        // Compatibable with ec2:
                        // Only inactive color to rgba(0,0,0,0) can not
                        // make label transparent, so use opacity also.
                        if *visualType == "color"
                            && !optAbsent.contains_key("opacity")
                            && !optAbsent.contains_key("colorAlpha")
                        {
                            optAbsent.set("opacity", vec![0.0, 0.0]);
                        }
                    }
                }
            }
            base.set(Str::new(stateAbsent), optAbsent);
        };

        let completeController = |controller: &mut Object| {
            let symbolExists =
                controller.at("inRange").get("symbol").or_falsy_ref(controller.at("outOfRange").get("symbol")).clone();
            let symbolSizeExists = controller
                .at("inRange")
                .get("symbolSize")
                .or_falsy_ref(controller.at("outOfRange").get("symbolSize"))
                .clone();
            let defaultSymbol = itemSymbol.clone().or_falsy("roundRect");

            for state in STATE_LIST {
                // Set inactive color for controller if no other color
                // attr (like colorAlpha) specified.
                if !controller.at(state).is_object() {
                    let color: Value = if isCategory {
                        inactiveColor.clone()
                    } else {
                        vec![inactiveColor.clone()].into()
                    };
                    controller.set(state, obj! { color: color });
                }
                let visuals = controller.get_mut(state).and_then(Value::object_mut).expect("just ensured");

                // Consistent symbol and symbolSize if not specified.
                if visuals.at("symbol").is_nullish() {
                    let symbol: Value = if symbolExists.truthy() {
                        symbolExists.clone()
                    } else if isCategory {
                        defaultSymbol.clone()
                    } else {
                        vec![defaultSymbol.clone()].into()
                    };
                    visuals.set("symbol", symbol);
                }
                if visuals.at("symbolSize").is_nullish() {
                    let symbolSize: Value = if symbolSizeExists.truthy() {
                        symbolSizeExists.clone()
                    } else if isCategory {
                        itemSize[0].into()
                    } else {
                        vec![itemSize[0], itemSize[0]].into()
                    };
                    visuals.set("symbolSize", symbolSize);
                }

                // Filter none
                let symbol = mapVisual(visuals.at("symbol"), |symbol| {
                    if symbol.is("none") {
                        defaultSymbol.clone()
                    } else {
                        symbol.clone()
                    }
                });
                visuals.set("symbol", symbol);

                // Normalize symbolSize
                let symbolSize = visuals.at("symbolSize").clone();
                if !symbolSize.is_nullish() {
                    let mut max = f64::NEG_INFINITY;
                    // symbolSize can be object when categories defined.
                    eachVisual(&symbolSize, |value| {
                        let value = value.to_number();
                        if value > max {
                            max = value;
                        }
                    });
                    let normalized = mapVisual(&symbolSize, |value| {
                        linearMap(value.to_number(), [0.0, max], [0.0, itemSize[0]], true).into()
                    });
                    visuals.set("symbolSize", normalized);
                }
            }
        };

        {
            let target = option.get_mut("target").and_then(Value::object_mut).expect("just ensured");
            target.merge(&base, false); // Do not override
            completeSingle(target);
            completeInactive(target, "inRange", "outOfRange");
            // completeInactive(target, "outOfRange", "inRange");
        }
        {
            let controller = option.get_mut("controller").and_then(Value::object_mut).expect("just ensured");
            controller.merge(&base, false); // Do not override
            completeSingle(controller);
            completeController(controller);
        }
    });
}

pub fn resetItemSize(this: &ComponentModel) {
    let itemSize = [
        parse_float(&this.get("itemWidth").to_js_string()),
        parse_float(&this.get("itemHeight").to_js_string()),
    ];
    inner(this).itemSize.set(itemSize);
}

pub fn isCategory(this: &ComponentModel) -> bool {
    this.get("categories").truthy()
}

// ------------------------------------------------------------------
// The abstract methods, dispatched on the subtype
// ------------------------------------------------------------------

pub fn setSelected(this: &Rc<ComponentModel>, selected: &Value) {
    if this.subType == "continuous" {
        super::continuous_model::setSelected(this, selected);
    } else {
        super::piecewise_model::setSelected(this, selected);
    }
}

/// @return 'inRange' or 'outOfRange'
pub fn getValueState(this: &ComponentModel, value: &Value) -> &'static str {
    if this.subType == "continuous" {
        super::continuous_model::getValueState(this, value.to_number())
    } else {
        super::piecewise_model::getValueState(this, value)
    }
}

/// upstream: `VisualMeta`: `{ stops: {value, color}[], outerColors: [color, color], dimension? }`;
/// `Value::Null` when upstream returns nothing.
///
/// @param getColorVisual params: value, valueState; return: color
pub fn getVisualMeta(this: &ComponentModel, getColorVisual: &dyn Fn(f64, &str) -> Value) -> Value {
    if this.subType == "continuous" {
        super::continuous_model::getVisualMeta(this, getColorVisual)
    } else {
        super::piecewise_model::getVisualMeta(this, getColorVisual)
    }
}
