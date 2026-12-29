// Ported from echarts/src/component/tooltip/seriesFormatTooltip.ts — keep in sync with upstream

use jsvalue::{Str, Value};

use super::tooltipMarkup::{
    retrieveVisualColorForTooltipMarker, TooltipMarkupFragment, TooltipMarkupNameValueBlock, TooltipMarkupSection,
};
use crate::data::helper::dataProvider::retrieveRawValue;
use crate::model::SeriesModel;
use crate::util::model::isNameSpecified;
use crate::util::types::DimensionLoose;

/// upstream: `opt: {series, dataIndex, multipleSeries}`.
/// `multipleSeries` means multiple series displayed in one tooltip,
/// and this method only return the part of one series.
pub fn defaultSeriesFormatTooltip(series: &SeriesModel, dataIndex: usize, multipleSeries: bool) -> TooltipMarkupSection {
    let data = series.getData();
    let tooltipDims = data.mapDimensionsAll("defaultedTooltip");
    let tooltipDimLen = tooltipDims.len();
    let value = series.getRawValue(dataIndex, None);
    let isValueArr = value.as_array().is_some();
    let markerColor = retrieveVisualColorForTooltipMarker(series, dataIndex);

    // Complicated rule for pretty tooltip.
    let inlineValue: Value;
    let inlineValueType: Value;
    let mut subBlocks: Vec<TooltipMarkupFragment> = Vec::new();
    let sortParam: Value;
    if tooltipDimLen > 1 || (isValueArr && tooltipDimLen == 0) {
        let formatArrResult = formatTooltipArrayValue(&value, series, dataIndex, &tooltipDims, &markerColor);
        inlineValue = Value::from(formatArrResult.inlineValues);
        inlineValueType = Value::from(formatArrResult.inlineValueTypes);
        subBlocks = formatArrResult.blocks;
        // Only support tooltip sort by the first inline value. It's enough in most cases.
        sortParam = inlineValue.at(0).clone();
    } else if tooltipDimLen > 0 {
        let dimInfo = data.getDimensionInfo(tooltipDims[0].clone());
        inlineValue = retrieveRawValue(&data, dataIndex, tooltipDims[0].clone());
        sortParam = inlineValue.clone();
        inlineValueType = dimInfo.and_then(|info| info.type_).map(|t| t.as_str()).into();
    } else {
        inlineValue = if isValueArr { value.at(0).clone() } else { value };
        sortParam = inlineValue.clone();
        inlineValueType = Value::Undefined;
    }

    // Do not show generated series name. It might not be readable.
    let seriesNameSpecified = isNameSpecified(&series.name());
    let seriesName = if seriesNameSpecified { series.name() } else { Str::default() };
    let itemName = data.getName(dataIndex);
    let inlineName = if multipleSeries { seriesName.clone() } else { itemName };

    let mut blocks = vec![TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
        markerType: "item".into(),
        markerColor: markerColor.into(),
        // Do not mix display seriesName and itemName in one tooltip,
        // which might confuses users.
        name: inlineName.clone().into(),
        // name dimension might be auto assigned, where the name might
        // be not readable. So we check trim here.
        noName: inlineName.trim().is_empty(),
        value: inlineValue,
        valueType: inlineValueType,
        rawDataIndex: (data.getRawIndex(dataIndex) as f64).into(),
        ..Default::default()
    })];
    blocks.append(&mut subBlocks);

    TooltipMarkupSection {
        header: seriesName.into(),
        // When series name is not specified, do not show a header line with only '-'.
        // This case always happens in tooltip.trigger: 'item'.
        noHeader: multipleSeries || !seriesNameSpecified,
        sortParam,
        blocks,
        ..Default::default()
    }
}

struct FormatArrResult {
    inlineValues: Vec<Value>,
    inlineValueTypes: Vec<Value>,
    blocks: Vec<TooltipMarkupFragment>,
}

fn formatTooltipArrayValue(
    value: &Value,
    series: &SeriesModel,
    dataIndex: usize,
    tooltipDims: &[Str],
    colorStr: &Str,
) -> FormatArrResult {
    // check: category-no-encode-has-axis-data in dataset.html
    let data = series.getData();
    let emptyValue = Vec::new();
    let values = value.as_array().unwrap_or(&emptyValue);
    let isValueMultipleLine = values.iter().enumerate().fold(false, |isValueMultipleLine, (idx, _)| {
        let dimItem = data.getDimensionInfo(idx);
        isValueMultipleLine
            || dimItem.is_some_and(|dimItem| dimItem.tooltip != Some(false) && dimItem.displayName.is_some())
    });

    let mut result =
        FormatArrResult { inlineValues: Vec::new(), inlineValueTypes: Vec::new(), blocks: Vec::new() };

    let mut setEachItem = |val: Value, dim: DimensionLoose| {
        let dimInfo = data.getDimensionInfo(dim);
        // If `dimInfo.tooltip` is not set, show tooltip.
        let Some(dimInfo) = dimInfo else { return };
        if dimInfo.otherDims.at("tooltip").as_bool() == Some(false) {
            return;
        }
        if isValueMultipleLine {
            result.blocks.push(TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
                markerType: "subItem".into(),
                markerColor: colorStr.clone().into(),
                name: dimInfo.displayName.clone().into(),
                value: val,
                valueType: dimInfo.type_.map(|t| t.as_str()).into(),
                ..Default::default()
            }));
        } else {
            result.inlineValues.push(val);
            result.inlineValueTypes.push(dimInfo.type_.map(|t| t.as_str()).into());
        }
    };

    if !tooltipDims.is_empty() {
        for dim in tooltipDims {
            setEachItem(retrieveRawValue(&data, dataIndex, dim.clone()), dim.clone().into());
        }
    } else {
        // By default, all dims is used on tooltip.
        for (idx, val) in values.iter().enumerate() {
            setEachItem(val.clone(), idx.into());
        }
    }

    result
}
