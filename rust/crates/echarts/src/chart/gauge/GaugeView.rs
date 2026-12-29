// Ported from echarts/src/chart/gauge/GaugeView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::normalizeArcAngles;
use zrender::graphic::shape::{LineShape, SectorShape};
use zrender::graphic::{Group, Path, ZRText};
use zrender::El;

use super::pointer_path::PointerShape;
use crate::animation::basicTransition::{initProps, updateProps, AnimateOrSetPropsOption};
use crate::core::Api;
use crate::data::{DiffOp, SeriesData};
use crate::label::labelStyle::{
    animateLabelValue, createTextStyle, setLabelValueAnimation, LabelStatesModels, TextCommonParams,
};
use crate::model::{ComponentModel, GlobalModel};
use crate::util::innerStore::setCommonECData;
use crate::util::number::{linearMap, parsePercent, round, DEFAULT_PRECISION_FOR_ROUNDING_ERROR};
use crate::util::shape::sausage::SausageShape;
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::util::symbol::{createSymbol, symbolPathSetColor};
use crate::util::types::getECElement;
use crate::view::{View, ViewHooks};

struct PosInfo {
    cx: f64,
    cy: f64,
    r: f64,
}

fn parsePosition(seriesModel: &Rc<ComponentModel>, api: &Api) -> PosInfo {
    let center = seriesModel.get("center");
    let width = api.getWidth();
    let height = api.getHeight();
    let size = mathMin(width, height);
    let cx = parsePercent(center.at(0), api.getWidth(), 0.0);
    let cy = parsePercent(center.at(1), api.getHeight(), 0.0);
    let r = parsePercent(&seriesModel.get("radius"), size / 2.0, 0.0);

    PosInfo { cx, cy, r }
}

fn formatLabel(value: &Value, labelFormatter: &Value) -> Value {
    let label: Value = if value.is_nullish() { "".into() } else { value.to_js_string().into() };
    if labelFormatter.truthy() {
        if let Some(formatter) = labelFormatter.as_str() {
            return formatter.replacen("{value}", &label.to_js_string(), 1).into();
        } else if let Value::Func(formatter) = labelFormatter {
            return (formatter.0)(std::slice::from_ref(value));
        }
    }

    label
}

/// upstream: `new MainPath({shape})` where `MainPath = roundCap ? Sausage : graphic.Sector`
#[allow(clippy::too_many_arguments)]
fn newArcPath(roundCap: bool, cx: f64, cy: f64, r0: f64, r: f64, startAngle: f64, endAngle: f64, clockwise: bool) -> El {
    if roundCap {
        Path::new(SausageShape { cx, cy, r0, r, startAngle, endAngle, clockwise })
    } else {
        Path::new(SectorShape { cx, cy, r0, r, startAngle, endAngle, clockwise, ..Default::default() })
    }
}

#[derive(Default)]
pub struct GaugeView {
    _data: RefCell<Option<Rc<SeriesData>>>,
    _progressEls: RefCell<Vec<Option<El>>>,

    _titleEls: RefCell<Vec<Option<El>>>,
    _detailEls: RefCell<Vec<Option<El>>>,
}

impl ViewHooks for GaugeView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, _: &Value) {
        this.group.removeAll();

        let colorList = seriesModel.get(["axisLine", "lineStyle", "color"]);
        let posInfo = parsePosition(seriesModel, api);

        self._renderMain(this, seriesModel, ecModel, api, &colorList, &posInfo);

        self._data.replace(Some(seriesModel.getData()));
    }

    fn dispose(&self, _: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {}
}

impl GaugeView {
    fn _renderMain(
        &self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, colorList: &Value,
        posInfo: &PosInfo,
    ) {
        let group = &this.group;
        let clockwise = seriesModel.get("clockwise").truthy();
        let mut startAngle = -seriesModel.get("startAngle").to_number() / 180.0 * PI;
        let mut endAngle = -seriesModel.get("endAngle").to_number() / 180.0 * PI;
        let axisLineModel = seriesModel.getModel("axisLine");

        let roundCap = axisLineModel.get("roundCap").truthy();

        let showAxis = axisLineModel.get("show").truthy();
        let lineStyleModel = axisLineModel.getModel("lineStyle");
        let axisLineWidth = lineStyleModel.get("width").to_number();

        (startAngle, endAngle) = normalizeArcAngles(startAngle, endAngle, !clockwise);
        let angleRangeSpan = endAngle - startAngle;

        let mut prevEndAngle = startAngle;

        let colors: Vec<Value> = colorList.as_array().map(<[Value]>::to_vec).unwrap_or_default();
        let mut sectors: Vec<El> = Vec::new();
        for item in colors.iter().take(if showAxis { usize::MAX } else { 0 }) {
            // Clamp
            let percent = mathMin(mathMax(item.at(0).to_number(), 0.0), 1.0);
            endAngle = startAngle + angleRangeSpan * percent;
            let sector = newArcPath(
                roundCap, posInfo.cx, posInfo.cy, posInfo.r - axisLineWidth, posInfo.r, prevEndAngle, endAngle, clockwise,
            );
            sector.silent.set(true);

            sector.setStyle(&obj! {
                fill: item.at(1).clone()
            });

            sector.setStyle(&lineStyleModel.getLineStyle(
                // Because we use sector to simulate arc
                // so the properties for stroking are useless
                &["color", "width"],
            ));

            sectors.push(sector);

            prevEndAngle = endAngle;
        }

        sectors.reverse();
        for sector in &sectors {
            group.add(sector);
        }

        let getColor = move |percent: f64| -> Value {
            // Less than 0
            if percent <= 0.0 {
                return colors.first().map_or(Value::Undefined, |item| item.at(1).clone());
            }
            for (i, item) in colors.iter().enumerate() {
                let previous = if i == 0 { 0.0 } else { colors[i - 1].at(0).to_number() };
                if item.at(0).to_number() >= percent && previous < percent {
                    return item.at(1).clone();
                }
            }
            // More than 1
            colors.last().map_or(Value::Undefined, |item| item.at(1).clone())
        };

        self._renderTicks(this, seriesModel, ecModel, api, &getColor, posInfo, startAngle, endAngle, clockwise, axisLineWidth);

        self._renderTitleAndDetail(this, seriesModel, ecModel, api, &getColor, posInfo);

        self._renderAnchor(this, seriesModel, posInfo);

        self._renderPointer(
            this, seriesModel, ecModel, api, &getColor, posInfo, startAngle, endAngle, clockwise, axisLineWidth,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn _renderTicks(
        &self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, _api: &Api,
        getColor: &dyn Fn(f64) -> Value, posInfo: &PosInfo, startAngle: f64, endAngle: f64, _clockwise: bool,
        axisLineWidth: f64,
    ) {
        let group = &this.group;
        let cx = posInfo.cx;
        let cy = posInfo.cy;
        let r = posInfo.r;

        let minVal = seriesModel.get("min").to_number();
        let maxVal = seriesModel.get("max").to_number();

        let splitLineModel = seriesModel.getModel("splitLine");
        let tickModel = seriesModel.getModel("axisTick");
        let labelModel = seriesModel.getModel("axisLabel");

        // (Upstream has no limits and does not end with a wrong number. This is far more than a gauge has room for.)
        let splitNumber = mathMin(seriesModel.get("splitNumber").to_number(), 1e3);
        let subSplitNumber = mathMin(tickModel.get("splitNumber").to_number(), 1e4 / splitNumber.max(1.0));

        let splitLineLen = parsePercent(&splitLineModel.get("length"), r, 0.0);
        let tickLen = parsePercent(&tickModel.get("length"), r, 0.0);

        let mut angle = startAngle;
        let step = (endAngle - startAngle) / splitNumber;
        let subStep = step / subSplitNumber;

        let splitLineStyle = splitLineModel.getModel("lineStyle").getLineStyle(&[]);
        let tickLineStyle = tickModel.getModel("lineStyle").getLineStyle(&[]);

        let splitLineDistance = splitLineModel.get("distance").to_number();

        let truthy = |value: f64| value != 0.0 && !value.is_nan();

        let mut i = 0.0;
        while i <= splitNumber {
            let mut unitX = angle.cos();
            let mut unitY = angle.sin();
            // Split line
            if splitLineModel.get("show").truthy() {
                let distance = if truthy(splitLineDistance) { splitLineDistance + axisLineWidth } else { axisLineWidth };
                let splitLine = Path::new(LineShape {
                    x1: unitX * (r - distance) + cx,
                    y1: unitY * (r - distance) + cy,
                    x2: unitX * (r - splitLineLen - distance) + cx,
                    y2: unitY * (r - splitLineLen - distance) + cy,
                    ..Default::default()
                });
                splitLine.setStyle(&splitLineStyle);
                splitLine.silent.set(true);
                if splitLineStyle.at("stroke").is("auto") {
                    splitLine.setStyle(&obj! {
                        stroke: getColor(i / splitNumber)
                    });
                }

                group.add(&splitLine);
            }

            // Label
            if labelModel.get("show").truthy() {
                let distance = labelModel.get("distance").to_number() + splitLineDistance;

                let label = formatLabel(
                    // multiply firstly to avoid rounding error.
                    &round(i * (maxVal - minVal) / splitNumber + minVal, DEFAULT_PRECISION_FOR_ROUNDING_ERROR).into(),
                    &labelModel.get("formatter"),
                );
                let autoColor = getColor(i / splitNumber);
                let textStyleX = unitX * (r - splitLineLen - distance) + cx;
                let textStyleY = unitY * (r - splitLineLen - distance) + cy;

                let rotateType = labelModel.get("rotate");
                let mut rotate = 0.0;
                if rotateType.is("radial") {
                    rotate = -angle + 2.0 * PI;
                    if rotate > PI / 2.0 {
                        rotate += PI;
                    }
                } else if rotateType.is("tangential") {
                    rotate = -angle - PI / 2.0;
                } else if let Value::Num(number) = rotateType {
                    rotate = number * PI / 180.0;
                }

                if rotate == 0.0 {
                    let text = ZRText::new(createTextStyle(
                        &labelModel,
                        Some(&obj! {
                            text: label,
                            x: textStyleX,
                            y: textStyleY,
                            verticalAlign: if unitY < -0.8 { "top" } else if unitY > 0.8 { "bottom" } else { "middle" },
                            align: if unitX < -0.4 { "left" } else if unitX > 0.4 { "right" } else { "center" }
                        }),
                        &TextCommonParams { inheritColor: autoColor, ..Default::default() },
                        false,
                        false,
                    ));
                    text.silent.set(true);
                    group.add(&text);
                } else {
                    let text = ZRText::new(createTextStyle(
                        &labelModel,
                        Some(&obj! {
                            text: label,
                            x: textStyleX,
                            y: textStyleY,
                            verticalAlign: "middle",
                            align: "center"
                        }),
                        &TextCommonParams { inheritColor: autoColor, ..Default::default() },
                        false,
                        false,
                    ));
                    text.silent.set(true);
                    text.attr(&obj! {
                        originX: textStyleX,
                        originY: textStyleY,
                        rotation: rotate
                    });
                    group.add(&text);
                }
            }

            // Axis tick
            if tickModel.get("show").truthy() && i != splitNumber {
                let mut distance = tickModel.get("distance").to_number();
                distance = if truthy(distance) { distance + axisLineWidth } else { axisLineWidth };

                let mut j = 0.0;
                while j <= subSplitNumber {
                    unitX = angle.cos();
                    unitY = angle.sin();
                    let tickLine = Path::new(LineShape {
                        x1: unitX * (r - distance) + cx,
                        y1: unitY * (r - distance) + cy,
                        x2: unitX * (r - tickLen - distance) + cx,
                        y2: unitY * (r - tickLen - distance) + cy,
                        ..Default::default()
                    });
                    tickLine.silent.set(true);
                    tickLine.setStyle(&tickLineStyle);

                    if tickLineStyle.at("stroke").is("auto") {
                        tickLine.setStyle(&obj! {
                            stroke: getColor((i + j / subSplitNumber) / splitNumber)
                        });
                    }

                    group.add(&tickLine);
                    angle += subStep;
                    j += 1.0;
                }
                angle -= subStep;
            } else {
                angle += step;
            }
            i += 1.0;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn _renderPointer(
        &self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, _api: &Api,
        getColor: &dyn Fn(f64) -> Value, posInfo: &PosInfo, startAngle: f64, endAngle: f64, clockwise: bool,
        axisLineWidth: f64,
    ) {
        let group = &this.group;
        let oldData = self._data.borrow().clone();
        let oldProgressData = self._progressEls.borrow().clone();

        let showPointer = seriesModel.get(["pointer", "show"]).truthy();
        let progressModel = seriesModel.getModel("progress");
        let showProgress = progressModel.get("show").truthy();

        let data = seriesModel.getData();
        let valueDim = data.mapDimension("value").unwrap_or_default();
        let minVal = seriesModel.get("min").to_number();
        let maxVal = seriesModel.get("max").to_number();
        let valueExtent = [minVal, maxVal];
        let angleExtent = [startAngle, endAngle];

        let mut progressList: Vec<Option<El>> = vec![None; data.count()];

        let createPointer = |idx: usize, angle: f64| -> El {
            let itemModel = data.getItemModel(idx);
            let pointerModel = itemModel.getModel("pointer");
            let pointerWidth = parsePercent(&pointerModel.get("width"), posInfo.r, 0.0);
            let pointerLength = parsePercent(&pointerModel.get("length"), posInfo.r, 0.0);
            let pointerStr = seriesModel.get(["pointer", "icon"]);
            let pointerOffset = pointerModel.get("offsetCenter");
            let pointerOffsetX = parsePercent(pointerOffset.at(0), posInfo.r, 0.0);
            let pointerOffsetY = parsePercent(pointerOffset.at(1), posInfo.r, 0.0);
            let pointerKeepAspect = pointerModel.get("keepAspect").truthy();

            // not exist icon type will be set 'rect'
            let pointer = if pointerStr.truthy() {
                createSymbol(
                    pointerStr.as_str().unwrap_or_default(),
                    pointerOffsetX - pointerWidth / 2.0,
                    pointerOffsetY - pointerLength,
                    pointerWidth,
                    pointerLength,
                    &Value::Null,
                    pointerKeepAspect,
                )
            } else {
                Path::new(PointerShape {
                    angle: -PI / 2.0,
                    width: pointerWidth,
                    r: pointerLength,
                    x: pointerOffsetX,
                    y: pointerOffsetY,
                })
            };
            pointer.setProp("rotation", (-(angle + PI / 2.0)).into());
            pointer.setProp("x", posInfo.cx.into());
            pointer.setProp("y", posInfo.cy.into());
            pointer
        };

        let createProgress = |idx: usize, endAngle: f64| -> El {
            let roundCap = progressModel.get("roundCap").truthy();

            let isOverlap = progressModel.get("overlap").truthy();
            let progressWidth =
                if isOverlap { progressModel.get("width").to_number() } else { axisLineWidth / data.count() as f64 };
            let r0 = if isOverlap { posInfo.r - progressWidth } else { posInfo.r - (idx as f64 + 1.0) * progressWidth };
            let r = if isOverlap { posInfo.r } else { posInfo.r - idx as f64 * progressWidth };
            let progress = newArcPath(roundCap, posInfo.cx, posInfo.cy, r0, r, startAngle, endAngle, clockwise);
            if isOverlap {
                progress.z2.set(linearMap(data.get(&valueDim, idx), [minVal, maxVal], [100.0, 0.0], true));
            }
            progress
        };

        if showProgress || showPointer {
            let oldEl = |oldIdx| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));
            for op in data.diff(oldData.as_deref()).execute() {
                match op {
                    DiffOp::Add(idx) => {
                        let val = data.get(&valueDim, idx);
                        if showPointer {
                            let pointer = createPointer(idx, startAngle);
                            // TODO hide pointer on NaN value?
                            initProps(
                                &pointer,
                                &obj! {
                                    rotation: -((if val.is_nan() {
                                        angleExtent[0]
                                    } else {
                                        linearMap(val, valueExtent, angleExtent, true)
                                    }) + PI / 2.0)
                                },
                                &**seriesModel,
                                AnimateOrSetPropsOption::default(),
                            );
                            group.add(&pointer);
                            data.setItemGraphicEl(idx, Some(&pointer));
                        }

                        if showProgress {
                            let progress = createProgress(idx, startAngle);
                            let isClip = progressModel.get("clip").truthy();
                            initProps(
                                &progress,
                                &obj! {
                                    shape: obj! {
                                        endAngle: linearMap(val, valueExtent, angleExtent, isClip)
                                    }
                                },
                                &**seriesModel,
                                AnimateOrSetPropsOption::default(),
                            );
                            group.add(&progress);
                            // Add data index and series index for indexing the data by element
                            // Useful in tooltip
                            setCommonECData(seriesModel.seriesIndex(), data.dataType.borrow().clone(), idx, &progress);
                            progressList[idx] = Some(progress);
                        }
                    }
                    DiffOp::Update(newIdx, oldIdx) => {
                        let val = data.get(&valueDim, newIdx);
                        if showPointer {
                            let previousPointer = oldEl(oldIdx);
                            let previousRotate =
                                previousPointer.map_or(startAngle, |pointer| pointer.getProp("rotation").to_number());
                            let pointer = createPointer(newIdx, previousRotate);
                            pointer.setProp("rotation", previousRotate.into());
                            updateProps(
                                &pointer,
                                &obj! {
                                    rotation: -((if val.is_nan() {
                                        angleExtent[0]
                                    } else {
                                        linearMap(val, valueExtent, angleExtent, true)
                                    }) + PI / 2.0)
                                },
                                &**seriesModel,
                                AnimateOrSetPropsOption::default(),
                            );
                            group.add(&pointer);
                            data.setItemGraphicEl(newIdx, Some(&pointer));
                        }

                        if showProgress {
                            let previousProgress = oldProgressData.get(oldIdx).cloned().flatten();
                            let previousEndAngle =
                                previousProgress.map_or(startAngle, |progress| progress.shapeValue("endAngle").to_number());
                            let progress = createProgress(newIdx, previousEndAngle);
                            let isClip = progressModel.get("clip").truthy();
                            updateProps(
                                &progress,
                                &obj! {
                                    shape: obj! {
                                        endAngle: linearMap(val, valueExtent, angleExtent, isClip)
                                    }
                                },
                                &**seriesModel,
                                AnimateOrSetPropsOption::default(),
                            );
                            group.add(&progress);
                            // Add data index and series index for indexing the data by element
                            // Useful in tooltip
                            setCommonECData(seriesModel.seriesIndex(), data.dataType.borrow().clone(), newIdx, &progress);
                            progressList[newIdx] = Some(progress);
                        }
                    }
                    _ => {}
                }
            }

            #[allow(clippy::needless_range_loop)] // `progressList[idx]` mirrors upstream
            for idx in 0..data.count() {
                let itemModel = data.getItemModel(idx);
                let emphasisModel = itemModel.getModel("emphasis");
                let focus = emphasisModel.get("focus");
                let blurScope = emphasisModel.get("blurScope");
                let emphasisDisabled = emphasisModel.get("disabled").truthy();
                let autoColor = getColor(linearMap(data.get(&valueDim, idx), valueExtent, [0.0, 1.0], true));
                if showPointer {
                    let pointer = data.getItemGraphicEl(idx).expect("the pointer was just set");
                    let symbolStyle = data.getItemVisual(idx, "style");
                    let visualColor = symbolStyle.get("fill").clone();
                    if pointer.type_ == "image" {
                        // upstream: `pointer instanceof ZRImage`
                        let mut style = Object::new();
                        for key in ["image", "x", "y", "width", "height"] {
                            style.set(key, pointer.styleValue(key));
                        }
                        if let Some(symbolStyle) = symbolStyle.as_object() {
                            style.extend(symbolStyle);
                        }
                        pointer.useStyle(style);
                    } else {
                        pointer.useStyle(symbolStyle.as_object().cloned().unwrap_or_default());
                        if pointer.type_ != "pointer" {
                            // upstream: `pointer.setColor(visualColor)`
                            symbolPathSetColor(&pointer, &visualColor, &Value::Undefined);
                        }
                    }

                    pointer.setStyle(&itemModel.getModel(["pointer", "itemStyle"]).getItemStyle(&[], None));

                    if pointer.styleValue("fill").is("auto") {
                        pointer.setStyleValue("fill", autoColor.clone());
                    }

                    getECElement(&pointer).z2EmphasisLift.set(Some(0.0));
                    setStatesStylesFromModel(&pointer, &itemModel, "itemStyle", None);
                    toggleHoverEmphasis(&pointer, &focus, &blurScope, emphasisDisabled);
                }

                if showProgress {
                    let progress = progressList[idx].clone().expect("the progress was just set");
                    progress.useStyle(data.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default());
                    progress.setStyle(&itemModel.getModel(["progress", "itemStyle"]).getItemStyle(&[], None));
                    if progress.styleValue("fill").is("auto") {
                        progress.setStyleValue("fill", autoColor.clone());
                    }
                    getECElement(&progress).z2EmphasisLift.set(Some(0.0));
                    setStatesStylesFromModel(&progress, &itemModel, "itemStyle", None);
                    toggleHoverEmphasis(&progress, &focus, &blurScope, emphasisDisabled);
                }
            }

            self._progressEls.replace(progressList);
        }
    }

    fn _renderAnchor(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, posInfo: &PosInfo) {
        let anchorModel = seriesModel.getModel("anchor");
        let showAnchor = anchorModel.get("show").truthy();
        if showAnchor {
            let anchorSize = anchorModel.get("size").to_number();
            let anchorType = anchorModel.get("icon");
            let offsetCenter = anchorModel.get("offsetCenter");
            let anchorKeepAspect = anchorModel.get("keepAspect").truthy();
            let anchor = createSymbol(
                anchorType.as_str().unwrap_or_default(),
                posInfo.cx - anchorSize / 2.0 + parsePercent(offsetCenter.at(0), posInfo.r, 0.0),
                posInfo.cy - anchorSize / 2.0 + parsePercent(offsetCenter.at(1), posInfo.r, 0.0),
                anchorSize,
                anchorSize,
                &Value::Null,
                anchorKeepAspect,
            );
            anchor.z2.set(if anchorModel.get("showAbove").truthy() { 1.0 } else { 0.0 });
            anchor.setStyle(&anchorModel.getModel("itemStyle").getItemStyle(&[], None));
            this.group.add(&anchor);
        }
    }

    fn _renderTitleAndDetail(
        &self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, _api: &Api,
        getColor: &dyn Fn(f64) -> Value, posInfo: &PosInfo,
    ) {
        let data = seriesModel.getData();
        let valueDim = data.mapDimension("value").unwrap_or_default();
        let minVal = seriesModel.get("min").to_number();
        let maxVal = seriesModel.get("max").to_number();

        let contentGroup = Group::new();

        let silentText = || {
            let text = ZRText::new(Object::new());
            text.silent.set(true);
            text
        };
        let mut newTitleEls: Vec<Option<El>> = vec![None; data.count()];
        let mut newDetailEls: Vec<Option<El>> = vec![None; data.count()];
        let hasAnimation = seriesModel.isAnimationEnabled();

        let showPointerAbove = seriesModel.get(["pointer", "showAbove"]).truthy();

        let oldData = self._data.borrow().clone();
        let oldTitleEls = self._titleEls.borrow().clone();
        let oldDetailEls = self._detailEls.borrow().clone();
        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(idx) => {
                    newTitleEls[idx] = Some(silentText());
                    newDetailEls[idx] = Some(silentText());
                }
                DiffOp::Update(idx, oldIdx) => {
                    // (Appended data is in the old data as well, but has no elements. Upstream throws then.)
                    let oldOrNew = |els: &[Option<El>]| els.get(oldIdx).cloned().flatten().or_else(|| Some(silentText()));
                    newTitleEls[idx] = oldOrNew(&oldTitleEls);
                    newDetailEls[idx] = oldOrNew(&oldDetailEls);
                }
                _ => {}
            }
        }

        for idx in 0..data.count() {
            let itemModel = data.getItemModel(idx);
            let value = data.get(&valueDim, idx);
            let itemGroup = Group::new();
            let autoColor = getColor(linearMap(value, [minVal, maxVal], [0.0, 1.0], true));

            let itemTitleModel = itemModel.getModel("title");
            if itemTitleModel.get("show").truthy() {
                let titleOffsetCenter = itemTitleModel.get("offsetCenter");
                let titleX = posInfo.cx + parsePercent(titleOffsetCenter.at(0), posInfo.r, 0.0);
                let titleY = posInfo.cy + parsePercent(titleOffsetCenter.at(1), posInfo.r, 0.0);
                let labelEl = newTitleEls[idx].clone().expect("the title was just set");
                labelEl.attr(&obj! {
                    z2: if showPointerAbove { 0.0 } else { 2.0 },
                    style: createTextStyle(
                        &itemTitleModel,
                        Some(&obj! {
                            x: titleX,
                            y: titleY,
                            text: data.getName(idx),
                            align: "center",
                            verticalAlign: "middle"
                        }),
                        &TextCommonParams { inheritColor: autoColor.clone(), ..Default::default() },
                        false,
                        false,
                    )
                });

                itemGroup.add(&labelEl);
            }

            let itemDetailModel = itemModel.getModel("detail");
            if itemDetailModel.get("show").truthy() {
                let detailOffsetCenter = itemDetailModel.get("offsetCenter");
                let detailX = posInfo.cx + parsePercent(detailOffsetCenter.at(0), posInfo.r, 0.0);
                let detailY = posInfo.cy + parsePercent(detailOffsetCenter.at(1), posInfo.r, 0.0);
                let width = parsePercent(&itemDetailModel.get("width"), posInfo.r, 0.0);
                let height = parsePercent(&itemDetailModel.get("height"), posInfo.r, 0.0);
                let detailColor = if seriesModel.get(["progress", "show"]).truthy() {
                    data.getItemVisual(idx, "style").get("fill").clone()
                } else {
                    autoColor.clone()
                };
                let labelEl = newDetailEls[idx].clone().expect("the detail was just set");
                let formatter = itemDetailModel.get("formatter");
                labelEl.attr(&obj! {
                    z2: if showPointerAbove { 0.0 } else { 2.0 },
                    style: createTextStyle(
                        &itemDetailModel,
                        Some(&obj! {
                            x: detailX,
                            y: detailY,
                            text: formatLabel(&value.into(), &formatter),
                            width: if width.is_nan() { Value::Null } else { width.into() },
                            height: if height.is_nan() { Value::Null } else { height.into() },
                            align: "center",
                            verticalAlign: "middle"
                        }),
                        &TextCommonParams { inheritColor: detailColor, ..Default::default() },
                        false,
                        false,
                    )
                });
                let statesModels =
                    LabelStatesModels { normal: itemDetailModel.clone(), emphasis: None, blur: None, select: None };
                {
                    let formatter = formatter.clone();
                    setLabelValueAnimation(
                        Some(&labelEl),
                        &statesModels,
                        value.into(),
                        Rc::new(move |value| formatLabel(value, &formatter)),
                    );
                }
                if hasAnimation {
                    let valueOfIdx = Value::from(value);
                    animateLabelValue(
                        &labelEl,
                        idx,
                        &data,
                        &**seriesModel,
                        Rc::new(move |_labelDataIndex, _status, opt| match &opt.interpolatedValue {
                            Some(interpolatedValue) => formatLabel(interpolatedValue, &formatter),
                            None => formatLabel(&valueOfIdx, &formatter),
                        }),
                    );
                }

                itemGroup.add(&labelEl);
            }

            contentGroup.add(&itemGroup);
        }
        this.group.add(&contentGroup);

        self._titleEls.replace(newTitleEls);
        self._detailEls.replace(newDetailEls);
    }
}
