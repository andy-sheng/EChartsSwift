// Ported from echarts/src/chart/themeRiver/ThemeRiverView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::BoundingRect;
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Group, Path};
use zrender::El;

use super::theme_river_series::getLayerSeries;
use crate::animation::basicTransition::{initProps, saveOldStyle, updateProps, AnimateOrSetPropsOption};
use crate::chart::line::poly::ECPolygonShape;
use crate::core::Api;
use crate::data::{DataDiffMode, DataDiffer, DiffOp};
use crate::label::labelStyle::{getLabelStatesModels, setLabelStyle, DefaultText, SetLabelStyleOpt, TextCommonParams};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::view::{View, ViewHooks};

#[derive(Default)]
pub struct ThemeRiverView {
    /// The names of the layers. (Upstream keeps the layers, but only uses their names.)
    _layersSeries: RefCell<Vec<Str>>,
    _layers: RefCell<Vec<El>>,
}

impl ViewHooks for ThemeRiverView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        let data = seriesModel.getData();

        let group = &this.group;

        let layersSeries = getLayerSeries(seriesModel);

        let layoutInfo = data.getLayout("layoutInfo");
        let rect = layoutInfo.get("rect");
        let boundaryGap = layoutInfo.get("boundaryGap");

        group.setPosition(0.0, rect.get("y").to_number() + boundaryGap.at(0).to_number());

        let names: Vec<Str> = layersSeries.iter().map(|item| item.name.to_js_string().into()).collect();
        let oldNames = self._layersSeries.replace(names.clone());
        let oldLayersGroups = self._layers.take();
        let dataDiffer = DataDiffer::new(oldNames, names, DataDiffMode::OneToOne);

        let mut newLayersGroups: Vec<Option<El>> = vec![None; layersSeries.len()];

        // upstream: `process`
        for op in dataDiffer.execute() {
            let (idx, oldIdx) = match op {
                DiffOp::Add(idx) => (idx, None),
                DiffOp::Update(idx, oldIdx) => (idx, Some(oldIdx)),
                DiffOp::Remove(idx) => {
                    group.remove(&oldLayersGroups[idx]);
                    continue;
                }
                _ => unreachable!("only in the mode `Multiple`"),
            };
            let indices = &layersSeries[idx].indices;
            let mut points0 = Vec::with_capacity(indices.len() * 2);
            let mut points1 = Vec::with_capacity(indices.len() * 2);
            for index in indices {
                let layout = data.getItemLayout(*index);
                let [x, y0, y] = ["x", "y0", "y"].map(|key| layout.get(key).to_number());

                points0.extend([x, y0]);
                points1.extend([x, y0 + y]);
            }
            let (points0, points1) = (Rc::new(points0), Rc::new(points1));

            // (A layer has at least one item.)
            let lastIndex = indices[indices.len() - 1];
            let style = data.getItemVisual(lastIndex, "style").as_object().cloned().unwrap_or_default();

            let textLayout = data.getItemLayout(indices[0]);
            let labelModel = seriesModel.getModel("label");
            let margin = labelModel.get("margin").to_number();
            let emphasisModel = seriesModel.getModel("emphasis");

            let polygon = match oldIdx {
                None => {
                    let layerGroup = Group::new();
                    let polygon = Path::new(ECPolygonShape {
                        points: points0,
                        stackedOnPoints: points1,
                        smooth: 0.4,
                        stackedOnSmooth: 0.4,
                        smoothConstraint: false,
                        ..Default::default()
                    });
                    polygon.z2.set(0.0);
                    layerGroup.add(&polygon);
                    group.add(&layerGroup);
                    newLayersGroups[idx] = Some(layerGroup);

                    if seriesModel.isAnimationEnabled() {
                        let weakPolygon = Rc::downgrade(&polygon);
                        let removeClipPath = move || {
                            if let Some(polygon) = weakPolygon.upgrade() {
                                polygon.removeClipPath();
                            }
                        };
                        let rect = polygon.getBoundingRect();
                        polygon.setClipPath(&createGridClipShape(&rect, seriesModel, Rc::new(removeClipPath)));
                    }
                    polygon
                }
                Some(oldIdx) => {
                    let layerGroup = oldLayersGroups[oldIdx].clone();
                    let polygon = layerGroup.childAt(0).expect("a layer has a polygon");
                    group.add(&layerGroup);

                    newLayersGroups[idx] = Some(layerGroup);

                    let shape = obj! { points: Value::Native(points0), stackedOnPoints: Value::Native(points1) };
                    updateProps(&polygon, &obj! { shape: shape }, &**seriesModel, None);

                    saveOldStyle(&polygon);
                    polygon
                }
            };

            setLabelStyle(
                &polygon,
                &getLabelStatesModels(seriesModel, "label"),
                &SetLabelStyleOpt {
                    labelDataIndex: lastIndex,
                    defaultText: DefaultText::Text(data.getName(lastIndex).into()),
                    common: TextCommonParams { inheritColor: style.at("fill").clone(), ..Default::default() },
                    ..Default::default()
                },
                Some(&[
                    obj! {
                        verticalAlign: "middle"
                        // align: 'right'
                    },
                    Object::new(),
                    Object::new(),
                    Object::new(),
                ]),
            );
            polygon.setTextConfig(&obj! { position: Value::Null, local: true });

            // TODO More label position options.
            if let Some(labelEl) = polygon.getTextContent() {
                let [x, y0, y] = ["x", "y0", "y"].map(|key| textLayout.get(key).to_number());
                labelEl.setPosition(x - margin, y0 + y / 2.0);
            }

            polygon.useStyle(style);

            data.setItemGraphicEl(idx, Some(&polygon));

            setStatesStylesFromModel(&polygon, seriesModel, "itemStyle", None);
            toggleHoverEmphasis(
                &polygon,
                &emphasisModel.get("focus"),
                &emphasisModel.get("blurScope"),
                emphasisModel.get("disabled").truthy(),
            );
        }

        self._layers.replace(newLayersGroups.into_iter().flatten().collect());
    }
}

// add animation to the view
fn createGridClipShape(rect: &BoundingRect, seriesModel: &SeriesModel, cb: Rc<dyn Fn()>) -> El {
    let rectEl = Path::new(RectShape {
        x: rect.x - 10.0,
        y: rect.y - 10.0,
        width: 0.0,
        height: rect.height + 20.0,
        ..Default::default()
    });
    initProps(
        &rectEl,
        &obj! { shape: obj! { x: rect.x - 50.0, width: rect.width + 100.0, height: rect.height + 20.0 } },
        seriesModel,
        AnimateOrSetPropsOption { cb: Some(cb), ..Default::default() },
    );

    rectEl
}
