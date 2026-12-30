// Ported from echarts/src/component/visualMap/PiecewiseView.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::graphic::{Group, ZRText};
use zrender::El;

use super::piecewise_model as piecewiseModel;
use super::visual_map_model as visualMapModel;
use super::visual_map_model::inner;
use super::helper;
use super::visual_map_view as visualMapView;
use crate::core::Api;
use crate::label::labelStyle::{createTextStyle, TextCommonParams};
use crate::model::{ComponentModel, GlobalModel};
use crate::util::layout::{boxLayout, LayoutOrient};
use crate::util::symbol::createSymbol;
use crate::view::{View, ViewHooks};
use crate::visual::VisualMapping::VisualMappingPiece;

#[derive(Default)]
pub struct PiecewiseView;

impl ViewHooks for PiecewiseView {
    // `VisualMapView['render']`
    fn render(
        &self, this: &Rc<View>, model: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, api: &Api, _payload: &Value,
    ) {
        if model.get("show").as_bool() == Some(false) {
            this.group.removeAll();
            return;
        }

        doRender(this, model, api);
    }
}

fn doRender(this: &Rc<View>, visualMapModel: &Rc<ComponentModel>, api: &Api) {
    let thisGroup = &this.group;

    thisGroup.removeAll();

    let textGap = visualMapModel.get("textGap").to_number();
    let textStyleModel = visualMapModel.getModel("textStyle");
    let itemAlign = _getItemAlign(visualMapModel, api);
    let itemSize = inner(visualMapModel).itemSize.get();
    let (viewPieceList, endsText) = _getViewData(visualMapModel);
    let showLabel = {
        // upstream: `zrUtil.retrieve(visualMapModel.get('showLabel', true), !endsText)`
        let option = visualMapModel.getIgnoreParent("showLabel");
        if option.is_nullish() {
            !endsText.truthy()
        } else {
            option.truthy()
        }
    };
    let silent = !visualMapModel.get("selectedMode").truthy();

    if endsText.truthy() {
        _renderEndsText(visualMapModel, thisGroup, endsText.at(0), itemSize, showLabel, &itemAlign);
    }

    for (piece, indexInModelPieceList) in &viewPieceList {
        let itemGroup = Group::new();
        {
            // upstream: `itemGroup.onclick = zrUtil.bind(this._onItemClick, this, piece)`
            let visualMapModel = visualMapModel.clone();
            let api = api.clone();
            let uid = this.__id.borrow().clone();
            let piece = piece.clone();
            itemGroup.events.on("click", move |_| _onItemClick(&visualMapModel, &api, &uid, &piece));
        }

        _enableHoverLink(visualMapModel, api, &itemGroup, *indexInModelPieceList);

        // TODO Category
        let representValue = piecewiseModel::getRepresentValue(visualMapModel, piece);

        _createItemSymbol(visualMapModel, &itemGroup, &representValue, [0.0, 0.0, itemSize[0], itemSize[1]], silent);

        if showLabel {
            let visualState = visualMapModel::getValueState(visualMapModel, &representValue);
            let align = textStyleModel.get("align").or_falsy(itemAlign.clone());
            let specified = obj! {
                x: if align.is("right") { -textGap } else { itemSize[0] + textGap },
                y: itemSize[1] / 2.0,
                text: piece.text.clone(),
                verticalAlign: textStyleModel.get("verticalAlign").or_falsy("middle"),
                align: align,
                opacity: {
                    // upstream: `retrieve2(textStyleModel.get('opacity'), visualState === 'outOfRange' ? 0.5 : 1)`
                    let opacity = textStyleModel.get("opacity");
                    if opacity.is_nullish() {
                        (if visualState == "outOfRange" { 0.5 } else { 1.0 }).into()
                    } else {
                        opacity
                    }
                },
            };
            let text = ZRText::new(createTextStyle(&textStyleModel, Some(&specified), &TextCommonParams::default(), false, false));
            text.silent.set(silent);
            itemGroup.add(&text);
        }

        thisGroup.add(&itemGroup);
    }

    if endsText.truthy() {
        _renderEndsText(visualMapModel, thisGroup, endsText.at(1), itemSize, showLabel, &itemAlign);
    }

    boxLayout(
        LayoutOrient::parse(&visualMapModel.get("orient")),
        thisGroup,
        visualMapModel.get("itemGap").to_number(),
        f64::INFINITY,
        f64::INFINITY,
    );

    visualMapView::renderBackground(visualMapModel, thisGroup);

    visualMapView::positionGroup(visualMapModel, api, thisGroup);
}

fn _enableHoverLink(visualMapModel: &Rc<ComponentModel>, api: &Api, itemGroup: &El, pieceIndex: usize) {
    let onHoverLink = {
        let visualMapModel = visualMapModel.clone();
        let api = api.clone();
        Rc::new(move |method: &str| {
            // TODO: TYPE More detailed action types
            if visualMapModel.get("hoverLink").truthy() {
                api.dispatchAction(
                    obj! {
                        type: Str::new(method),
                        batch: helper::makeHighDownBatch(
                            piecewiseModel::findTargetDataIndices(&visualMapModel, pieceIndex),
                            &visualMapModel,
                        ),
                    }
                    .into(),
                );
            }
        })
    };

    {
        let onHoverLink = onHoverLink.clone();
        itemGroup.events.on("mouseover", move |_| onHoverLink("highlight"));
    }
    itemGroup.events.on("mouseout", move |_| onHoverLink("downplay"));
}

fn _getItemAlign(visualMapModel: &ComponentModel, api: &Api) -> Str {
    if visualMapModel.get("orient").is("vertical") {
        helper::getItemAlign(visualMapModel, api, inner(visualMapModel).itemSize.get())
    } else {
        // horizontal, most case left unless specifying right.
        let align = visualMapModel.get("align");
        if !align.truthy() || align.is("auto") {
            "left".into()
        } else {
            align.to_js_string().into()
        }
    }
}

fn _renderEndsText(
    visualMapModel: &ComponentModel, group: &El, text: &Value, itemSize: [f64; 2], showLabel: bool, itemAlign: &Str,
) {
    if !text.truthy() {
        return;
    }

    let itemGroup = Group::new();
    let textStyleModel = visualMapModel.getModel("textStyle");

    let specified = obj! {
        x: if showLabel {
            if *itemAlign == "right" {
                itemSize[0]
            } else {
                0.0
            }
        } else {
            itemSize[0] / 2.0
        },
        y: itemSize[1] / 2.0,
        verticalAlign: "middle",
        align: if showLabel { Value::from(itemAlign.clone()) } else { "center".into() },
        text: text.clone(),
    };
    itemGroup.add(&ZRText::new(createTextStyle(&textStyleModel, Some(&specified), &TextCommonParams::default(), false, false)));

    group.add(&itemGroup);
}

/// @return `(viewPieceList, endsText)` The order is the same as screen pixel order.
fn _getViewData(visualMapModel: &ComponentModel) -> (Vec<(VisualMappingPiece, usize)>, Value) {
    let mut viewPieceList: Vec<(VisualMappingPiece, usize)> =
        piecewiseModel::getPieceList(visualMapModel).into_iter().enumerate().map(|(index, piece)| (piece, index)).collect();
    let mut endsText = visualMapModel.get("text");

    // Consider orient and inverse.
    let horizontal = visualMapModel.get("orient").is("horizontal");
    let inverse = visualMapModel.get("inverse").truthy();

    // Order of model pieceList is always [low, ..., high]
    if if horizontal { inverse } else { !inverse } {
        viewPieceList.reverse();
    } else if endsText.truthy() {
        // Origin order of endsText is [high, low]
        endsText = endsText
            .as_array()
            .map(|endsText| {
                let mut endsText = endsText.to_vec();
                endsText.reverse();
                endsText
            })
            .into();
    }

    (viewPieceList, endsText)
}

fn _createItemSymbol(visualMapModel: &ComponentModel, group: &El, representValue: &Value, shapeParam: [f64; 4], silent: bool) {
    let itemSymbol = createSymbol(
        // symbol will be string
        &visualMapView::getControllerVisual(visualMapModel, representValue.clone(), "symbol", None, false).to_js_string(),
        shapeParam[0],
        shapeParam[1],
        shapeParam[2],
        shapeParam[3],
        // color will be string
        &visualMapView::getControllerVisual(visualMapModel, representValue.clone(), "color", None, false),
        false,
    );
    itemSymbol.silent.set(silent);
    group.add(&itemSymbol);
}

fn _onItemClick(visualMapModel: &Rc<ComponentModel>, api: &Api, uid: &Str, piece: &VisualMappingPiece) {
    let selectedMode = visualMapModel.get("selectedMode");
    if !selectedMode.truthy() {
        return;
    }
    let mut selected = visualMapModel.get("selected").as_object().cloned().unwrap_or_default();
    let newKey = piecewiseModel::getSelectedMapKey(visualMapModel, piece);

    if selectedMode.is("single") || selectedMode.as_bool() == Some(true) {
        selected.set(newKey.clone(), true);
        let keys: Vec<Str> = selected.keys().cloned().collect();
        for key in keys {
            let isNewKey = key == newKey;
            selected.set(key, isNewKey);
        }
    } else {
        let toggled = !selected.at(&newKey).truthy();
        selected.set(newKey, toggled);
    }

    api.dispatchAction(
        obj! {
            type: "selectDataRange",
            from: uid.clone(),
            visualMapId: visualMapModel.id.clone(),
            selected: selected,
        }
        .into(),
    );
}
