// Ported from echarts/src/model/mixin/dataFormat.ts — keep in sync with upstream

use jsvalue::{obj, Object, Str, Value};

use crate::data::helper::dataProvider::retrieveRawValue;
use crate::data::indexToValue;
use crate::model::ComponentModel;
use crate::util::format::formatTpl;
use crate::util::types::DimensionLoose;

/// The optional arguments of `getFormattedLabel`
#[derive(Default)]
pub struct DataParamsOpt<'a> {
    pub dataType: Option<&'a str>,
    /// Only used in some chart that use formatter in different dimensions, like radar.
    pub labelDimIndex: Option<usize>,
    /// Formatter given outside.
    pub formatter: Value,
    /// upstream: `extendParams.interpolatedValue`
    pub interpolatedValue: Option<Value>,
}

impl ComponentModel {
    /// Get params for formatter
    ///
    /// upstream: `DataFormatMixin['getDataParams']`. A component overrides it with `ComponentHooks`.
    pub fn baseDataParams(&self, dataIndex: usize, dataType: Option<&str>) -> Object {
        let data = self.getDataOf(dataType);
        let rawValue = self.getRawValue(dataIndex, dataType);
        let rawDataIndex = data.getRawIndex(dataIndex);
        let name = data.getName(dataIndex);
        let itemOpt = data.getRawDataItem(dataIndex);
        let style = data.getItemVisual(dataIndex, "style");
        let drawType = data.getItemVisual(dataIndex, "drawType");
        let isSeries = self.isSeries();
        let ifSeries = |value: &Str| if isSeries { value.clone().into() } else { Value::Null };
        let summary = data.getDimensionSummary();

        let mut params = obj! {
            componentType: self.mainType.clone(),
            componentSubType: self.subType.clone(),
            componentIndex: self.componentIndex,
            seriesType: ifSeries(&self.subType),
            seriesIndex: if isSeries { self.componentIndex.into() } else { Value::Undefined },
            seriesId: ifSeries(&self.id),
            seriesName: ifSeries(&self.name()),
            name: name,
            dataIndex: indexToValue(rawDataIndex),
            data: itemOpt,
            dataType: dataType.map(Str::new),
            value: rawValue,
            color: style.get(drawType.as_str().unwrap_or("fill")).clone(),
            borderColor: style.get("stroke").clone(),
            dimensionNames: summary.userOutput.fullDimensions(),
            encode: summary.userOutput.encode.clone()
        };
        // Param name list for mapping `a`, `b`, `c`, `d`, `e`
        params.set("$vars", vec![Value::from("seriesName"), "name".into(), "value".into()]);
        params
    }

    /// Format label
    /// @param status 'normal' by default
    /// @return return null/undefined if no formatter
    pub fn baseFormattedLabel(&self, dataIndex: usize, status: &str, opt: DataParamsOpt) -> Value {
        let data = self.getDataOf(opt.dataType);

        let mut params = self.getDataParams(dataIndex, opt.dataType);

        if let Some(interpolatedValue) = &opt.interpolatedValue {
            params.set("value", interpolatedValue.clone());
        }

        if let Some(labelDimIndex) = opt.labelDimIndex.filter(|_| params.at("value").is_array()) {
            params.set("value", params.at("value").at(labelDimIndex).clone());
        }

        let mut formatter = opt.formatter;
        if !formatter.truthy() {
            let itemModel = data.getItemModel(dataIndex);
            formatter = if status == "normal" {
                itemModel.get(["label", "formatter"])
            } else {
                itemModel.get([status, "label", "formatter"])
            };
        }

        match &formatter {
            Value::Func(formatter) => {
                params.set("status", Str::new(status));
                params.set("dimensionIndex", opt.labelDimIndex);
                (formatter.0)(&[params.into()])
            }
            Value::Str(formatter) => {
                let str = formatTpl(formatter, std::slice::from_ref(&params), false);

                // Support 'aaa{@[3]}bbb{@product}ccc'.
                // Do not support '}' in dim name util have to.
                replaceDimensionLabels(&str, |dimStr| {
                    // Also support: '[]' => 0
                    let dimLoose = match dimStr.strip_prefix('[').and_then(|dim| dim.strip_suffix(']')) {
                        Some(index) => DimensionLoose::Index(jsvalue::str_to_number(index)),
                        None => dimStr.into(),
                    };

                    let mut val = retrieveRawValue(&data, dataIndex, dimLoose.clone());

                    if let Some(interpolated) = opt.interpolatedValue.as_ref().filter(|value| value.is_array()) {
                        if let Some(dimIndex) = data.getDimensionIndex(dimLoose) {
                            val = interpolated.at(dimIndex).clone();
                        }
                    }

                    if val.is_nullish() { String::new() } else { val.to_js_string() }
                })
                .into()
            }
            _ => Value::Undefined,
        }
    }

    /// Get raw value in option
    pub fn getRawValue(&self, idx: usize, dataType: Option<&str>) -> Value {
        self.hooks.getRawValue(self, idx, dataType)
    }

    /// upstream: `DataFormatMixin['getRawValue']`. A series overrides it with `ComponentHooks`.
    pub fn baseRawValue(&self, idx: usize, dataType: Option<&str>) -> Value {
        retrieveRawValue(&self.getDataOf(dataType), idx, DimensionLoose::None)
    }
}

/// What `formatTooltip` returns: a markup fragment, or a string for legacy formatters.
///
/// upstream: `TooltipFormatResult`
pub enum TooltipFormatResult {
    None,
    Text(Str),
    Fragment(crate::component::tooltip::TooltipMarkupFragment),
}

pub struct NormalizedTooltipFormatResult {
    // If `frag` exists, `text` should be ignored.
    pub frag: Option<crate::component::tooltip::TooltipMarkupFragment>,
    // Can be `None`, means no tooltip.
    pub text: Option<Str>,
}

pub fn normalizeTooltipFormatResult(result: TooltipFormatResult) -> NormalizedTooltipFormatResult {
    match result {
        TooltipFormatResult::Fragment(frag) => NormalizedTooltipFormatResult { frag: Some(frag), text: None },
        TooltipFormatResult::Text(text) => NormalizedTooltipFormatResult { frag: None, text: Some(text) },
        TooltipFormatResult::None => NormalizedTooltipFormatResult { frag: None, text: None },
    }
}

/// Replaces `/\{@(.+?)\}/g`.
fn replaceDimensionLabels(str: &str, replace: impl Fn(&str) -> String) -> String {
    let mut result = String::new();
    let mut rest = str;
    while let Some(start) = rest.find("{@") {
        let name = &rest[start + 2..];
        // At least one character
        let first = name.chars().next().map_or(0, char::len_utf8);
        let Some(end) = name[first..].find('}').map(|end| end + first).filter(|end| *end > 0) else {
            break;
        };
        result += &rest[..start];
        result += &replace(&name[..end]);
        rest = &name[end + 1..];
    }
    result + rest
}
