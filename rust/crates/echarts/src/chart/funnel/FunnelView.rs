// Ported from echarts/src/chart/funnel/FunnelView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::graphic::shape::{PolygonShape, PolylineShape};
use zrender::graphic::{Path, ZRText};
use zrender::El;

use crate::animation::basicTransition::{initProps, removeElementWithFadeOut, saveOldStyle, updateProps};
use crate::core::Api;
use crate::data::{DiffOp, SeriesData};
use crate::label::labelGuideHelper::{getLabelLineStatesModels, setLabelLineStyle};
use crate::label::labelStyle::{
    getLabelStatesModels, seriesLabelFetcher, setLabelStyle, DefaultText, SetLabelStyleOpt, TextCommonParams,
};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::view::{View, ViewHooks};

const opacityAccessPath: [&str; 2] = ["itemStyle", "opacity"];

/// Piece of pie including Sector, Label, LabelLine
struct FunnelPiece;

impl FunnelPiece {
    fn new(data: &Rc<SeriesData>, seriesModel: &Rc<SeriesModel>, idx: usize) -> El {
        let polygon = Path::new(PolygonShape::default());

        let labelLine = Path::new(PolylineShape::default());
        let text = ZRText::new(Object::new());
        polygon.setTextContent(&text);
        polygon.setTextGuideLine(&labelLine);

        FunnelPiece::updateData(&polygon, data, seriesModel, idx, true);
        polygon
    }

    fn updateData(polygon: &El, data: &Rc<SeriesData>, seriesModel: &Rc<SeriesModel>, idx: usize, firstCreate: bool) {
        let itemModel = data.getItemModel(idx);
        let layout = data.getItemLayout(idx);
        let emphasisModel = itemModel.getModel("emphasis");
        let opacity = itemModel.get(opacityAccessPath);
        let opacity = if opacity.is_nullish() { 1.0 } else { opacity.to_number() };

        if !firstCreate {
            saveOldStyle(polygon);
        }
        // Update common style
        polygon.useStyle(data.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default());
        polygon.setStyleValue("lineJoin", "round");

        if firstCreate {
            polygon.setShape(&obj! {
                points: layout.get("points").clone()
            });
            polygon.setStyleValue("opacity", 0.0);
            initProps(
                polygon,
                &obj! {
                    style: obj! {
                        opacity: opacity
                    }
                },
                seriesModel,
                idx,
            );
        } else {
            updateProps(
                polygon,
                &obj! {
                    style: obj! {
                        opacity: opacity
                    },
                    shape: obj! {
                        points: layout.get("points").clone()
                    }
                },
                seriesModel,
                idx,
            );
        }

        setStatesStylesFromModel(polygon, &itemModel, "itemStyle", None);

        FunnelPiece::_updateLabel(polygon, seriesModel, data, idx);

        toggleHoverEmphasis(
            polygon,
            &emphasisModel.get("focus"),
            &emphasisModel.get("blurScope"),
            emphasisModel.get("disabled").truthy(),
        );
    }

    fn _updateLabel(polygon: &El, seriesModel: &Rc<SeriesModel>, data: &Rc<SeriesData>, idx: usize) {
        let labelLine = polygon.getTextGuideLine().expect("the piece has a label line");
        let labelText = polygon.getTextContent().expect("the piece has a label");

        let itemModel = data.getItemModel(idx);
        let layout = data.getItemLayout(idx);
        let labelLayout = layout.get("label");
        let style = data.getItemVisual(idx, "style");
        let visualColor = style.get("fill");

        setLabelStyle(
            // position will not be used in setLabelStyle
            &labelText,
            &getLabelStatesModels(&itemModel, "label"),
            &SetLabelStyleOpt {
                common: TextCommonParams { defaultOpacity: style.get("opacity").as_f64(), ..Default::default() },
                labelFetcher: Some(seriesLabelFetcher(seriesModel)),
                labelDataIndex: idx,
                defaultText: DefaultText::Text(data.getName(idx).into()),
                ..Default::default()
            },
            Some(&[
                obj! {
                    align: labelLayout.get("textAlign").clone(),
                    verticalAlign: labelLayout.get("verticalAlign").clone()
                },
                Object::new(),
                Object::new(),
                Object::new(),
            ]),
        );

        let labelModel = itemModel.getModel("label");
        let labelColor = labelModel.get("color");
        let overrideColor = if labelColor.is("inherit") { visualColor.clone() } else { Value::Null };

        polygon.setTextConfig(&obj! {
            local: true,
            inside: labelLayout.get("inside").truthy(),
            insideStroke: overrideColor.clone(),
            outsideFill: overrideColor
        });

        let linePoints = labelLayout.get("linePoints");

        labelLine.setShape(&obj! {
            points: linePoints.clone()
        });

        let anchor = if linePoints.truthy() { linePoints.at(0).clone() } else { Value::Null };
        polygon.textGuideLineConfig.replace(Some(obj! { anchor: anchor }));

        // Make sure update style on labelText after setLabelStyle.
        // Because setLabelStyle will replace a new style on it.
        updateProps(
            &labelText,
            &obj! {
                style: obj! {
                    x: labelLayout.get("x").clone(),
                    y: labelLayout.get("y").clone()
                }
            },
            seriesModel,
            idx,
        );

        labelText.attr(&obj! {
            rotation: labelLayout.get("rotation").clone(),
            originX: labelLayout.get("x").clone(),
            originY: labelLayout.get("y").clone(),
            z2: 10.0
        });

        setLabelLineStyle(
            polygon,
            &getLabelLineStatesModels(&itemModel, None),
            // Default use item visual color
            &obj! { stroke: visualColor.clone() },
        );
    }
}

#[derive(Default)]
pub struct FunnelView {
    _data: RefCell<Option<Rc<SeriesData>>>,
}

impl ViewHooks for FunnelView {
    fn ignoreLabelLineUpdate(&self) -> bool {
        true
    }

    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        let data = seriesModel.getData();
        let oldData = self._data.borrow().clone();

        let group = &this.group;

        let oldEl = |oldIdx| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));
        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(idx) => {
                    let funnelPiece = FunnelPiece::new(&data, seriesModel, idx);

                    data.setItemGraphicEl(idx, Some(&funnelPiece));

                    group.add(&funnelPiece);
                }
                DiffOp::Update(newIdx, oldIdx) => {
                    let Some(piece) = oldEl(oldIdx) else { continue };

                    FunnelPiece::updateData(&piece, &data, seriesModel, newIdx, false);

                    group.add(&piece);
                    data.setItemGraphicEl(newIdx, Some(&piece));
                }
                DiffOp::Remove(idx) => {
                    if let Some(piece) = oldEl(idx) {
                        removeElementWithFadeOut(&piece, seriesModel, Some(idx));
                    }
                }
                _ => {}
            }
        }

        self._data.replace(Some(data));
    }

    fn remove(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        this.group.removeAll();
        self._data.replace(None);
    }

    fn dispose(&self, _: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {}
}
