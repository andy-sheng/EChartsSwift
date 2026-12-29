// Ported from echarts/src/component/marker/markerHelper.ts — keep in sync with upstream
//! An item is a `MarkerPositionOption`:
//!
//! ```ts
//! // Priority: x/y > coord(xAxis, yAxis) > type
//!
//! // Absolute position, px or percent string
//! x?: number | string
//! y?: number | string
//! relativeTo?: 'container' | 'coordinate'
//!
//! // Coord on any coordinate system
//! coord?: (ScaleDataValue | MarkerStatisticType)[]
//!
//! // On cartesian coordinate system
//! xAxis?: ScaleDataValue
//! yAxis?: ScaleDataValue
//!
//! // On polar coordinate system
//! radiusAxis?: ScaleDataValue
//! angleAxis?: ScaleDataValue
//!
//! // Use statistic method: 'average' | 'min' | 'max' | 'median'
//! type?: MarkerStatisticType
//! // When using statistic method with type.
//! // valueIndex and valueDim can be specify which dim the statistic is used on.
//! valueIndex?: number
//! valueDim?: string
//!
//! // Value to be displayed as label. Totally optional
//! value?: string | number
//! ```

use std::rc::Rc;

use jsvalue::{parse_float, str_to_number, to_fixed, Str, Value};
use zrender::core::jsMath;

use crate::coord::{Axis, CoordinateSystem};
use crate::data::helper::dataStackHelper::isDimensionStacked;
use crate::data::helper::dataValueHelper::parseDataValue;
use crate::data::{DimValueGetter, SeriesData, SeriesDimensionDefine};
use crate::model::SeriesModel;
use crate::util::number as numberUtil;
use crate::util::types::{DimensionLoose, DimensionType};

pub struct MarkerAxisInfo {
    pub valueDataDim: Option<Str>,
    pub valueAxis: Option<Rc<Axis>>,
    pub baseAxis: Option<Rc<Axis>>,
    pub baseDataDim: Option<Str>,
}

/// upstream: `!isNaN(parseFloat(value))`
fn isPixel(value: &Value) -> bool {
    match value {
        Value::Num(value) => !value.is_nan(),
        Value::Str(value) => !parse_float(value).is_nan(),
        _ => false,
    }
}

fn hasXOrY(item: &Value) -> bool {
    isPixel(item.get("x")) || isPixel(item.get("y"))
}

fn hasXAndY(item: &Value) -> bool {
    isPixel(item.get("x")) && isPixel(item.get("y"))
}

/// `+value.toFixed(precision)`
pub fn toFixedNumber(value: f64, precision: f64) -> f64 {
    str_to_number(&to_fixed(value, jsMath::min(precision, 20.0) as usize))
}

/// `data.get(dim, idx)`, which can be a string
pub fn getValue(data: &SeriesData, dim: Option<&Str>, idx: Option<usize>) -> Value {
    match (dim, idx) {
        (Some(dim), Some(idx)) => data.getValues(std::slice::from_ref(dim), idx).swap_remove(0),
        _ => f64::NAN.into(),
    }
}

/// @return coordArr, coordArrValue
fn markerTypeCalculatorWithExtent(
    markerType: &str, data: &SeriesData, axisDim: &str, otherDataDim: Option<&Str>, targetDataDim: Option<&Str>,
    otherCoordIndex: Option<usize>, targetCoordIndex: Option<usize>,
) -> (Vec<Value>, Value) {
    let mut coordArr = vec![Value::Undefined; 2];

    let stackResultDimension = targetDataDim
        .filter(|targetDataDim| isDimensionStacked(data, targetDataDim /* , otherDataDim */))
        .and_then(|_| data.getCalculationInfo().stackResultDimension.clone());
    let calcDataDim = stackResultDimension.as_ref().or(targetDataDim);

    let value = numCalculate(data, calcDataDim, markerType);

    let seriesModel = data.hostModel.upgrade();
    let calcDim = calcDataDim.map_or(DimensionLoose::None, DimensionLoose::from);
    let dataIndex =
        seriesModel.and_then(|seriesModel| seriesModel.indicesOfNearest(axisDim, calcDim, value, None).first().copied());

    let mut set = |index: Option<usize>, value: Value| {
        if let Some(coord) = index.and_then(|index| coordArr.get_mut(index)) {
            *coord = value;
        }
    };
    set(otherCoordIndex, getValue(data, otherDataDim, dataIndex));
    let coordArrValue = getValue(data, targetDataDim, dataIndex);
    // Make it simple, do not visit all stacked value to count precision.
    let precision = numberUtil::getPrecision(coordArrValue.to_number());
    let target = getValue(data, calcDataDim, dataIndex).to_number();
    set(targetCoordIndex, toFixedNumber(target, precision).into());

    (coordArr, coordArrValue)
}

// TODO Specified percent
/// Whether there is a `markerTypeCalculator` for it
pub fn isStatisticType(type_: &Value) -> bool {
    matches!(type_.as_str(), Some("min" | "max" | "average" | "median"))
}

/// Transform markPoint data item to format used in List by do the following
/// 1. Calculate statistic like `max`, `min`, `average`
/// 2. Convert `item.xAxis`, `item.yAxis` to `item.coord` array
///
/// @param item It is changed, except if a copy is changed and returned, as in upstream.
pub fn dataTransform(seriesModel: &SeriesModel, item: &mut Value) -> Value {
    if !item.is_object() {
        return Value::Undefined;
    }

    let data = seriesModel.getData();
    let coordSys = seriesModel.coordinateSystem();
    let dims = coordSys.as_ref().map(|coordSys| coordSys.dimensions());

    // 1. If not specify the position with pixel directly
    // 2. If `coord` is not a data array. Which uses `xAxis`,
    // `yAxis` to specify the coord on each dimension

    let mut cloned = None;
    // parseFloat first because item.x and item.y can be percent string like '20%'
    if let (Some(coordSys), Some(dims)) = (&coordSys, &dims) {
        if !hasXAndY(item) && !item.get("coord").is_array() {
            // Clone the option
            // Transform the properties xAxis, yAxis, radiusAxis, angleAxis, geoCoord to value
            let mut own = item.as_object().cloned().unwrap_or_default();

            let type_ = own.at("type").clone();
            let axisInfo = Some(&type_)
                .filter(|type_| isStatisticType(type_))
                .map(|_| getAxisInfo(item, &data, &**coordSys, seriesModel));
            if let Some(MarkerAxisInfo { valueDataDim, valueAxis: Some(valueAxis), baseAxis: Some(baseAxis), baseDataDim }) =
                axisInfo
            {
                let otherCoordIndex = dims.iter().position(|dim| *dim == baseAxis.dim);
                let targetCoordIndex = dims.iter().position(|dim| *dim == valueAxis.dim);

                let coordInfo = markerTypeCalculatorWithExtent(
                    type_.as_str().unwrap_or(""), &data, &valueAxis.dim, baseDataDim.as_ref(), valueDataDim.as_ref(),
                    otherCoordIndex, targetCoordIndex,
                );
                own.set("coord", coordInfo.0);
                // Force to use the value of calculated value.
                // let item use the value without stack.
                own.set("value", coordInfo.1);
            } else {
                // FIXME Only has one of xAxis and yAxis.
                let coord = vec![
                    own.at("xAxis").clone().or(own.at("radiusAxis").clone()),
                    own.at("yAxis").clone().or(own.at("angleAxis").clone()),
                ];
                own.set("coord", coord);
            }
            cloned = Some(Value::from(own));
        }
    }

    let item = cloned.as_mut().unwrap_or(item);
    let type_ = item.get("type").clone();
    let Some(object) = item.object_mut() else { return Value::Undefined };
    let ofStatistic = |dim: &str, type_: &Value| {
        numCalculate(&data, data.mapDimension(dim).as_ref(), type_.as_str().unwrap_or(""))
    };
    match (&coordSys, &dims) {
        (Some(_), Some(dims)) if !object.at("coord").is_nullish() => {
            // Each coord support max, min, average
            if let Some(coord) = object.get_mut("coord").filter(|coord| {
                // (Not to make a copy of what stays the same)
                coord.as_array().is_some_and(|coord| coord.iter().take(2).any(isStatisticType))
            }) {
                for (coord, dim) in coord.array_mut().into_iter().flatten().zip(dims).take(2) {
                    if isStatisticType(coord) {
                        *coord = ofStatistic(dim, coord).into();
                    }
                }
            }
        }
        // x y is provided
        _ => {
            object.set("coord", Vec::<Value>::new());
            let baseAxis = seriesModel.getBaseAxis().filter(|_| isStatisticType(&type_));
            if let (Some(baseAxis), Some(coordSys)) = (baseAxis, &coordSys) {
                if let Some(otherAxis) = coordSys.getOtherAxis(&baseAxis) {
                    object.set("value", ofStatistic(&otherAxis.dim, &type_));
                }
            }
        }
    }
    item.clone()
}

pub fn getAxisInfo(
    item: &Value, data: &SeriesData, coordSys: &dyn CoordinateSystem, seriesModel: &SeriesModel,
) -> MarkerAxisInfo {
    let dataDim = |axis: &Option<Rc<Axis>>| data.mapDimension(&axis.as_ref()?.dim);

    let (valueIndex, valueDim) = (item.get("valueIndex"), item.get("valueDim"));
    if !valueIndex.is_nullish() || !valueDim.is_nullish() {
        let valueDataDim =
            if !valueIndex.is_nullish() { data.getDimension(valueIndex) } else { valueDim.as_str().map(Str::new) };
        let coordDim = valueDataDim.as_ref().and_then(|dataDim| dataDimToCoordDim(seriesModel, dataDim));
        let valueAxis = coordDim.and_then(|dim| coordSys.getAxis(&dim));
        let baseAxis = valueAxis.as_ref().and_then(|valueAxis| coordSys.getOtherAxis(valueAxis));
        let baseDataDim = dataDim(&baseAxis);
        MarkerAxisInfo { valueDataDim, valueAxis, baseAxis, baseDataDim }
    } else {
        let baseAxis = seriesModel.getBaseAxis();
        let valueAxis = baseAxis.as_ref().and_then(|baseAxis| coordSys.getOtherAxis(baseAxis));
        let baseDataDim = dataDim(&baseAxis);
        let valueDataDim = dataDim(&valueAxis);
        MarkerAxisInfo { valueDataDim, valueAxis, baseAxis, baseDataDim }
    }
}

fn dataDimToCoordDim(seriesModel: &SeriesModel, dataDim: &Str) -> Option<Str> {
    seriesModel.getData().getDimensionInfo(dataDim)?.coordDim.clone()
}

/// Filter data which is out of coordinateSystem range
/// \[dataFilter description]
pub fn dataFilter(coordSys: Option<&dyn CoordinateSystem>, item: &Value) -> bool {
    // Always return true if there is no coordSys
    // Currently only polar and cartesian has containData.
    let coord = item.get("coord").as_array().filter(|_| !hasXOrY(item));
    coordSys.zip(coord).and_then(|(coordSys, coord)| coordSys.containData(coord)).unwrap_or(true)
}

pub fn zoneFilter(coordSys: Option<&dyn CoordinateSystem>, item1: &Value, item2: &Value) -> bool {
    // Always return true if there is no coordSys
    // Currently only polar and cartesian has containData.
    let coord = |item: &Value| item.get("coord").clone();
    let (coord1, coord2) = (coord(item1), coord(item2));
    match (coordSys, coord1.as_array(), coord2.as_array()) {
        (Some(coordSys), Some(coord1), Some(coord2)) if !hasXOrY(item1) && !hasXOrY(item2) => {
            coordSys.containZone(coord1, coord2).unwrap_or(true)
        }
        _ => true,
    }
}

pub fn createMarkerDimValueGetter(inCoordSys: bool, dims: &[SeriesDimensionDefine]) -> DimValueGetter {
    let types: Vec<Option<DimensionType>> = dims.iter().map(|dim| dim.type_).collect();
    Rc::new(move |item, _dimName, _dataIndex, dimIndex| {
        let rawVal = if inCoordSys && dimIndex < 2 {
            // x, y, radius, angle
            item.get("coord").at(dimIndex)
        } else {
            item.get("value")
        };
        Some(parseDataValue(rawVal, types.get(dimIndex).copied().flatten()))
    })
}

pub fn numCalculate(data: &SeriesData, valueDataDim: Option<&Str>, type_: &str) -> f64 {
    let valueDataDim = valueDataDim.map_or(DimensionLoose::None, DimensionLoose::from);
    if type_ == "average" {
        let mut sum = 0.0;
        let mut count = 0.0;
        data.each(&[valueDataDim], |val, _| {
            if !val[0].is_nan() {
                sum += val[0];
                count += 1.0;
            }
        });
        sum / count
    } else if type_ == "median" {
        data.getMedian(valueDataDim)
    } else {
        // max & min
        data.getDataExtent(valueDataDim)[if type_ == "max" { 1 } else { 0 }]
    }
}

/// The dimensions of the data of the markers. upstream: the beginning of `createData` and `createList`
pub fn createCoordDimsInfos(coordSys: Option<&dyn CoordinateSystem>, seriesModel: &SeriesModel) -> Vec<SeriesDimensionDefine> {
    let Some(coordSys) = coordSys else {
        return vec![SeriesDimensionDefine { type_: Some(DimensionType::Float), ..SeriesDimensionDefine::named("value") }];
    };
    let data = seriesModel.getData();
    let define = |coordDim: Str| {
        let info = data.mapDimension(&coordDim).and_then(|dim| data.getDimensionInfo(dim));
        // In map series data don't have lng and lat dimension. Fallback to same with coordSys
        SeriesDimensionDefine {
            name: Some(coordDim),
            // DON'T use ordinalMeta to parse and collect ordinal.
            ordinalMeta: None,
            ..info.map_or_else(SeriesDimensionDefine::default, |info| (*info).clone())
        }
    };
    coordSys.dimensions().into_iter().map(define).collect()
}
