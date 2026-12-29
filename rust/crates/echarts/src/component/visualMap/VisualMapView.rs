// Ported from echarts/src/component/visualMap/VisualMapView.ts — keep in sync with upstream

use std::cell::RefCell;

use jsvalue::{obj, Object, Value};
use zrender::graphic::shape::RectShape;
use zrender::graphic::Path;
use zrender::El;

use super::visual_map_model as visualMapModel;
use crate::core::Api;
use crate::model::ComponentModel;
use crate::util::format::normalizeCssArray;
use crate::util::layout::{getRefContainer, positionElement, PositionElementOpt};
use crate::visual::VisualMapping::dependsOn;

/// upstream: `VisualMapView['renderBackground']`
pub fn renderBackground(visualMapModel: &ComponentModel, group: &El) {
    let padding = normalizeCssArray(&visualMapModel.get("padding").or_falsy(0.0));
    let padding: Vec<f64> = (0..4).map(|i| padding.at(i).to_number()).collect();
    let rect = group.getBoundingRect();

    let bgRect = Path::new(RectShape {
        x: rect.x - padding[3],
        y: rect.y - padding[0],
        width: rect.width + padding[3] + padding[1],
        height: rect.height + padding[0] + padding[2],
        ..RectShape::default()
    });
    bgRect.z2.set(-1.0); // Lay background rect on the lowest layer.
    bgRect.silent.set(true);
    bgRect.useStyle(obj! {
        fill: visualMapModel.get("backgroundColor"),
        stroke: visualMapModel.get("borderColor"),
        lineWidth: visualMapModel.get("borderWidth"),
    });
    group.add(&bgRect);
}

/// upstream: `VisualMapView['getControllerVisual']`
///
/// @param targetValue can be Infinity or -Infinity
/// @param visualCluster Only can be 'color' 'opacity' 'symbol' 'symbolSize'
/// @param forceState Specify state, instead of using getValueState method.
/// @param convertOpacityToAlpha For color gradient in controller widget.
/// @return Visual value.
pub fn getControllerVisual(
    visualMapModel: &ComponentModel, targetValue: impl Into<Value>, visualCluster: &str, forceState: Option<&str>,
    convertOpacityToAlpha: bool,
) -> Value {
    let targetValue = targetValue.into();
    let visualObj = RefCell::new(Object::new());

    // Default values.
    if visualCluster == "color" {
        let defaultColor = visualMapModel.get("contentColor");
        visualObj.borrow_mut().set("color", defaultColor);
    }

    let state = forceState.unwrap_or_else(|| visualMapModel::getValueState(visualMapModel, &targetValue));
    let mappings =
        visualMapModel::inner(visualMapModel).controllerVisuals.borrow().get(state).cloned().unwrap_or_default();
    let visualTypes = mappings.preparedVisualTypes();

    for mut type_ in visualTypes {
        let mut visualMapping = mappings.get(&type_);
        if convertOpacityToAlpha && type_ == "opacity" {
            type_ = "colorAlpha".into();
            visualMapping = mappings.alphaForOpacity.as_ref();
        }
        if dependsOn(&type_, visualCluster) {
            if let Some(visualMapping) = visualMapping {
                let getter = |key: &str| visualObj.borrow().at(key).clone();
                let mut setter = |key: &str, value: Value| {
                    visualObj.borrow_mut().set(jsvalue::Str::new(key), value);
                };
                visualMapping.applyVisual(&targetValue, &getter, &mut setter);
            }
        }
    }

    let result = visualObj.borrow().at(visualCluster).clone();
    result
}

/// upstream: `VisualMapView['positionGroup']`
pub fn positionGroup(visualMapModel: &ComponentModel, api: &Api, group: &El) {
    let refContainer = getRefContainer(visualMapModel, api);
    let layoutParams = visualMapModel.getBoxLayoutParams();
    let [x, y] = positionElement(group, &layoutParams, &refContainer, &Value::Undefined, PositionElementOpt::default());
    group.setPosition(x, y);
}
