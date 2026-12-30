// Ported from echarts/src/chart/helper/Line.ts — keep in sync with upstream
//! A line is a group with the line path and the symbols at its ends in it, and the label as its text. In upstream it is a
//! subclass of `Group`, here `Line` has the methods and gets the group as `this`.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Value};
use zrender::core::vector::{self as vector, VectorArray};
use zrender::graphic::shape::{Points, ShapeField};
use zrender::graphic::{Group, Path};
use zrender::{El, ElementHooks};

use super::line_draw::{LineDrawSeriesScope, LineLike};
use super::ECLinePathShape;
use crate::animation::basicTransition::{initProps, updateProps};
use crate::data::SeriesData;
use crate::label::labelStyle::{getLabelStatesModels, setLabelStyle, DefaultText, SetLabelStyleOpt, TextCommonParams};
use crate::model::mixin::DataParamsOpt;
use crate::util::number::round;
use crate::util::states::{enterEmphasis, leaveEmphasis, toggleHoverEmphasis, SPECIAL_STATES};
use crate::util::symbol::{self as symbolUtil, isEmptyBrush, symbolPathSetColor};
use crate::visual::tokens;

const SYMBOL_CATEGORIES: [&str; 2] = ["fromSymbol", "toSymbol"];

/// upstream: `__specifiedRotation` of `LineECSymbol`
#[derive(Default)]
struct LineECSymbol {
    __specifiedRotation: Cell<Option<f64>>,
}

/// upstream: the members of `InnerLineLabel`
#[derive(Default)]
struct InnerLineLabel {
    __align: RefCell<Value>,
    __verticalAlign: RefCell<Value>,
    __position: RefCell<Value>,
    __labelDistance: Cell<[f64; 2]>,
}

/// What decides whether a symbol has to be created again. The visual itself if there is no symbol.
fn makeSymbolTypeValue(name: &str, lineData: &SeriesData, idx: usize) -> Value {
    let visual = |key: &str| lineData.getItemVisual(idx, &format!("{name}{key}"));
    let symbolType = visual("");
    if !symbolType.truthy() || symbolType.is("none") {
        return symbolType;
    }
    let symbolSizeArr = symbolUtil::normalizeSymbolSize(&visual("Size"));
    let symbolOffsetArr = symbolUtil::normalizeSymbolOffset(&visual("Offset").or_falsy(0.0), symbolSizeArr);

    format!(
        "{}{symbolSizeArr:?}{symbolOffsetArr:?}{}{}",
        symbolType.to_js_string(),
        visual("Rotate").or_falsy("").to_js_string(),
        visual("KeepAspect").or_falsy("").to_js_string(),
    )
    .into()
}

fn createSymbol(name: &'static str, lineData: &SeriesData, idx: usize) -> Option<El> {
    let visual = |key: &str| lineData.getItemVisual(idx, &format!("{name}{key}"));
    let symbolType = visual("");
    if !symbolType.truthy() || symbolType.is("none") {
        return None;
    }

    let symbolRotate = visual("Rotate");

    let symbolSizeArr = symbolUtil::normalizeSymbolSize(&visual("Size"));

    let symbolOffsetArr =
        symbolUtil::normalizeSymbolOffset(&visual("Offset").or_falsy(0.0), symbolSizeArr).unwrap_or_default();

    let symbolPath = symbolUtil::createSymbol(
        &symbolType.to_js_string(),
        -symbolSizeArr[0] / 2.0 + symbolOffsetArr[0],
        -symbolSizeArr[1] / 2.0 + symbolOffsetArr[1],
        symbolSizeArr[0],
        symbolSizeArr[1],
        &Value::Null,
        visual("KeepAspect").truthy(),
    );

    let specifiedRotation =
        Some(symbolRotate).filter(|rotate| !rotate.is_nullish()).map(|rotate| rotate.to_number() * PI / 180.0);
    symbolPath
        .inner::<LineECSymbol>()
        .__specifiedRotation
        .set(specifiedRotation.filter(|rotation| !rotation.is_nan()));

    *symbolPath.name.borrow_mut() = name.into();

    Some(symbolPath)
}

/// The points of a line in the layout of its item: start, end and the control point if it is curved.
pub(super) fn pointsOfLayout(layout: &Value) -> Points {
    Points::from_value(layout).unwrap_or_default()
}

fn createLine(points: &[VectorArray]) -> El {
    let mut shape = ECLinePathShape::default();
    setLinePoints(&mut shape, points);
    let line = Path::new(shape);
    *line.name.borrow_mut() = "line".into();
    line.asPath().unwrap().subPixelOptimize.set(true);
    line
}

fn setLinePoints(targetShape: &mut ECLinePathShape, points: &[VectorArray]) {
    let point = |i: usize| points.get(i).copied().unwrap_or([f64::NAN; 2]);
    [targetShape.x1, targetShape.y1] = point(0);
    [targetShape.x2, targetShape.y2] = point(1);
    targetShape.percent = 1.0;

    // NaN if there is no control point
    [targetShape.cpx1, targetShape.cpy1] = point(2);
}

/// upstream: `_fromSymbolType` and `_toSymbolType` of `Line`, in the order of `SYMBOL_CATEGORIES`
#[derive(Default)]
struct LineMembers {
    _symbolTypes: [RefCell<Value>; 2],
}

pub struct Line;

impl Line {
    pub fn new(lineData: &Rc<SeriesData>, idx: usize, seriesScope: Option<&LineDrawSeriesScope>) -> El {
        let this = Group::new();
        this.setHooks(LineHooks);
        Line::_createLine(&this, lineData, idx, seriesScope);
        this
    }

    fn _createLine(this: &El, lineData: &Rc<SeriesData>, idx: usize, seriesScope: Option<&LineDrawSeriesScope>) {
        let Some(seriesModel) = lineData.hostModel.upgrade() else { return };
        let linePoints = pointsOfLayout(&lineData.getItemLayout(idx));
        let z2 = lineData.getItemVisual(idx, "z2");
        let line = createLine(&linePoints);
        line.setShapeValue("percent", 0.0);
        initProps(&line, &obj! { z2: z2.or(0.0), shape: obj! { percent: 1.0 } }, &seriesModel, idx);

        this.add(&line);

        for (i, symbolCategory) in SYMBOL_CATEGORIES.into_iter().enumerate() {
            // symbols must added after line to make sure
            // it will be updated after line#update.
            // Or symbol position and rotation update in line#beforeUpdate will be one frame slow
            if let Some(symbol) = createSymbol(symbolCategory, lineData, idx) {
                this.add(&symbol);
            }
            this.inner::<LineMembers>()._symbolTypes[i].replace(makeSymbolTypeValue(symbolCategory, lineData, idx));
        }

        Line::_updateCommonStl(this, lineData, idx, seriesScope);
    }

    // TODO More strict on the List type in parameters?
    pub fn updateData(this: &El, lineData: &Rc<SeriesData>, idx: usize, seriesScope: Option<&LineDrawSeriesScope>) {
        let Some(seriesModel) = lineData.hostModel.upgrade() else { return };

        let line = Line::getLinePath(this);
        let mut target = ECLinePathShape::default();
        setLinePoints(&mut target, &pointsOfLayout(&lineData.getItemLayout(idx)));
        let ECLinePathShape { x1, y1, x2, y2, percent, cpx1, cpy1 } = target;
        let shape = obj! { x1: x1, y1: y1, x2: x2, y2: y2, percent: percent, cpx1: cpx1, cpy1: cpy1 };
        updateProps(&line, &obj! { shape: shape }, &seriesModel, idx);

        for (i, symbolCategory) in SYMBOL_CATEGORIES.into_iter().enumerate() {
            let symbolType = makeSymbolTypeValue(symbolCategory, lineData, idx);
            let known = &this.inner::<LineMembers>()._symbolTypes[i];
            // Symbol changed
            if !known.borrow().strict_eq(&symbolType) {
                if let Some(symbol) = this.childOfName(symbolCategory) {
                    this.remove(&symbol);
                }
                if let Some(symbol) = createSymbol(symbolCategory, lineData, idx) {
                    this.add(&symbol);
                }
            }
            known.replace(symbolType);
        }

        Line::_updateCommonStl(this, lineData, idx, seriesScope);
    }

    pub fn getLinePath(this: &El) -> El {
        this.childAt(0).expect("a line has a path")
    }

    fn _updateCommonStl(this: &El, lineData: &Rc<SeriesData>, idx: usize, seriesScope: Option<&LineDrawSeriesScope>) {
        let Some(seriesModel) = lineData.hostModel.upgrade() else { return };

        let line = Line::getLinePath(this);

        // Optimization for large dataset
        let ofItem;
        let scope = match seriesScope {
            Some(seriesScope) if !lineData.hasItemOption.get() => seriesScope,
            _ => {
                let itemModel = lineData.getItemModel(idx);
                let emphasisModel = itemModel.getModel("emphasis");

                ofItem = LineDrawSeriesScope {
                    emphasisLineStyle: emphasisModel.getModel("lineStyle").getLineStyle(&[]),
                    blurLineStyle: itemModel.getModel(["blur", "lineStyle"]).getLineStyle(&[]),
                    selectLineStyle: itemModel.getModel(["select", "lineStyle"]).getLineStyle(&[]),
                    emphasisDisabled: emphasisModel.get("disabled").truthy(),
                    focus: emphasisModel.get("focus"),
                    blurScope: emphasisModel.get("blurScope"),

                    labelStatesModels: getLabelStatesModels(&itemModel, "label"),
                };
                &ofItem
            }
        };

        let lineStyle = lineData.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default();
        let visualColor = lineStyle.at("stroke").clone();

        line.useStyle(lineStyle.clone());
        line.setStyleValue("fill", Value::Null);
        line.setStyleValue("strokeNoScale", true);

        line.ensureState("emphasis", |state| state.set("style", scope.emphasisLineStyle.clone()));
        line.ensureState("blur", |state| state.set("style", scope.blurLineStyle.clone()));
        line.ensureState("select", |state| state.set("style", scope.selectLineStyle.clone()));

        // Update symbol
        for symbolCategory in SYMBOL_CATEGORIES {
            let Some(symbol) = this.childOfName(symbolCategory) else { continue };
            // Share opacity and color with line.
            symbolPathSetColor(&symbol, &visualColor, &Value::Undefined);
            symbol.setStyleValue("opacity", lineStyle.at("opacity").clone());

            for stateName in SPECIAL_STATES {
                let Some(lineState) = line.getState(stateName) else { continue };
                let lineStateStyle = lineState.at("style");
                let colorKey = if isEmptyBrush(&symbol) { "stroke" } else { "fill" };
                symbol.ensureState(stateName, |state| {
                    let mut stateStyle = state.at("style").as_object().cloned().unwrap_or_default();
                    if !lineStateStyle.get("stroke").is_nullish() {
                        stateStyle.set(colorKey, lineStateStyle.get("stroke").clone());
                    }
                    if !lineStateStyle.get("opacity").is_nullish() {
                        stateStyle.set("opacity", lineStateStyle.get("opacity").clone());
                    }
                    state.set("style", stateStyle);
                });
            }

            symbol.markRedraw();
        }

        let rawVal = seriesModel.getRawValue(idx, None);
        let fetcherModel = Rc::downgrade(&seriesModel);
        let dataType = lineData.dataType.borrow().clone();
        setLabelStyle(
            this,
            &scope.labelStatesModels,
            &SetLabelStyleOpt {
                labelDataIndex: idx,
                labelFetcher: Some(Rc::new(move |dataIndex, stateName, _| {
                    Weak::upgrade(&fetcherModel).map_or(Value::Undefined, |seriesModel| {
                        let opt = DataParamsOpt { dataType: dataType.as_deref(), ..DataParamsOpt::default() };
                        seriesModel.getFormattedLabel(dataIndex, stateName, opt)
                    })
                })),
                common: TextCommonParams {
                    inheritColor: visualColor.or_falsy(tokens::color::neutral99),
                    defaultOpacity: lineStyle.at("opacity").as_f64(),
                    ..TextCommonParams::default()
                },
                defaultText: DefaultText::Text(if rawVal.is_nullish() {
                    lineData.getName(idx).into()
                } else if rawVal.to_number().is_finite() {
                    // PENDING: the `rawVal` is not supposed to be rounded. But this rounding was introduced
                    // in the early stages, so changing it would likely be breaking.
                    Value::Num(round(rawVal.to_number(), 10.0)).to_js_string().into()
                } else {
                    rawVal.to_js_string().into()
                }),
                ..SetLabelStyleOpt::default()
            },
            None,
        );

        // Always set `textStyle` even if `normalStyle.text` is null, because default
        // values have to be set on `normalStyle`.
        if let Some(label) = this.getTextContent() {
            let labelNormalModel = &scope.labelStatesModels.normal;
            let members = label.inner::<InnerLineLabel>();
            members.__align.replace(label.style().at("align").clone());
            members.__verticalAlign.replace(label.style().at("verticalAlign").clone());
            // 'start', 'middle', 'end'
            members.__position.replace(labelNormalModel.get("position").or_falsy("middle"));

            // Upstream gets null for what is missing in all models, and that counts as 0.
            let distance = labelNormalModel.get("distance").or(0.0);
            members.__labelDistance.set(if distance.is_array() {
                [0, 1].map(|i| distance.at(i).to_number())
            } else {
                [distance.to_number(); 2]
            });
        }

        this.setTextConfig(&obj! {
            position: Value::Null,
            local: true,
            inside: false // Can't be inside for stroke element.
        });

        toggleHoverEmphasis(this, &scope.focus, &scope.blurScope, scope.emphasisDisabled);
    }

    pub fn highlight(this: &El) {
        enterEmphasis(this, None);
    }

    pub fn downplay(this: &El) {
        leaveEmphasis(this, None);
    }

    pub fn updateLayout(this: &El, lineData: &SeriesData, idx: usize) {
        Line::getLinePath(this).stopAnimation(None, false);
        Line::setLinePoints(this, &pointsOfLayout(&lineData.getItemLayout(idx)));
    }

    pub fn setLinePoints(this: &El, points: &[VectorArray]) {
        let linePath = Line::getLinePath(this);
        if let Some(mut shape) = linePath.shapeMut::<ECLinePathShape>() {
            setLinePoints(&mut shape, points);
        }
        linePath.dirty();
    }
}

impl LineLike for Line {
    fn new(&self, data: &Rc<SeriesData>, idx: usize, scope: Option<&LineDrawSeriesScope>) -> El {
        Line::new(data, idx, scope)
    }
    fn updateData(&self, this: &El, data: &Rc<SeriesData>, idx: usize, scope: Option<&LineDrawSeriesScope>) {
        Line::updateData(this, data, idx, scope);
    }
    fn updateLayout(&self, this: &El, data: &Rc<SeriesData>, idx: usize) {
        Line::updateLayout(this, data, idx);
    }
}

/// The methods that `Line` overrides
struct LineHooks;

impl ElementHooks for LineHooks {
    fn beforeUpdate(&self, lineGroup: &El) {
        let symbolFrom = lineGroup.childOfName("fromSymbol");
        let symbolTo = lineGroup.childOfName("toSymbol");
        let label = lineGroup.getTextContent().filter(|label| !label.ignore.get());
        // Quick reject
        if symbolFrom.is_none() && symbolTo.is_none() && label.is_none() {
            return;
        }

        let mut invScale = 1.0;
        let mut parentNode = lineGroup.parent();
        while let Some(node) = parentNode {
            let scaleX = node.tf().scaleX;
            if scaleX != 0.0 && !scaleX.is_nan() {
                invScale /= scaleX;
            }
            parentNode = node.parent();
        }

        let line = Line::getLinePath(lineGroup);
        // If line not changed
        // FIXME Parent scale changed
        if lineGroup.__dirty.get() == 0 && line.__dirty.get() == 0 {
            return;
        }

        let Some(shape) = line.shape::<ECLinePathShape>().map(|shape| shape.clone()) else { return };
        let percent = shape.percent;
        let fromPos = shape.pointAt(0.0);
        let toPos = shape.pointAt(percent);

        let d = vector::normalize(vector::sub(toPos, fromPos));

        let setSymbolRotation = |symbol: &El, percent: f64| {
            // Fix #12388
            // when symbol is set to be 'arrow' in markLine,
            // symbolRotate value will be ignored, and compulsively use tangent angle.
            // rotate by default if symbol rotation is not specified
            let specifiedRotation = symbol.inner::<LineECSymbol>().__specifiedRotation.get();
            let rotation = specifiedRotation.unwrap_or_else(|| {
                let tangent = shape.tangentAt(percent);
                (if percent == 1.0 { -1.0 } else { 1.0 }) * PI / 2.0 - tangent[1].atan2(tangent[0])
            });
            symbol.attrKey("rotation", rotation.into());
        };
        let placeSymbol = |symbol: &El, position: VectorArray, at: f64| {
            symbol.setPosition(position[0], position[1]);
            setSymbolRotation(symbol, at);
            {
                let mut transformable = symbol.tfMut();
                transformable.scaleX = invScale * percent;
                transformable.scaleY = invScale * percent;
            }
            symbol.markRedraw();
        };

        if let Some(symbolFrom) = &symbolFrom {
            placeSymbol(symbolFrom, fromPos, 0.0);
        }
        if let Some(symbolTo) = &symbolTo {
            placeSymbol(symbolTo, toPos, 1.0);
        }

        let Some(label) = label else { return };
        let members = label.inner::<InnerLineLabel>();
        let position = members.__position.borrow().to_js_string();

        let [mut x, mut y, mut originX, mut originY] = [0.0; 4];

        let mut textAlign: Option<&'static str> = None;
        let mut textVerticalAlign: &'static str;

        let distance = members.__labelDistance.get();
        let distanceX = distance[0] * invScale;
        let distanceY = distance[1] * invScale;
        let halfPercent = percent / 2.0;
        let tangent = shape.tangentAt(halfPercent);
        let cp = shape.pointAt(halfPercent);
        let dir = if tangent[0] < 0.0 { -1.0 } else { 1.0 };

        if position != "start" && position != "end" {
            let mut rotation = -tangent[1].atan2(tangent[0]);
            if toPos[0] < fromPos[0] {
                rotation += PI;
            }
            label.tfMut().rotation = rotation;
        }

        let dy;
        match &*position {
            "insideStartTop" | "insideMiddleTop" | "insideEndTop" | "middle" => {
                dy = -distanceY;
                textVerticalAlign = "bottom";
            }
            "insideStartBottom" | "insideMiddleBottom" | "insideEndBottom" => {
                dy = distanceY;
                textVerticalAlign = "top";
            }
            _ => {
                dy = 0.0;
                textVerticalAlign = "middle";
            }
        }

        match &*position {
            "end" => {
                x = d[0] * distanceX + toPos[0];
                y = d[1] * distanceY + toPos[1];
                textAlign = Some(if d[0] > 0.8 { "left" } else if d[0] < -0.8 { "right" } else { "center" });
                textVerticalAlign = if d[1] > 0.8 { "top" } else if d[1] < -0.8 { "bottom" } else { "middle" };
            }
            "start" => {
                x = -d[0] * distanceX + fromPos[0];
                y = -d[1] * distanceY + fromPos[1];
                textAlign = Some(if d[0] > 0.8 { "right" } else if d[0] < -0.8 { "left" } else { "center" });
                textVerticalAlign = if d[1] > 0.8 { "bottom" } else if d[1] < -0.8 { "top" } else { "middle" };
            }
            "insideStartTop" | "insideStart" | "insideStartBottom" => {
                x = distanceX * dir + fromPos[0];
                y = fromPos[1] + dy;
                textAlign = Some(if tangent[0] < 0.0 { "right" } else { "left" });
                originX = -distanceX * dir;
                originY = -dy;
            }
            "insideMiddleTop" | "insideMiddle" | "insideMiddleBottom" | "middle" => {
                x = cp[0];
                y = cp[1] + dy;
                textAlign = Some("center");
                originY = -dy;
            }
            "insideEndTop" | "insideEnd" | "insideEndBottom" => {
                x = -distanceX * dir + toPos[0];
                y = toPos[1] + dy;
                textAlign = Some(if tangent[0] >= 0.0 { "right" } else { "left" });
                originX = distanceX * dir;
                originY = -dy;
            }
            _ => {}
        }

        {
            let mut transformable = label.tfMut();
            [transformable.x, transformable.y] = [x, y];
            [transformable.originX, transformable.originY] = [originX, originY];
            transformable.scaleX = invScale;
            transformable.scaleY = invScale;
        }
        let [align, verticalAlign] = [&members.__align, &members.__verticalAlign].map(|align| align.borrow().clone());
        label.setStyle(&obj! {
            // Use the user specified text align and baseline first
            verticalAlign: verticalAlign.or_falsy(textVerticalAlign),
            align: align.or_falsy(textAlign)
        });
    }
}
