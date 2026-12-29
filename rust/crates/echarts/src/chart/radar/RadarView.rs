// Ported from echarts/src/chart/radar/RadarView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::graphic::shape::{Points, PolygonShape, PolylineShape, ShapeField};
use zrender::graphic::{Group, Path};
use zrender::El;

use crate::animation::basicTransition::{initProps, saveOldStyle, updateProps};
use crate::coord::radar::radarOf;
use crate::core::Api;
use crate::data::{DiffOp, SeriesData};
use crate::label::labelStyle::{
    getLabelStatesModels, seriesLabelFetcher, setLabelStyle, DefaultText, SetLabelStyleOpt, TextCommonParams,
};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::util::symbol::{createSymbol, normalizeSymbolSize, symbolPathSetColor};
use crate::view::{View, ViewHooks};

/// upstream: `symbolPath.__dimIdx`
struct DimIdx(usize);

#[derive(Default)]
pub struct RadarView {
    _data: RefCell<Option<Rc<SeriesData>>>,
}

fn createRadarSymbol(data: &SeriesData, idx: usize) -> Option<El> {
    let symbolType = data.getItemVisual(idx, "symbol").or_falsy("circle").to_js_string();
    if symbolType == "none" {
        return None;
    }
    let symbolSize = normalizeSymbolSize(&data.getItemVisual(idx, "symbolSize"));
    let symbolPath = createSymbol(&symbolType, -1.0, -1.0, 2.0, 2.0, &Value::Undefined, false);
    let symbolRotate = data.getItemVisual(idx, "symbolRotate").or_falsy(0.0).to_number();
    symbolPath.attr(&obj! {
        style: obj! {
            strokeNoScale: true
        },
        z2: 100.0,
        scaleX: symbolSize[0] / 2.0,
        scaleY: symbolSize[1] / 2.0,
        rotation: Value::from(symbolRotate * PI / 180.0).or_falsy(0.0)
    });
    Some(symbolPath)
}

fn updateSymbols(
    oldPoints: &[[f64; 2]], newPoints: &[[f64; 2]], symbolGroup: &El, data: &SeriesData, idx: usize,
    seriesModel: &Rc<SeriesModel>, isInit: bool,
) {
    // Simply rerender all
    symbolGroup.removeAll();
    for (i, newPoint) in newPoints[..newPoints.len() - 1].iter().enumerate() {
        let Some(symbolPath) = createRadarSymbol(data, idx) else { continue };
        symbolPath.setInner(Rc::new(DimIdx(i)));
        if let Some(oldPoint) = oldPoints.get(i) {
            symbolPath.setPosition(oldPoint[0], oldPoint[1]);
            let target = obj! {
                x: newPoint[0],
                y: newPoint[1]
            };
            if isInit {
                initProps(&symbolPath, &target, seriesModel, idx);
            } else {
                updateProps(&symbolPath, &target, seriesModel, idx);
            }
        } else {
            symbolPath.setPosition(newPoint[0], newPoint[1]);
        }
        symbolGroup.add(&symbolPath);
    }
}

fn pointsOf(polyline: &El) -> Points {
    polyline.shape::<PolylineShape>().and_then(|shape| shape.points.clone()).unwrap_or_default()
}

impl ViewHooks for RadarView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        let Some(polar) = radarOf(seriesModel) else { return };
        let group = &this.group;

        let data = seriesModel.getData();
        let oldData = self._data.borrow().clone();

        let getInitialPoints = |points: &Points| Rc::new(vec![[polar.cx(), polar.cy()]; points.len()]);
        let oldEl = |oldIdx| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));
        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(idx) => {
                    let layout = data.getItemLayout(idx);
                    let Some(points) = Points::from_value(&layout) else { continue };
                    let target = obj! {
                        shape: obj! {
                            points: layout
                        }
                    };

                    let initialPoints = getInitialPoints(&points);
                    let polygon =
                        Path::new(PolygonShape { points: Some(initialPoints.clone()), ..Default::default() });
                    let polyline = Path::new(PolylineShape { points: Some(initialPoints), ..Default::default() });
                    initProps(&polygon, &target, seriesModel, idx);
                    initProps(&polyline, &target, seriesModel, idx);

                    let itemGroup = Group::new();
                    let symbolGroup = Group::new();
                    itemGroup.add(&polyline);
                    itemGroup.add(&polygon);
                    itemGroup.add(&symbolGroup);

                    updateSymbols(&pointsOf(&polyline), &points, &symbolGroup, &data, idx, seriesModel, true);

                    data.setItemGraphicEl(idx, Some(&itemGroup));
                }
                DiffOp::Update(newIdx, oldIdx) => {
                    let Some(itemGroup) = oldEl(oldIdx) else { continue };

                    let [Some(polyline), Some(polygon), Some(symbolGroup)] = [0, 1, 2].map(|i| itemGroup.childAt(i)) else {
                        continue;
                    };
                    let layout = data.getItemLayout(newIdx);
                    let Some(points) = Points::from_value(&layout) else { continue };
                    let target = obj! {
                        shape: obj! {
                            points: layout
                        }
                    };

                    updateSymbols(&pointsOf(&polyline), &points, &symbolGroup, &data, newIdx, seriesModel, false);

                    saveOldStyle(&polygon);
                    saveOldStyle(&polyline);

                    updateProps(&polyline, &target, seriesModel, None);
                    updateProps(&polygon, &target, seriesModel, None);

                    data.setItemGraphicEl(newIdx, Some(&itemGroup));
                }
                DiffOp::Remove(idx) => {
                    if let Some(itemGroup) = oldEl(idx) {
                        group.remove(&itemGroup);
                    }
                }
                _ => {}
            }
        }

        data.eachItemGraphicEl(|itemGroup, idx| {
            let itemModel = data.getItemModel(idx);
            let [Some(polyline), Some(polygon), Some(symbolGroup)] = [0, 1, 2].map(|i| itemGroup.childAt(i)) else { return };
            // Radar uses the visual encoded from itemStyle.
            let itemStyle = data.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default();
            let color = itemStyle.at("fill").clone();

            group.add(itemGroup);

            let mut lineStyle = itemModel.getModel("lineStyle").getLineStyle(&[]);
            lineStyle.defaults(&obj! {
                fill: "none",
                stroke: color.clone()
            });
            polyline.useStyle(lineStyle);

            setStatesStylesFromModel(&polyline, &itemModel, "lineStyle", None);
            setStatesStylesFromModel(&polygon, &itemModel, "areaStyle", None);

            let areaStyleModel = itemModel.getModel("areaStyle");
            let isEmpty = |model: &crate::model::Model| {
                model.isEmpty() && model.parentModel().is_none_or(|parentModel| parentModel.isEmpty())
            };
            let polygonIgnore = isEmpty(&areaStyleModel);

            polygon.ignore.set(polygonIgnore);

            for stateName in ["emphasis", "select", "blur"] {
                let stateModel = itemModel.getModel([stateName, "areaStyle"]);
                let stateIgnore = isEmpty(&stateModel);
                let lineStyle = itemModel.getModel([stateName, "lineStyle"]).getLineStyle(&[]);
                polyline.ensureState(stateName, |state| state.set("style", lineStyle));
                let areaStyle = stateModel.getAreaStyle(&[], None);
                polygon.ensureState(stateName, |state| {
                    // Won't be ignore if normal state is not ignore.
                    state.set("ignore", stateIgnore && polygonIgnore);
                    state.set("style", areaStyle);
                });
                let itemStateStyle = itemModel.getModel([stateName, "itemStyle"]).getItemStyle(&[], None);
                symbolGroup.eachChild(|symbolPath, _| {
                    symbolPath.ensureState(stateName, |state| state.set("style", itemStateStyle.clone()));
                });
            }

            let mut areaStyle = areaStyleModel.getAreaStyle(&[], None);
            areaStyle.defaults(&obj! {
                fill: color.clone(),
                opacity: 0.7,
                decal: itemStyle.at("decal").clone()
            });
            polygon.useStyle(areaStyle);
            let emphasisModel = itemModel.getModel("emphasis");
            symbolGroup.eachChild(|symbolPath, _| {
                if symbolPath.asPath().is_none() {
                    // TODO other properties like x, y ?
                    let mut style: Object = ["image", "x", "y", "width", "height"]
                        .into_iter()
                        .map(|key| (key, symbolPath.style().at(key).clone()))
                        .collect();
                    style.extend(&itemStyle);
                    symbolPath.useStyle(style);
                } else {
                    symbolPath.useStyle(itemStyle.clone());
                    symbolPathSetColor(symbolPath, &color, &Value::Undefined);
                    symbolPath.setStyleValue("strokeNoScale", true);
                }

                let dimIdx = symbolPath.tryInner::<DimIdx>().map_or(0, |dimIdx| dimIdx.0);
                let defaultText = data.getDimensionIndex(dimIdx).map(|dim| data.getStore().get(dim, idx));
                let defaultText = defaultText.filter(|text| !text.is_nan()).map_or("".into(), Value::from);

                setLabelStyle(
                    symbolPath,
                    &getLabelStatesModels(&itemModel, "label"),
                    &SetLabelStyleOpt {
                        labelFetcher: Some(seriesLabelFetcher(seriesModel)),
                        labelDataIndex: idx,
                        labelDimIndex: Some(dimIdx),
                        defaultText: DefaultText::Text(defaultText),
                        common: TextCommonParams {
                            inheritColor: color.clone(),
                            defaultOpacity: itemStyle.at("opacity").as_f64(),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    None,
                );
            });

            toggleHoverEmphasis(
                itemGroup,
                &emphasisModel.get("focus"),
                &emphasisModel.get("blurScope"),
                emphasisModel.get("disabled").truthy(),
            );
        });

        self._data.replace(Some(data));
    }

    fn remove(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        this.group.removeAll();
        self._data.replace(None);
    }
}
