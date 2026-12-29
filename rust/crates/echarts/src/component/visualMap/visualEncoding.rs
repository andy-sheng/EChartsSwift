// Ported from echarts/src/component/visualMap/visualEncoding.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};

use super::visual_map_model as visualMapModel;
use crate::core::StageHandler;
use crate::model::{ComponentModel, SeriesModel};
use crate::visual::helper::getVisualFromData;
use crate::visual::visualSolution;

/// upstream: `visualMapEncodingHandlers`, both with `createOnAllSeries: true`
pub fn visualMapEncodingHandlers() -> [StageHandler; 2] {
    [
        StageHandler::series(None, |seriesModel, ecModel, _api, _payload| {
            ecModel.eachComponent("visualMap", |visualMapModel, _| {
                let pipelineContext = seriesModel.series.pipelineContext.get();
                if !visualMapModel::isTargetSeries(visualMapModel, seriesModel) || pipelineContext.large {
                    return;
                }

                let data = seriesModel.getData();
                let getValueState: Rc<dyn Fn(&Value) -> Str> = {
                    let visualMapModel = visualMapModel.clone();
                    Rc::new(move |value| visualMapModel::getValueState(&visualMapModel, value).into())
                };
                // upstream collects `resetDefines` progress executors; here the
                // returned closure is applied to the whole data at once.
                visualSolution::incrementalApplyVisual(
                    &visualMapModel::STATE_LIST,
                    visualMapModel::inner(visualMapModel).targetVisuals.borrow().clone(),
                    getValueState,
                    visualMapModel::getDataDimensionIndex(visualMapModel, &data),
                )(&data);
            });
        }),
        // Only support color.
        StageHandler::series(None, |seriesModel, ecModel, _api, _payload| {
            let data = seriesModel.getData();
            let mut visualMetaList: Vec<Value> = Vec::new();

            ecModel.eachComponent("visualMap", |visualMapModel, _| {
                if visualMapModel::isTargetSeries(visualMapModel, seriesModel) {
                    let visualMeta = visualMapModel::getVisualMeta(visualMapModel, &|value, valueState| {
                        getColorVisual(seriesModel, visualMapModel, value, valueState)
                    });
                    let mut visualMeta = if visualMeta.truthy() {
                        visualMeta
                    } else {
                        obj! { stops: Vec::<Value>::new(), outerColors: Vec::<Value>::new() }.into()
                    };

                    let dimIdx = visualMapModel::getDataDimensionIndex(visualMapModel, &data);
                    if let Some(dimIdx) = dimIdx {
                        // visualMeta.dimension should be dimension index, but not concrete dimension.
                        visualMeta.object_mut().expect("an object either way").set("dimension", dimIdx);
                        visualMetaList.push(visualMeta);
                    }
                }
            });

            // console.log(JSON.stringify(visualMetaList.map(a => a.stops)));
            seriesModel.getData().setVisual("visualMeta", visualMetaList);
        }),
    ]
}

// FIXME
// performance and export for heatmap?
// value can be Infinity or -Infinity
fn getColorVisual(
    seriesModel: &Rc<SeriesModel>, visualMapModel: &Rc<ComponentModel>, value: f64, valueState: &str,
) -> Value {
    let mappings =
        visualMapModel::inner(visualMapModel).targetVisuals.borrow().get(valueState).cloned().unwrap_or_default();
    let visualTypes = mappings.preparedVisualTypes();
    let resultVisual = RefCell::new(Object::new());
    resultVisual.borrow_mut().set("color", getVisualFromData(&seriesModel.getData(), "color")); // default color.

    let value: Value = value.into();
    for type_ in visualTypes {
        let mapping = if type_ == "opacity" { mappings.alphaForOpacity.as_ref() } else { mappings.get(&type_) };
        if let Some(mapping) = mapping {
            let getVisual = |key: &str| resultVisual.borrow().at(key).clone();
            let mut setVisual = |key: &str, value: Value| {
                resultVisual.borrow_mut().set(Str::new(key), value);
            };
            mapping.applyVisual(&value, &getVisual, &mut setVisual);
        }
    }

    let color = resultVisual.borrow().at("color").clone();
    color
}
