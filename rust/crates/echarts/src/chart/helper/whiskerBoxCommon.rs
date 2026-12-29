// Ported from echarts/src/chart/helper/whiskerBoxCommon.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::core::BoundingRect;

use super::createClipPathFromCoordSys::ShapeClipKind;
use super::createSeriesDataSimply::createSeriesDataSimply;
use crate::coord::Axis;
use crate::data::helper::createDimensions::{CoordDimensionDefinition, DimsDefItem, PrepareSeriesDataSchemaParams};
use crate::data::helper::dimensionHelper::getDimensionTypeByAxis;
use crate::data::helper::sourceHelper::makeSeriesEncodeForAxisCoordSys;
use crate::data::SeriesData;
use crate::model::{ComponentModel, GlobalModel};

/// upstream: `_baseAxisDim` and `_layout` of `WhiskerBoxCommonMixin`
#[derive(Default)]
struct WhiskerBoxCommonMembers {
    _baseAxisDim: RefCell<Str>,
    /// Computed layout.
    _layout: RefCell<Str>,
}

fn _hasEncodeRule(this: &ComponentModel, key: &str) -> bool {
    let encodeRules = this.getEncode();
    encodeRules.is_some_and(|encodeRules| !encodeRules.at(key).is_nullish())
}

/// upstream: `getInitialData` of `WhiskerBoxCommonMixin`
pub fn whiskerBoxGetInitialData(
    this: &Rc<ComponentModel>, ecModel: &GlobalModel, defaultValueDimensions: &[DimsDefItem],
) -> Rc<SeriesData> {
    // When both types of xAxis and yAxis are 'value', layout is
    // needed to be specified by user. Otherwise, layout can be
    // judged by which axis is category.

    let mut ordinalMeta = None;

    let index = |value: &Value| value.as_f64().map(|index| index as usize);
    let xAxisModel = ecModel.getComponent("xAxis", index(&this.get("xAxisIndex")));
    let yAxisModel = ecModel.getComponent("yAxis", index(&this.get("yAxisIndex")));
    let xAxisType = xAxisModel.as_ref().map_or(Value::Undefined, |xAxisModel| xAxisModel.get("type"));
    let yAxisType = yAxisModel.as_ref().map_or(Value::Undefined, |yAxisModel| yAxisModel.get("type"));
    let mut addOrdinal = false;

    // Theoretically, if `encode` and/or `layout` are not specified, they can be derived from
    // the specified one (also according to axis types). However, only the logic for deriving
    // `encode` from `layout` is implemented; the reverse direction is not implemented yet,
    // due to its complexity and low priority.
    let mut layout = this.getShallow("layout");
    // 'category' axis has historically been enforcing `layout` regardless of its presence.
    // This behavior is preserved until it causes problems.
    if xAxisType.is("category") {
        layout = "horizontal".into();
        ordinalMeta = xAxisModel.as_ref().and_then(|xAxisModel| xAxisModel.getOrdinalMeta());
        addOrdinal = !_hasEncodeRule(this, "x");
    } else if yAxisType.is("category") {
        layout = "vertical".into();
        ordinalMeta = yAxisModel.as_ref().and_then(|yAxisModel| yAxisModel.getOrdinalMeta());
        addOrdinal = !_hasEncodeRule(this, "y");
    }
    if !layout.truthy() {
        layout = if yAxisType.is("time") { "vertical" } else { "horizontal" }.into();
        // It is theoretically possible for an axis with type "time" to serve as the "value axis".
        // `layout` can be explicitly specified for that case.
    }
    // Do not assign the computed `layout` to `option.layout`, otherwise the idempotent may be broken.
    let members = this.inner::<WhiskerBoxCommonMembers>();
    *members._layout.borrow_mut() = Str::from(layout.to_js_string());

    let coordDims = ["x", "y"];
    let baseAxisDimIndex = if layout.is("horizontal") { 0 } else { 1 };
    let baseAxisDim = coordDims[baseAxisDimIndex];
    *members._baseAxisDim.borrow_mut() = baseAxisDim.into();
    let otherAxisDim = coordDims[1 - baseAxisDimIndex];
    let axisTypes = [&xAxisType, &yAxisType];
    let baseAxisType = axisTypes[baseAxisDimIndex].to_js_string();
    let otherAxisType = axisTypes[1 - baseAxisDimIndex].to_js_string();
    let data = this.get("data");

    // Clone a new data for next setOption({}) usage.
    // Avoid modifying current data will affect further update.
    if let Some(items) = data.as_array().filter(|_| addOrdinal) {
        let mut newOptionData: Vec<Value> = Vec::new();
        let mut usingData: Vec<Value> = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let prepend = |value: &[Value]| {
                let mut values = vec![Value::from(index as f64)];
                values.extend(value.iter().cloned());
                Value::from(values)
            };
            if let Some(item_) = item.as_array() {
                newOptionData.push(item.clone());
                usingData.push(prepend(item_));
            } else if let Some(value) = item.get("value").as_array() {
                newOptionData.push(item.clone());
                let mut usingItem = item.as_object().cloned().unwrap_or_default();
                usingItem.set("value", prepend(value));
                usingData.push(usingItem.into());
            } else {
                newOptionData.push(item.clone());
                usingData.push(item.clone());
            }
        }
        // Upstream prepends the ordinal to the items of the array that the source shares with the option;
        // here the option values are copy-on-write, so the source is prepared again from the changed data.
        this.updateOption(|option| option.set("data", Value::from(usingData)));
        let sourceManager = this.getSourceManager();
        sourceManager.dirty();
        sourceManager.prepareSource();
        this.updateOption(|option| option.set("data", Value::from(newOptionData)));
    }

    let coordDimensions = vec![
        CoordDimensionDefinition {
            name: baseAxisDim.into(),
            type_: Some(getDimensionTypeByAxis(&baseAxisType)),
            ordinalMeta,
            otherDims: Some(obj! { tooltip: false, itemName: 0.0 }),
            dimsDef: Some(vec![DimsDefItem { name: "base".into(), defaultTooltip: false }]),
        },
        CoordDimensionDefinition {
            name: otherAxisDim.into(),
            type_: Some(getDimensionTypeByAxis(&otherAxisType)),
            dimsDef: Some(defaultValueDimensions.to_vec()),
            ..CoordDimensionDefinition::default()
        },
    ];

    createSeriesDataSimply(
        this,
        PrepareSeriesDataSchemaParams {
            coordDimensions: coordDimensions.clone(),
            dimensionsCount: Some(defaultValueDimensions.len() + 1),
            encodeDefaulter: Some(&|source, _| makeSeriesEncodeForAxisCoordSys(&coordDimensions, this, source)),
            ..PrepareSeriesDataSchemaParams::default()
        },
    )
}

/// If horizontal, base axis is x, otherwise y.
///
/// upstream: `getBaseAxis` of `WhiskerBoxCommonMixin`
pub fn whiskerBoxGetBaseAxis(this: &ComponentModel) -> Option<Rc<Axis>> {
    let dim = this.inner::<WhiskerBoxCommonMembers>()._baseAxisDim.borrow().clone();
    let index = this.get(format!("{dim}AxisIndex").as_str()).as_f64().map(|index| index as usize);
    this.ecModel().getComponent(&format!("{dim}Axis"), index)?.axis()
}

pub fn getWhiskerBoxesLayout(this: &ComponentModel) -> Str {
    this.inner::<WhiskerBoxCommonMembers>()._layout.borrow().clone()
}

/// PENDING: We do not use zr Element clipPath due to performance consideration,
/// although it may be further optimized.
pub fn resolveNormalBoxClipping(clipArea: &BoundingRect, ends: &[[f64; 2]]) -> ShapeClipKind {
    let count = ends.len();
    let mut containCount = 0;
    for end in ends {
        // clip if any points is out of the area, otherwise the shape may partially
        // out of the coord sys area and overlap with axis labels.
        if clipArea.contain(end[0], end[1]) {
            containCount += 1;
        }
    }
    if containCount == 0 {
        ShapeClipKind::FULLY_CLIPPED
    } else if containCount < count {
        ShapeClipKind::PARTIALLY_CLIPPED
    } else {
        ShapeClipKind::NOT_CLIPPED
    }
}
