// Ported from echarts/src/data/helper/dimensionHelper.ts — keep in sync with upstream

use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use super::SeriesDataSchema;
use crate::data::SeriesData;
use crate::util::types::{DimensionType, VISUAL_DIMENSIONS};

/// index: coordDimIndex, value: dataDimName. An item can be missing.
pub type DimensionSummaryEncode = HashMap<Str, Vec<Option<Str>>>;

#[derive(Default)]
pub struct DimensionSummary {
    pub encode: DimensionSummaryEncode,
    pub defaultedLabel: Vec<Str>,
    pub defaultedTooltip: Vec<Str>,
    // Those details that can be expose to users are put int `userOutput`.
    pub userOutput: DimensionUserOuput,
    // All of the data dim names that mapped by coordDim.
    pub dataDimsOnCoord: Vec<Str>,
    /// `None` is a hole, of `encode: {value: ['no such dimension', 0]}`. An item never has a value for it.
    pub dataDimIndicesOnCoord: Vec<Option<usize>>,
    pub encodeFirstDimNotExtra: HashMap<Str, Str>,
}

#[derive(Default)]
pub struct DimensionUserOuput {
    /// index: coordDimIndex, value: dataDimIndex
    pub encode: Value,
    _cachedDimNames: OnceCell<Value>,
    _schema: Option<Rc<SeriesDataSchema>>,
}

impl DimensionUserOuput {
    /// Get all data store dimension names.
    /// Theoretically a series data store is defined both by series and used dataset (if any).
    /// If some dimensions are omitted for performance reason in `this.dimensions`,
    /// the dimension name may not be auto-generated if user does not specify a dimension name.
    /// In this case, the dimension name is `null`/`undefined`.
    pub fn fullDimensions(&self) -> Value {
        // Do not generate full dimension name until fist used.
        self._cachedDimNames
            .get_or_init(|| {
                let names = self._schema.as_ref().map(|schema| schema.makeOutputDimensionNames());
                names.unwrap_or_default().into_iter().map(Value::from).collect::<Vec<_>>().into()
            })
            .clone()
    }
}

pub fn summarizeDimensions(data: &SeriesData, schema: Option<Rc<SeriesDataSchema>>) -> DimensionSummary {
    let mut encode = DimensionSummaryEncode::new();
    let mut notExtraCoordDims: Vec<Str> = Vec::new();
    let mut defaultedLabel: Vec<Str> = Vec::new();
    let mut defaultedTooltip: Vec<Str> = Vec::new();

    let mut userOutputEncode = Object::new();

    for dimName in data.dimensions.iter() {
        let Some(dimItem) = data.getDimensionInfo(dimName) else {
            continue;
        };

        if let Some(coordDim) = &dimItem.coordDim {
            let coordDimIndex = dimItem.coordDimIndex;
            setAt(encode.entry(coordDim.clone()).or_default(), coordDimIndex, Some(dimName.clone()));

            if !dimItem.isExtraCoord {
                if !notExtraCoordDims.contains(coordDim) {
                    notExtraCoordDims.push(coordDim.clone());
                }

                // Use the last coord dim (and label friendly) as default label,
                // because when dataset is used, it is hard to guess which dimension
                // can be value dimension. If both show x, y on label is not look good,
                // and conventionally y axis is focused more.
                if mayLabelDimType(dimItem.type_) {
                    defaultedLabel = vec![dimName.clone()];
                }

                // User output encode do not contain generated coords.
                // And it only has index. User can use index to retrieve value from the raw item array.
                if !userOutputEncode.contains_key(coordDim) {
                    userOutputEncode.set(coordDim.clone(), Vec::<Value>::new());
                }
                if let Some(indices) = userOutputEncode.get_mut(coordDim).and_then(Value::array_mut) {
                    setAt(indices, coordDimIndex, data.getDimensionIndex(dimName).into());
                }
            }
            if dimItem.defaultTooltip {
                defaultedTooltip.push(dimName.clone());
            }
        }

        for otherDim in VISUAL_DIMENSIONS {
            let encodeArr = encode.entry(otherDim.into()).or_default();
            if let Some(dimIndex) = dimItem.otherDims.at(otherDim).as_f64() {
                setAt(encodeArr, dimIndex as usize, dimItem.name.clone());
            }
        }
    }

    let mut dataDimsOnCoord: Vec<Str> = Vec::new();
    let mut dataDimIndicesOnCoord = Vec::new();
    let mut encodeFirstDimNotExtra = HashMap::new();

    for coordDim in notExtraCoordDims {
        let dimArr = &encode[&coordDim];
        if let Some(Some(first)) = dimArr.first() {
            encodeFirstDimNotExtra.insert(coordDim, first.clone());
        }
        // Not necessary to remove duplicate, because a data
        // dim canot on more than one coordDim.
        dataDimsOnCoord.extend(dimArr.iter().flatten().cloned());
        let index = |dimName: &Option<Str>| Some(data.getDimensionInfo(dimName.clone())?.storeDimIndex);
        dataDimIndicesOnCoord.extend(dimArr.iter().map(index));
    }

    let encodeLabel: Vec<Str> = names(&encode, "label");
    // FIXME `encode.label` is not recommended, because formatter cannot be set
    // in this way. Use label.formatter instead. Maybe remove this approach someday.
    if !encodeLabel.is_empty() {
        defaultedLabel = encodeLabel;
    }

    let encodeTooltip = names(&encode, "tooltip");
    if !encodeTooltip.is_empty() {
        defaultedTooltip = encodeTooltip;
    } else if defaultedTooltip.is_empty() {
        defaultedTooltip = defaultedLabel.clone();
    }

    DimensionSummary {
        encode,
        defaultedLabel,
        defaultedTooltip,
        dataDimIndicesOnCoord,
        dataDimsOnCoord,
        encodeFirstDimNotExtra,
        userOutput: DimensionUserOuput {
            encode: userOutputEncode.into(),
            _cachedDimNames: OnceCell::new(),
            _schema: schema,
        },
    }
}

fn names(encode: &DimensionSummaryEncode, dim: &str) -> Vec<Str> {
    encode.get(dim).map(|names| names.iter().flatten().cloned().collect()).unwrap_or_default()
}

/// `list[index] = value` of JavaScript
fn setAt<T: Default>(list: &mut Vec<T>, index: usize, value: T) {
    if list.len() <= index {
        list.resize_with(index + 1, T::default);
    }
    list[index] = value;
}

// FIXME:TS should be type `AxisType`
pub fn getDimensionTypeByAxis(axisType: &str) -> DimensionType {
    match axisType {
        "category" => DimensionType::Ordinal,
        "time" => DimensionType::Time,
        _ => DimensionType::Float,
    }
}

fn mayLabelDimType(dimType: Option<DimensionType>) -> bool {
    // In most cases, ordinal and time do not suitable for label.
    // Ordinal info can be displayed on axis. Time is too long.
    !matches!(dimType, Some(DimensionType::Ordinal | DimensionType::Time))
}
