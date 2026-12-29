// Ported from echarts/src/component/visualMap/PiecewiseModel.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{num_to_string, obj, parse_float, str_to_number, to_fixed, Object, Str, Value};
use zrender::core::jsMath;
use zrender::core::platform::log;

use super::visual_map_model as visualMapModel;
use super::visual_map_model::{inner, STATE_LIST};
use crate::model::{ComponentClass, ComponentHooks, ComponentModel, LayoutMode};
use crate::util::number::reformIntervals;
use crate::visual::visualDefault;
use crate::visual::VisualMapping::{findPieceIndex, listVisualTypes, retrieveVisuals, VisualMappingPiece};

/*
 * Order Rule:
 *
 * option.categories / option.pieces / option.text / option.selected:
 *     If !option.inverse,
 *     Order when vertical: ['top', ..., 'bottom'].
 *     Order when horizontal: ['left', ..., 'right'].
 *     If option.inverse, the meaning of
 *     the order should be reversed.
 *
 * this._pieceList:
 *     The order is always [low, ..., high].
 *
 * Mapping from location to low-high:
 *     If !option.inverse
 *     When vertical, top is high.
 *     When horizontal, right is high.
 *     If option.inverse, reverse.
 */

pub struct PiecewiseModelHooks;

impl ComponentHooks for PiecewiseModelHooks {
    fn optionUpdated(&self, this: &Rc<ComponentModel>, newCptOption: Option<&Value>, isInit: bool) {
        visualMapModel::baseOptionUpdated(this, newCptOption, isInit);

        visualMapModel::resetExtent(this);

        let mode = _determineMode(this);
        *inner(this).mode.borrow_mut() = mode.into();

        let mut pieceList: Vec<VisualMappingPiece> = Vec::new();
        match mode {
            "splitNumber" => resetSplitNumber(this, &mut pieceList),
            "categories" => resetCategories(this, &mut pieceList),
            _ => resetPieces(this, &mut pieceList),
        }
        *inner(this).pieceList.borrow_mut() = pieceList;

        _resetSelected(this, newCptOption, isInit);

        let categories = this.get("categories");

        visualMapModel::resetVisual(this, |mappingOption, state| {
            if mode == "categories" {
                mappingOption.mappingMethod = "category".into();
                mappingOption.categories = categories.as_array().map(<[Value]>::to_vec);
            } else {
                mappingOption.dataExtent = visualMapModel::getExtent(this);
                mappingOption.mappingMethod = "piecewise".into();
                mappingOption.pieceList = inner(this)
                    .pieceList
                    .borrow()
                    .iter()
                    .map(|piece| {
                        let mut piece = piece.clone();
                        if state != "inRange" {
                            // FIXME
                            // outOfRange do not support special visual in pieces.
                            piece.visual = Value::Null;
                        }
                        piece
                    })
                    .collect();
            }
        });
    }
}

pub fn register() {
    crate::model::registerClass(ComponentClass {
        type_: "visualMap.piecewise".into(),
        dependencies: &["series"],
        layoutMode: Some(LayoutMode { ignoreSize: [true, true] }),
        defaultOption: include_str!("../../defaults/visualMap.piecewise.json"),
        hooks: || Box::new(PiecewiseModelHooks),
    });
}

pub fn completeVisualOption(this: &Rc<ComponentModel>) {
    // Consider this case:
    // visualMap: {
    //      pieces: [{symbol: 'circle', lt: 0}, {symbol: 'rect', gte: 0}]
    // }
    // where no inRange/outOfRange set but only pieces. So we should make
    // default inRange/outOfRange for this case, otherwise visuals that only
    // appear in `pieces` will not be taken into account in visual encoding.

    let visualTypes = listVisualTypes();
    let isCategory = visualMapModel::isCategory(this);

    this.updateOption(|option| {
        let mut visualTypesInPieces: Vec<&'static str> = Vec::new();

        if let Some(pieces) = option.at("pieces").as_array() {
            for piece in pieces {
                for &visualType in visualTypes {
                    if piece.as_object().is_some_and(|piece| piece.contains_key(visualType))
                        && !visualTypesInPieces.contains(&visualType)
                    {
                        visualTypesInPieces.push(visualType);
                    }
                }
            }
        }

        let has = |obj: &Value, state: &str, visualType: &str| -> bool {
            obj.get(state).as_object().is_some_and(|stateOption| stateOption.contains_key(visualType))
        };

        for visualType in visualTypesInPieces {
            let mut exists = false;
            for state in STATE_LIST {
                exists = exists
                    || option.at(state).as_object().is_some_and(|stateOption| stateOption.contains_key(visualType))
                    || has(option.at("target"), state, visualType);
            }

            if !exists {
                for state in STATE_LIST {
                    if !option.at(state).is_object() {
                        option.set(state, Object::new());
                    }
                    let defa = visualDefault::get(
                        visualType,
                        if state == "inRange" { "active" } else { "inactive" },
                        isCategory,
                    );
                    option.get_mut(state).and_then(Value::object_mut).expect("just ensured").set(visualType, defa);
                }
            }
        }
    });

    visualMapModel::completeVisualOption(this);
}

fn _resetSelected(this: &Rc<ComponentModel>, newCptOption: Option<&Value>, isInit: bool) {
    let inner = inner(this);
    let pieceList = inner.pieceList.borrow();

    // Selected do not merge but all override.
    let selectedOption = if isInit {
        this.get("selected")
    } else {
        newCptOption.map_or(Value::Undefined, |newOption| newOption.get("selected").clone())
    };
    let mut selected: Object = selectedOption.as_object().cloned().unwrap_or_default();

    // Consider 'not specified' means true.
    for piece in pieceList.iter() {
        let key = getSelectedMapKey(this, piece);
        if !selected.contains_key(&key) {
            selected.set(key, true);
        }
    }

    if this.get("selectedMode").is("single") {
        // Ensure there is only one selected.
        let mut hasSel = false;

        for piece in pieceList.iter() {
            let key = getSelectedMapKey(this, piece);
            if selected.at(&key).truthy() {
                if hasSel {
                    selected.set(key, false);
                } else {
                    hasSel = true;
                }
            }
        }
    }
    // thisOption.selectedMode === 'multiple', default: all selected.

    this.updateOption(|option| option.set("selected", selected));
}

pub fn getSelectedMapKey(this: &ComponentModel, piece: &VisualMappingPiece) -> Str {
    if *inner(this).mode.borrow() == "categories" {
        piece.value.to_js_string().into()
    } else {
        // upstream: `piece.index + ''`
        piece.index.map_or_else(|| "undefined".to_string(), |index| index.to_string()).into()
    }
}

pub fn getPieceList(this: &ComponentModel) -> Vec<VisualMappingPiece> {
    inner(this).pieceList.borrow().clone()
}

fn _determineMode(this: &ComponentModel) -> &'static str {
    let pieces = this.get("pieces");
    if pieces.as_array().is_some_and(|pieces| !pieces.is_empty()) {
        "pieces"
    } else if this.get("categories").truthy() {
        "categories"
    } else {
        "splitNumber"
    }
}

pub fn setSelected(this: &Rc<ComponentModel>, selected: &Value) {
    let selected = selected.clone();
    this.updateOption(|option| option.set("selected", selected));
}

pub fn getValueState(this: &ComponentModel, value: &Value) -> &'static str {
    let inner = inner(this);
    let pieceList = inner.pieceList.borrow();
    let index = findPieceIndex(value, &pieceList, false);

    match index {
        Some(index) => {
            if this.get("selected").get(&getSelectedMapKey(this, &pieceList[index])).truthy() {
                "inRange"
            } else {
                "outOfRange"
            }
        }
        None => "outOfRange",
    }
}

/// @param pieceIndex piece index in `getPieceList`
/// @return `[{seriesId, dataIndex: number[]}]`
pub fn findTargetDataIndices(this: &ComponentModel, pieceIndex: usize) -> Vec<Value> {
    let mut result: Vec<Value> = Vec::new();
    let inner = inner(this);
    let pieceList = inner.pieceList.borrow();

    visualMapModel::eachTargetSeries(this, |seriesModel| {
        let mut dataIndices: Vec<Value> = Vec::new();
        let data = seriesModel.getData();

        if let Some(dimIndex) = visualMapModel::getDataDimensionIndex(this, &data) {
            data.each(&[dimIndex], |values, dataIndex| {
                let value: Value = values.first().copied().unwrap_or(f64::NAN).into();
                // Should always base on model pieceList, because it is order sensitive.
                let pIdx = findPieceIndex(&value, &pieceList, false);
                if pIdx == Some(pieceIndex) {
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

/// @param piece piece.value or piece.interval is required.
/// @return Can be Infinity or -Infinity
#[allow(clippy::if_same_then_else)] // keeps the upstream branches
pub fn getRepresentValue(this: &ComponentModel, piece: &VisualMappingPiece) -> Value {
    if visualMapModel::isCategory(this) {
        piece.value.clone()
    } else if !piece.value.is_nullish() {
        piece.value.clone()
    } else {
        // upstream: `piece.interval || []`
        let pieceInterval = piece.interval.unwrap_or([f64::NAN, f64::NAN]);
        if pieceInterval[0] == f64::NEG_INFINITY && pieceInterval[1] == f64::INFINITY {
            0.0.into()
        } else {
            ((pieceInterval[0] + pieceInterval[1]) / 2.0).into()
        }
    }
}

pub fn getVisualMeta(this: &ComponentModel, getColorVisual: &dyn Fn(f64, &str) -> Value) -> Value {
    // Do not support category. (category axis is ordinal, numerical)
    if visualMapModel::isCategory(this) {
        return Value::Undefined;
    }

    let mut stops: Vec<Value> = Vec::new();
    let mut outerColors: [Value; 2] = ["".into(), "".into()];

    let setStop = |stops: &mut Vec<Value>, outerColors: &mut [Value; 2], interval: [f64; 2], valueState: Option<&str>| {
        let representValue = getRepresentValue(
            this,
            &VisualMappingPiece { interval: Some(interval), ..Default::default() },
        )
        .to_number(); // Not category
        let valueState = valueState.unwrap_or_else(|| getValueState(this, &representValue.into()));
        let color = getColorVisual(representValue, valueState);
        if interval[0] == f64::NEG_INFINITY {
            outerColors[0] = color;
        } else if interval[1] == f64::INFINITY {
            outerColors[1] = color;
        } else {
            stops.push(obj! { value: interval[0], color: color.clone() }.into());
            stops.push(obj! { value: interval[1], color: color }.into());
        }
    };

    // Suplement
    let mut pieceList: Vec<[f64; 2]> = inner(this).pieceList.borrow().iter().filter_map(|piece| piece.interval).collect();
    if pieceList.is_empty() {
        pieceList.push([f64::NEG_INFINITY, f64::INFINITY]);
    } else {
        let edge = pieceList[0][0];
        if edge != f64::NEG_INFINITY {
            pieceList.insert(0, [f64::NEG_INFINITY, edge]);
        }
        let edge = pieceList[pieceList.len() - 1][1];
        if edge != f64::INFINITY {
            pieceList.push([edge, f64::INFINITY]);
        }
    }

    let mut curr = f64::NEG_INFINITY;
    for interval in pieceList {
        // Fulfill gap.
        if interval[0] > curr {
            setStop(&mut stops, &mut outerColors, [curr, interval[0]], Some("outOfRange"));
        }
        setStop(&mut stops, &mut outerColors, interval, None);
        curr = interval[1];
    }

    obj! { stops: stops, outerColors: outerColors.to_vec() }.into()
}

/// upstream: `resetMethods.splitNumber`
fn resetSplitNumber(this: &Rc<ComponentModel>, outPieceList: &mut Vec<VisualMappingPiece>) {
    let mut precision = jsMath::min(this.option().get("precision").to_number(), 20.0);
    let dataExtent = visualMapModel::getExtent(this);
    // upstream: `Math.max(parseInt(splitNumber, 10), 1)`
    let splitNumber = jsMath::max(parse_float(&this.get("splitNumber").to_js_string()).trunc(), 1.0);
    this.updateOption(|option| option.set("splitNumber", splitNumber));

    let mut splitStep = (dataExtent[1] - dataExtent[0]) / splitNumber;
    // Precision auto-adaption
    while str_to_number(&to_fixed(splitStep, precision.max(0.0) as usize)) != splitStep && precision < 5.0 {
        precision += 1.0;
    }
    this.updateOption(|option| option.set("precision", precision));
    splitStep = str_to_number(&to_fixed(splitStep, precision.max(0.0) as usize));

    if this.get("minOpen").truthy() {
        outPieceList.push(VisualMappingPiece {
            interval: Some([f64::NEG_INFINITY, dataExtent[0]]),
            close: [0, 0],
            ..Default::default()
        });
    }

    let mut index = 0.0;
    let mut curr = dataExtent[0];
    while index < splitNumber {
        let max = if index == splitNumber - 1.0 { dataExtent[1] } else { curr + splitStep };

        outPieceList.push(VisualMappingPiece { interval: Some([curr, max]), close: [1, 1], ..Default::default() });

        curr += splitStep;
        index += 1.0;
    }

    if this.get("maxOpen").truthy() {
        outPieceList.push(VisualMappingPiece {
            interval: Some([dataExtent[1], f64::INFINITY]),
            close: [0, 0],
            ..Default::default()
        });
    }

    reformIntervals(outPieceList);

    for (index, piece) in outPieceList.iter_mut().enumerate() {
        piece.index = Some(index);
        let interval = piece.interval.map_or(Value::Undefined, |interval| vec![interval[0], interval[1]].into());
        piece.text = visualMapModel::formatValueText(this, &interval, false, ["<", ">"]);
    }
}

/// upstream: `resetMethods.categories`
fn resetCategories(this: &Rc<ComponentModel>, outPieceList: &mut Vec<VisualMappingPiece>) {
    if let Some(categories) = this.get("categories").as_array() {
        for cate in categories {
            // FIXME category模式也使用pieceList，但在visualMapping中不是使用pieceList。
            // 是否改一致。
            outPieceList.push(VisualMappingPiece {
                text: visualMapModel::formatValueText(this, cate, true, ["<", ">"]),
                value: cate.clone(),
                ..Default::default()
            });
        }
    }

    // See "Order Rule".
    normalizeReverse(this, outPieceList);
}

/// upstream: `resetMethods.pieces`
fn resetPieces(this: &Rc<ComponentModel>, outPieceList: &mut Vec<VisualMappingPiece>) {
    let pieces = this.get("pieces");
    if let Some(pieces) = pieces.as_array() {
        for (index, pieceListItem) in pieces.iter().enumerate() {
            let pieceListItem: Value = if !pieceListItem.is_object() {
                obj! { value: pieceListItem.clone() }.into()
            } else {
                pieceListItem.clone()
            };

            let mut item = VisualMappingPiece { text: "".into(), index: Some(index), ..Default::default() };

            let label = pieceListItem.get("label");
            if !label.is_nullish() {
                item.text = label.to_js_string().into();
            }

            if pieceListItem.as_object().is_some_and(|piece| piece.contains_key("value")) {
                let value = pieceListItem.get("value").clone();
                let valueNum = value.to_number();
                item.value = value;
                item.interval = Some([valueNum, valueNum]);
                item.close = [1, 1];
            } else {
                // `min` `max` is legacy option.
                // `lt` `gt` `lte` `gte` is recommended.
                let mut interval = [f64::NAN, f64::NAN];
                let mut intervalSet = [false, false];
                let mut close = [0, 0];

                let closeList = [1, 0, 1];
                let infinityList = [f64::NEG_INFINITY, f64::INFINITY];

                let mut useMinMax = [false, false];
                for lg in 0..2 {
                    let names = [["gte", "gt", "min"], ["lte", "lt", "max"]][lg];
                    let mut i = 0;
                    while i < 3 && !intervalSet[lg] {
                        let bound = pieceListItem.get(names[i]);
                        if !bound.is_nullish() {
                            interval[lg] = bound.to_number();
                            intervalSet[lg] = true;
                        }
                        close[lg] = closeList[i];
                        useMinMax[lg] = i == 2;
                        i += 1;
                    }
                    if !intervalSet[lg] {
                        interval[lg] = infinityList[lg];
                    }
                }
                if useMinMax[0] && interval[1] == f64::INFINITY {
                    close[0] = 0;
                }
                if useMinMax[1] && interval[0] == f64::NEG_INFINITY {
                    close[1] = 0;
                }

                if interval[0] > interval[1] {
                    // upstream: `__DEV__` console.warn
                    log(&format!(
                        "Piece {index}is illegal: {},{} lower bound should not greater then uppper bound.",
                        num_to_string(interval[0]),
                        num_to_string(interval[1])
                    ));
                }

                if interval[0] == interval[1] && close[0] == 1 && close[1] == 1 {
                    // Consider: [{min: 5, max: 5, visual: {...}}, {min: 0, max: 5}],
                    // we use value to lift the priority when min === max
                    item.value = interval[0].into();
                }

                item.interval = Some(interval);
                item.close = close;
            }

            item.visual = retrieveVisuals(&pieceListItem);

            outPieceList.push(item);
        }
    }

    // See "Order Rule".
    normalizeReverse(this, outPieceList);
    // Only pieces
    reformIntervals(outPieceList);

    for piece in outPieceList.iter_mut() {
        let close = piece.close;
        let edgeSymbols = [["<", "≤"][close[1] as usize], [">", "≥"][close[0] as usize]];
        if piece.text.is_empty() {
            let value = if !piece.value.is_nullish() {
                piece.value.clone()
            } else {
                piece.interval.map_or(Value::Undefined, |interval| vec![interval[0], interval[1]].into())
            };
            piece.text = visualMapModel::formatValueText(this, &value, false, edgeSymbols);
        }
    }
}

fn normalizeReverse(this: &ComponentModel, pieceList: &mut [VisualMappingPiece]) {
    let inverse = this.get("inverse").truthy();
    if if this.get("orient").is("vertical") { !inverse } else { inverse } {
        pieceList.reverse();
    }
}
