// Ported from echarts/src/chart/pie/PieView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::graphic::shape::SectorShape;
use zrender::graphic::{Path, ZRText};
use zrender::El;

use super::labelLayout::pieLabelLayout;
use super::pieLayout::getSeriesLayoutData;
use crate::animation::basicTransition::{
    initProps, removeElementWithFadeOut, saveOldStyle, updateProps, AnimateOrSetPropsOption,
};
use crate::chart::helper::sectorHelper::getSectorCornerRadius;
use crate::core::Api;
use crate::data::{DiffOp, SeriesData};
use crate::label::labelGuideHelper::{getLabelLineStatesModels, newLabelLine, setLabelLineStyle};
use crate::label::labelStyle::{
    getLabelStatesModels, seriesLabelFetcher, setLabelStyle, DefaultText, SetLabelStyleOpt, TextCommonParams,
};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::view::{View, ViewHooks};

/// Piece of pie including Sector, Label, LabelLine
struct PiePiece;

impl PiePiece {
    fn new(data: &Rc<SeriesData>, seriesModel: &Rc<SeriesModel>, idx: usize, startAngle: Option<f64>) -> El {
        let sector = Path::new(SectorShape::default());

        sector.z2.set(2.0);

        let text = ZRText::new(Object::new());

        sector.setTextContent(&text);

        PiePiece::updateData(&sector, data, seriesModel, idx, startAngle, true);
        sector
    }

    fn updateData(
        sector: &El, data: &Rc<SeriesData>, seriesModel: &Rc<SeriesModel>, idx: usize, startAngle: Option<f64>,
        firstCreate: bool,
    ) {
        let itemModel = data.getItemModel(idx);
        let emphasisModel = itemModel.getModel("emphasis");
        let mut layout = data.getItemLayout(idx).as_object().cloned().unwrap_or_default();
        // (It is not a member of the shape.)
        layout.remove("angle");
        let number = |key: &str| layout.at(key).to_number();
        let [layoutR, layoutR0] = [number("r"), number("r0")];
        let [layoutStartAngle, layoutEndAngle] = [number("startAngle"), number("endAngle")];
        // cornerRadius & innerCornerRadius doesn't exist in the item layout. Use `0` if null value is specified.
        // see `setItemLayout` in `pieLayout.ts`.
        let mut sectorShape = layout.clone();
        sectorShape.set("cornerRadius", getSectorCornerRadius(&itemModel.getModel("itemStyle"), [layoutR0, layoutR], true));

        // Ignore NaN data.
        if layoutStartAngle.is_nan() {
            // Use NaN shape to avoid drawing shape.
            sector.setShape(&sectorShape);
            return;
        }

        if firstCreate {
            sector.setShape(&sectorShape);

            if seriesModel.ecModel().ssr.get() {
                // Use scale animation in SSR mode(opacity?)
                // Because CSS SVG animation doesn't support very customized shape animation.
                initProps(
                    sector,
                    &obj! { scaleX: 0.0, scaleY: 0.0 },
                    seriesModel,
                    AnimateOrSetPropsOption { dataIndex: Some(idx), isFrom: true, ..Default::default() },
                );
                sector.attr(&obj! { originX: number("cx"), originY: number("cy") });
            } else if seriesModel.getShallow("animationType").is("scale") {
                sector.setShapeValue("r", layoutR0);
                initProps(sector, &obj! { shape: obj! { r: layoutR } }, seriesModel, idx);
            }
            // Expansion
            else if let Some(startAngle) = startAngle {
                sector.setShape(&obj! { startAngle: startAngle, endAngle: startAngle });
                let shape = obj! { startAngle: layoutStartAngle, endAngle: layoutEndAngle };
                initProps(sector, &obj! { shape: shape }, seriesModel, idx);
            } else {
                sector.setShapeValue("endAngle", layoutStartAngle);
                updateProps(sector, &obj! { shape: obj! { endAngle: layoutEndAngle } }, seriesModel, idx);
            }
        } else {
            saveOldStyle(sector);
            // Transition animation from the old shape
            updateProps(sector, &obj! { shape: sectorShape }, seriesModel, idx);
        }

        sector.useStyle(data.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default());

        setStatesStylesFromModel(sector, &itemModel, "itemStyle", None);

        let midAngle = (layoutStartAngle + layoutEndAngle) / 2.0;
        let offset = seriesModel.get("selectedOffset").to_number();
        let dx = midAngle.cos() * offset;
        let dy = midAngle.sin() * offset;

        let cursorStyle = itemModel.getShallow("cursor");
        if cursorStyle.truthy() {
            sector.attrKV("cursor", cursorStyle);
        }

        PiePiece::_updateLabel(sector, seriesModel, data, idx);

        // The `cornerRadius` of a state, if it has one
        let cornerRadiusOf = |state: &'static str| {
            let mut shape = Object::new();
            let cornerRadius = getSectorCornerRadius(&itemModel.getModel([state, "itemStyle"]), [layoutR0, layoutR], false);
            if !cornerRadius.is_nullish() {
                shape.set("cornerRadius", cornerRadius);
            }
            shape
        };
        let scale = if emphasisModel.get("scale").truthy() {
            emphasisModel.get("scaleSize").or_falsy(0.0).to_number()
        } else {
            0.0
        };
        let mut emphasisShape = cornerRadiusOf("emphasis");
        emphasisShape.set("r", layoutR + scale);
        sector.ensureState("emphasis", |state| state.set("shape", emphasisShape));
        sector.ensureState("select", |state| {
            state.extend(&obj! { x: dx, y: dy, shape: cornerRadiusOf("select") });
        });
        sector.ensureState("blur", |state| state.set("shape", cornerRadiusOf("blur")));

        // TODO: needs dx, dy in zrender?
        for el in [sector.getTextGuideLine(), sector.getTextContent()].into_iter().flatten() {
            el.ensureState("select", |state| state.extend(&obj! { x: dx, y: dy }));
        }

        toggleHoverEmphasis(
            sector,
            &emphasisModel.get("focus"),
            &emphasisModel.get("blurScope"),
            emphasisModel.get("disabled").truthy(),
        );
    }

    fn _updateLabel(sector: &El, seriesModel: &Rc<SeriesModel>, data: &Rc<SeriesData>, idx: usize) {
        let itemModel = data.getItemModel(idx);
        let labelLineModel = itemModel.getModel("labelLine");

        let style = data.getItemVisual(idx, "style");
        let visualColor = style.get("fill");
        let visualOpacity = style.get("opacity");

        let defaultText = seriesModel.getFormattedLabel(idx, "normal", Default::default()).or_falsy(data.getName(idx));
        setLabelStyle(
            sector,
            &getLabelStatesModels(&itemModel, "label"),
            &SetLabelStyleOpt {
                common: TextCommonParams {
                    inheritColor: visualColor.clone(),
                    defaultOpacity: visualOpacity.as_f64(),
                    ..Default::default()
                },
                labelFetcher: Some(seriesLabelFetcher(seriesModel)),
                labelDataIndex: idx,
                defaultText: DefaultText::Text(defaultText),
                ..Default::default()
            },
            None,
        );

        // Set textConfig on sector.
        sector.setTextConfig(&obj! {
            // reset position, rotation
            position: Value::Null,
            rotation: Value::Null
        });

        // Make sure update style on labelText after setLabelStyle.
        // Because setLabelStyle will replace a new style on it.
        if let Some(labelText) = sector.getTextContent() {
            labelText.attr(&obj! { z2: 10.0 });
        }

        let labelPosition = itemModel.get(["label", "position"]);
        if !labelPosition.is("outside") && !labelPosition.is("outer") {
            sector.removeTextGuideLine();
        } else {
            if sector.getTextGuideLine().is_none() {
                sector.setTextGuideLine(&newLabelLine());
            }

            // Default use item visual color
            let opacity = labelLineModel.get(["lineStyle", "opacity"]).or(visualOpacity.clone()).or(1.0);
            setLabelLineStyle(
                sector,
                &getLabelLineStatesModels(&itemModel, None),
                &obj! { stroke: visualColor.clone(), opacity: opacity },
            );
        }
    }
}

#[derive(Default)]
pub struct PieView {
    _data: RefCell<Option<Rc<SeriesData>>>,
    _emptyCircleSector: RefCell<Option<El>>,
}

impl ViewHooks for PieView {
    fn ignoreLabelLineUpdate(&self) -> bool {
        true
    }

    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        let data = seriesModel.getData();

        let oldData = self._data.borrow().clone();
        let group = &this.group;

        // First render
        let startAngle = if oldData.is_none() {
            // (If all are NaN, then the last one)
            let mut startAngles = (0..data.count()).filter_map(|s| data.getItemLayout(s).get("startAngle").as_f64());
            startAngles.find(|startAngle| !startAngle.is_nan()).or((data.count() > 0).then_some(f64::NAN))
        } else {
            None
        };

        // remove empty-circle if it exists
        if let Some(emptyCircleSector) = self._emptyCircleSector.borrow_mut().take() {
            group.remove(&emptyCircleSector);
        }
        // when all data are filtered, show lightgray empty circle
        if data.count() == 0 && seriesModel.get("showEmptyCircle").truthy() {
            let layoutData = getSeriesLayoutData(seriesModel).get();
            let sector = Path::new(SectorShape {
                cx: layoutData.cx,
                cy: layoutData.cy,
                r0: layoutData.r0,
                r: layoutData.r,
                startAngle: layoutData.startAngle,
                endAngle: layoutData.endAngle,
                clockwise: layoutData.clockwise,
                ..Default::default()
            });
            sector.useStyle(seriesModel.getModel("emptyCircleStyle").getItemStyle(&[], None));
            group.add(&sector);
            self._emptyCircleSector.replace(Some(sector));
        }

        let oldEl = |oldIdx| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));
        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(idx) => {
                    let piePiece = PiePiece::new(&data, seriesModel, idx, startAngle);

                    data.setItemGraphicEl(idx, Some(&piePiece));

                    group.add(&piePiece);
                }
                DiffOp::Update(newIdx, oldIdx) => {
                    let Some(piePiece) = oldEl(oldIdx) else { continue };

                    PiePiece::updateData(&piePiece, &data, seriesModel, newIdx, startAngle, false);

                    piePiece.events.off(Some("click"), None);

                    group.add(&piePiece);
                    data.setItemGraphicEl(newIdx, Some(&piePiece));
                }
                DiffOp::Remove(idx) => {
                    if let Some(piePiece) = oldEl(idx) {
                        removeElementWithFadeOut(&piePiece, seriesModel, Some(idx));
                    }
                }
                _ => {}
            }
        }

        pieLabelLayout(seriesModel);

        // Always use initial animation.
        if !seriesModel.get("animationTypeUpdate").is("expansion") {
            self._data.replace(Some(data));
        }
    }

    fn containPoint(&self, _: &Rc<View>, point: [f64; 2], seriesModel: &Rc<SeriesModel>) -> Option<bool> {
        let itemLayout = seriesModel.getData().getItemLayout(0);
        let number = |key: &str| itemLayout.get(key).to_number();
        let dx = point[0] - number("cx");
        let dy = point[1] - number("cy");
        let radius = (dx * dx + dy * dy).sqrt();
        Some(radius <= number("r") && radius >= number("r0"))
    }
}
