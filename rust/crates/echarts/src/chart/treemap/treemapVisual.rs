// Ported from echarts/src/chart/treemap/treemapVisual.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::tool::color::{modifyAlpha, modifyHSL, HSLValue};

use super::treemapLayout::visualDimension;
use super::treemap_series::{getViewRoot, mapIdToIndex, treemapSeriesState, SERIES_TYPE_TREEMAP};
use crate::core::StageHandler;
use crate::data::TreeNode;
use crate::model::{Model, SeriesModel};
use crate::visual::VisualMapping::{VisualMapping, VisualMappingOption};

const ITEM_STYLE_NORMAL: &str = "itemStyle";

/// The mapping and its `inner(mapping).drColorMappingBy`
type Mapping = (Rc<VisualMapping>, Value);

/// `{color, colorAlpha, colorSaturation}`
type TreemapVisual = Object;

pub fn treemapVisual() -> StageHandler {
    StageHandler::series(Some(SERIES_TYPE_TREEMAP), |seriesModel, _, _, _| {
        let tree = seriesModel.getData().tree().expect("the data of a treemap series hosts a tree");
        let root = tree.root();

        if root.isRemoved() {
            return;
        }

        travelTree(
            &root, // Visual should calculate from tree root but not view root.
            &TreemapVisual::new(),
            &getViewRoot(seriesModel).getAncestors(false),
            seriesModel,
        );
    })
}

fn travelTree(
    node: &Rc<TreeNode>, designatedVisual: &TreemapVisual, viewRootAncestors: &[Rc<TreeNode>],
    seriesModel: &Rc<SeriesModel>,
) {
    let nodeLayout = node.getLayout();

    // Optimize
    if !nodeLayout.truthy() || nodeLayout.get("invisible").truthy() || !nodeLayout.get("isInView").truthy() {
        return;
    }
    let nodeModel = node.getModel().expect("the node is not removed");
    let data = node.hostTree.upgrade().expect("the host tree exists").data();

    let visuals = buildVisuals(&nodeModel, designatedVisual, seriesModel);

    let setStyle = |key: &'static str, value: Value| {
        data.updateItemVisual(node.dataIndex.get() as usize, "style", |existsStyle| existsStyle.set(key, value));
    };
    // calculate border color
    let nodeItemStyleModel = nodeModel.getModel(ITEM_STYLE_NORMAL);
    let mut borderColor = nodeItemStyleModel.get("borderColor");
    let borderColorSaturation = nodeItemStyleModel.get("borderColorSaturation");
    if !borderColorSaturation.is_nullish() {
        // For performance, do not always execute 'calculateColor'.
        let thisNodeColor = calculateColor(&visuals);
        borderColor = calculateBorderColor(&borderColorSaturation, &thisNodeColor);
    }
    setStyle("stroke", borderColor);

    let viewChildren = node.viewChildren.borrow().clone();
    if viewChildren.is_empty() {
        let thisNodeColor = calculateColor(&visuals);
        // Apply visual to this node.
        setStyle("fill", thisNodeColor);
    } else {
        let mapping = buildVisualMapping(&nodeModel, &nodeLayout, &visuals);

        // Designate visual to children.
        for (index, child) in viewChildren.iter().enumerate() {
            // If higher than viewRoot, only ancestors of viewRoot is needed to visit.
            let depth = child.depth.get();
            if depth >= viewRootAncestors.len() || Rc::ptr_eq(child, &viewRootAncestors[depth]) {
                let childVisual = mapVisual(&nodeModel, &visuals, child, index, mapping.as_ref(), seriesModel);
                travelTree(child, &childVisual, viewRootAncestors, seriesModel);
            }
        }
    }
}

fn buildVisuals(nodeModel: &Model, designatedVisual: &TreemapVisual, seriesModel: &SeriesModel) -> TreemapVisual {
    let mut visuals = designatedVisual.clone();
    let designatedVisualModel = treemapSeriesState(seriesModel)
        .designatedVisualModel
        .borrow()
        .clone()
        .expect("`getInitialData` has created the model");
    let designate = |visualName: &'static str, value: Value| {
        designatedVisualModel.updateOption(|option| {
            if let Some(itemStyle) = option.get_mut(ITEM_STYLE_NORMAL).and_then(Value::object_mut) {
                itemStyle.set(visualName, value);
            }
        });
    };

    for visualName in ["color", "colorAlpha", "colorSaturation"] {
        // Priority: thisNode > thisLevel > parentNodeDesignated > seriesModel
        designate(visualName, designatedVisual.at(visualName).clone());
        // (Not the model of `itemStyle`, which has a copy of the designated option.)
        let val = nodeModel.get([ITEM_STYLE_NORMAL, visualName]);
        designate(visualName, Value::Null);

        if !val.is_nullish() {
            visuals.set(visualName, val);
        }
    }

    visuals
}

fn calculateColor(visuals: &TreemapVisual) -> Value {
    let mut color = getValueVisualDefine(visuals, "color");
    if color.truthy() {
        let colorAlpha = getValueVisualDefine(visuals, "colorAlpha");
        let colorSaturation = getValueVisualDefine(visuals, "colorSaturation");
        if colorSaturation.truthy() {
            color = modifyLightness(&color, &colorSaturation);
        }
        if colorAlpha.truthy() {
            color = color.as_str().and_then(|color| modifyAlpha(color, colorAlpha.to_number())).into();
        }

        return color;
    }
    Value::Undefined
}

/// upstream: `modifyHSL(color, null, null, saturation)`, whose last argument is the lightness
fn modifyLightness(color: &Value, saturation: &Value) -> Value {
    let saturation = match saturation.as_str() {
        Some(saturation) => HSLValue::Str(saturation),
        None => HSLValue::Num(saturation.to_number()),
    };
    color.as_str().and_then(|color| modifyHSL(color, None, None, Some(saturation))).into()
}

fn calculateBorderColor(borderColorSaturation: &Value, thisNodeColor: &Value) -> Value {
    if !thisNodeColor.is_nullish() {
        // Can only be string
        modifyLightness(thisNodeColor, borderColorSaturation)
    } else {
        Value::Null
    }
}

fn getValueVisualDefine(visuals: &TreemapVisual, name: &str) -> Value {
    let value = visuals.at(name);
    if !value.is("none") { value.clone() } else { Value::Undefined }
}

fn buildVisualMapping(nodeModel: &Model, nodeLayout: &Value, visuals: &TreemapVisual) -> Option<Mapping> {
    let rangeVisual = getRangeVisual(nodeModel, "color").or_else(|| {
        let color = visuals.at("color");
        if color.is_nullish() || color.is("none") {
            return None;
        }
        getRangeVisual(nodeModel, "colorAlpha").or_else(|| getRangeVisual(nodeModel, "colorSaturation"))
    });

    let (name, range) = rangeVisual?;

    let visualMin = nodeModel.get("visualMin");
    let visualMax = nodeModel.get("visualMax");
    let dataExtent = nodeLayout.get("dataExtent");
    let mut dataExtent = [dataExtent.at(0).to_number(), dataExtent.at(1).to_number()];
    if !visualMin.is_nullish() && visualMin.to_number() < dataExtent[0] {
        dataExtent[0] = visualMin.to_number();
    }
    if !visualMax.is_nullish() && visualMax.to_number() > dataExtent[1] {
        dataExtent[1] = visualMax.to_number();
    }

    let colorMappingBy = nodeModel.get("colorMappingBy");
    // categories is ordinal, so do not set opt.categories.
    let isCategory = name == "color" && (colorMappingBy.is("index") || colorMappingBy.is("id"));
    let mapping = VisualMapping::new(VisualMappingOption {
        type_: name.into(),
        dataExtent,
        visual: range,
        mappingMethod: if isCategory { "category" } else { "linear" }.into(),
        loop_: isCategory,
        ..Default::default()
    });
    Some((mapping, colorMappingBy))
}

// Notice: If we don't have the attribute 'colorRange', but only use
// attribute 'color' to represent both concepts of 'colorRange' and 'color',
// (It means 'colorRange' when 'color' is Array, means 'color' when not array),
// this problem will be encountered:
// If a level-1 node doesn't have children, and its siblings have children,
// and colorRange is set on level-1, then the node cannot be colored.
// So we separate 'colorRange' and 'color' to different attributes.
fn getRangeVisual(nodeModel: &Model, name: &'static str) -> Option<(&'static str, Value)> {
    // 'colorRange', 'colorARange', 'colorSRange'.
    // If not exists on this node, fetch from levels and series.
    let range = nodeModel.get(name);
    range.as_array().is_some_and(|range| !range.is_empty()).then_some((name, range))
}

fn mapVisual(
    nodeModel: &Model, visuals: &TreemapVisual, child: &Rc<TreeNode>, index: usize, mapping: Option<&Mapping>,
    seriesModel: &SeriesModel,
) -> TreemapVisual {
    let mut childVisuals = obj! {};
    childVisuals.extend(visuals);

    if let Some((mapping, drColorMappingBy)) = mapping {
        // Only support color, colorAlpha, colorSaturation.
        let mappingType: Str = mapping.type_.clone();
        let colorMappingBy = if mappingType == "color" { drColorMappingBy } else { jsvalue::undefined() };
        let value = if colorMappingBy.is("index") {
            index as f64
        } else if colorMappingBy.is("id") {
            mapIdToIndex(seriesModel, child.getId()) as f64
        } else {
            child.getValue(visualDimension(&nodeModel.get("visualDimension")))
        };

        childVisuals.set(mappingType, mapping.mapValueToVisual(&value.into()));
    }

    childVisuals
}
