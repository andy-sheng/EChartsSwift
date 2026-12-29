// Ported from echarts/src/component/visualMap/ContinuousView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::contain::text::parsePercent;
use zrender::core::jsMath;
use zrender::core::{BoundingRect, BoundingRectIntersectOpt, HandlerId, Point};
use zrender::element::Draggable;
use zrender::graphic::shape::{PolygonShape, RectShape};
use zrender::graphic::{Group, Path, ZRText};
use zrender::{El, Element, ElementAnimateConfig, ElementEvent};

use super::continuous_model as continuousModel;
use super::helper;
use super::visual_map_model as visualMapModel;
use super::visual_map_model::inner as modelInner;
use super::visual_map_view as visualMapView;
use crate::core::Api;
use crate::label::labelStyle::{createTextStyle, TextCommonParams};
use crate::model::{ComponentModel, GlobalModel};
use crate::util::event::findEventDispatcher;
use crate::util::graphic::{applyTransform, expandOrShrinkRect, getTransform, transformDirection};
use crate::util::innerStore::getECData;
use crate::util::model::compressBatches;
use crate::util::number::linearMap;
use crate::util::states::setAsHighDownDispatcher;
use crate::util::symbol::createSymbol;
use crate::view::{View, ViewHooks};
use crate::component::helper::sliderMove::{sliderMove, SliderHandleIndex};

// Arbitrary value
const HOVER_LINK_SIZE: f64 = 12.0;
const HOVER_LINK_OUT: f64 = 6.0;
/// Pixels to inflate handle label bounds when testing overlap (merge slightly before touching).
const HANDLE_LABEL_MERGE_MARGIN: f64 = 2.0;

/// upstream: `elInner(el).hdlIdx`
#[derive(Default)]
struct ElHdlIdx(Cell<Option<SliderHandleIndex>>);

fn elInner(el: &Element) -> Rc<ElHdlIdx> {
    el.inner::<ElHdlIdx>()
}

#[derive(Default)]
struct ShapeStorage {
    /// index 0 and 1
    handleThumbs: Vec<El>,
    handleLabelPoints: Vec<[f64; 2]>,
    handleLabels: Vec<El>,

    inRange: Option<El>,
    outOfRange: Option<El>,

    mainGroup: Option<El>,

    indicator: Option<El>,
    indicatorLabel: Option<El>,
    indicatorLabelPoint: [f64; 2],
}

struct BarVisual {
    barColor: Value,
    barPoints: Value,
    handlesColor: [Value; 2],
}

// Notice:
// Any "interval" should be by the order of [low, high].
// "handle0" (handleIndex === 0) maps to
// low data value: this._dataInterval[0] and has low coord.
// "handle1" (handleIndex === 1) maps to
// high data value: this._dataInterval[1] and has high coord.
// The logic of transform is implemented in this._createBarGroup.

/// The instance members of upstream's `ContinuousView`, on `view.inner`
#[derive(Default)]
struct ContinuousViewInner {
    shapes: RefCell<ShapeStorage>,
    dataInterval: Cell<[f64; 2]>,
    handleEnds: Cell<[f64; 2]>,
    orient: RefCell<Str>,
    useHandle: Cell<bool>,
    hoverLinkDataIndices: RefCell<Vec<Value>>,
    dragging: Cell<bool>,
    hovering: Cell<bool>,
    firstShowIndicator: Cell<bool>,
    /// upstream registers the methods bound once in `init` on the zr, which deduplicates;
    /// here the (mouseover, mouseout) handler ids are kept to the same effect.
    hoverLinkFromSeriesHandlers: Cell<Option<(HandlerId, HandlerId)>>,
}

fn inner(this: &View) -> Rc<ContinuousViewInner> {
    this.inner::<ContinuousViewInner>()
}

#[derive(Default)]
pub struct ContinuousView;

impl ViewHooks for ContinuousView {
    // `VisualMapView['render']` + `ContinuousView['doRender']`
    fn render(
        &self, this: &Rc<View>, model: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        if model.get("show").as_bool() == Some(false) {
            this.group.removeAll();
            return;
        }

        if !payload.get("type").is("selectDataRange") || !payload.get("from").is(&this.__id.borrow()) {
            _buildView(this, model, ecModel, api);
        }
    }

    fn dispose(&self, this: &Rc<View>, _ecModel: &Rc<GlobalModel>, api: &Api) {
        _clearHoverLinkFromSeries(this, api);
        if let Some(visualMapModel) = this.model() {
            _clearHoverLinkToSeries(this, &visualMapModel, api);
        }
    }
}

fn _buildView(this: &Rc<View>, visualMapModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api) {
    this.group.removeAll();

    let inner = inner(this);
    let thisGroup = &this.group;

    *inner.orient.borrow_mut() = visualMapModel.get("orient").to_js_string().into();
    inner.useHandle.set(visualMapModel.get("calculable").truthy());

    _resetInterval(this, visualMapModel);

    _renderBar(this, visualMapModel, api, thisGroup);

    let dataRangeText = visualMapModel.get("text");
    _renderEndsText(this, visualMapModel, thisGroup, &dataRangeText, 0);
    _renderEndsText(this, visualMapModel, thisGroup, &dataRangeText, 1);

    // Do this for background size calculation.
    _updateView(this, visualMapModel, true);

    // After updating view, inner shapes is built completely,
    // and then background can be rendered.
    visualMapView::renderBackground(visualMapModel, thisGroup);

    // Real update view
    _updateView(this, visualMapModel, false);

    _enableHoverLinkToSeries(this, api);
    _enableHoverLinkFromSeries(this, visualMapModel, ecModel, api);

    visualMapView::positionGroup(visualMapModel, api, thisGroup);
}

fn _renderEndsText(this: &Rc<View>, visualMapModel: &ComponentModel, group: &El, dataRangeText: &Value, endsIndex: usize) {
    if !dataRangeText.truthy() {
        return;
    }

    // Compatible with ec2, text[0] map to high value, text[1] map low value.
    let text = dataRangeText.at(1 - endsIndex);
    let text = if text.is_nullish() { String::new() } else { text.to_js_string() };

    let textGap = visualMapModel.get("textGap").to_number();
    let itemSize = modelInner(visualMapModel).itemSize.get();

    let barGroup = inner(this).shapes.borrow().mainGroup.clone().expect("built by _renderBar");
    let position = _applyTransform(
        this,
        [itemSize[0] / 2.0, if endsIndex == 0 { -textGap } else { itemSize[1] + textGap }],
        &barGroup,
        false,
        false,
    );
    let align = _applyTransformDir(this, if endsIndex == 0 { "bottom" } else { "top" }, &barGroup, false);
    let orient = inner(this).orient.borrow().clone();
    let textStyleModel = visualMapModel.getModel("textStyle");

    let specified = obj! {
        x: position[0],
        y: position[1],
        verticalAlign: textStyleModel
            .get("verticalAlign")
            .or_falsy(if orient == "horizontal" { "middle" } else { align }),
        align: textStyleModel.get("align").or_falsy(if orient == "horizontal" { align } else { "center" }),
        text: text,
    };
    group.add(&ZRText::new(createTextStyle(&textStyleModel, Some(&specified), &TextCommonParams::default(), false, false)));
}

fn _renderBar(this: &Rc<View>, visualMapModel: &Rc<ComponentModel>, api: &Api, targetGroup: &El) {
    let inner = inner(this);
    let itemSize = modelInner(visualMapModel).itemSize.get();
    let orient = inner.orient.borrow().clone();
    let useHandle = inner.useHandle.get();
    let itemAlign = helper::getItemAlign(visualMapModel, api, itemSize);
    let mainGroup = _createBarGroup(visualMapModel, &orient, &itemAlign);
    inner.shapes.borrow_mut().mainGroup = Some(mainGroup.clone());

    let gradientBarGroup = Group::new();
    mainGroup.add(&gradientBarGroup);

    // Bar
    let outOfRange = createPolygon(Value::Undefined);
    gradientBarGroup.add(&outOfRange);
    let inRange = createPolygon(if useHandle { getCursor(&orient).into() } else { Value::Null });
    gradientBarGroup.add(&inRange);
    {
        let mut shapes = inner.shapes.borrow_mut();
        shapes.outOfRange = Some(outOfRange);
        shapes.inRange = Some(inRange.clone());
    }
    _mountDrag(this, visualMapModel, api, &inRange, SliderHandleIndex::All);

    // A border radius clip.
    gradientBarGroup.setClipPath(&Path::new(RectShape {
        x: 0.0,
        y: 0.0,
        width: itemSize[0],
        height: itemSize[1],
        r: 3.0.into(),
    }));

    let textRect = visualMapModel.getModel("textStyle").getTextRect("国");
    let textSize = jsMath::max(textRect.width, textRect.height);

    // Handle
    if useHandle {
        {
            let mut shapes = inner.shapes.borrow_mut();
            shapes.handleThumbs = Vec::new();
            shapes.handleLabels = Vec::new();
            shapes.handleLabelPoints = Vec::new();
        }

        _createHandle(this, visualMapModel, api, &mainGroup, 0, itemSize, &orient);
        _createHandle(this, visualMapModel, api, &mainGroup, 1, itemSize, &orient);
    }

    _createIndicator(this, visualMapModel, &mainGroup, itemSize, textSize, &orient);

    targetGroup.add(&mainGroup);
}

fn _createHandle(
    this: &Rc<View>, visualMapModel: &Rc<ComponentModel>, api: &Api, mainGroup: &El, handleIndex: usize,
    itemSize: [f64; 2], orient: &Str,
) {
    let handleSize = parsePercent(&visualMapModel.get("handleSize"), itemSize[0]);
    let handleThumb = createSymbol(
        &visualMapModel.get("handleIcon").to_js_string(),
        -handleSize / 2.0,
        -handleSize / 2.0,
        handleSize,
        handleSize,
        &Value::Null,
        true,
    );
    let cursor = getCursor(orient);
    // upstream also sets `onmousemove: eventTool.stop`, preventing the screen from
    // sliding on mobile devices; nothing to stop here.
    handleThumb.attrKey("cursor", cursor.into());
    _mountDrag(this, visualMapModel, api, &handleThumb, SliderHandleIndex::Handle(handleIndex));
    handleThumb.tfMut().x = itemSize[0] / 2.0;

    handleThumb.useStyle(visualMapModel.getModel("handleStyle").getItemStyle(&[], None));
    handleThumb.setStyle(&obj! {
        strokeNoScale: true,
        strokeFirst: true,
    });
    let lineWidth = handleThumb.styleValue("lineWidth").to_number();
    handleThumb.setStyleValue("lineWidth", lineWidth * 2.0);

    handleThumb.ensureState("emphasis", |state| {
        state.set("style", visualMapModel.getModel(["emphasis", "handleStyle"]).getItemStyle(&[], None));
    });
    setAsHighDownDispatcher(&handleThumb, true);

    mainGroup.add(&handleThumb);

    // Text is always horizontal layout but should not be effected by
    // transform (orient/inverse). So label is built separately but not
    // use zrender/graphic/helper/RectText, and is located based on view
    // group (according to handleLabelPoint) but not barGroup.
    let textStyleModel = visualMapModel.getModel("textStyle");
    let handleLabel = ZRText::new(createTextStyle(
        &textStyleModel,
        Some(&obj! { x: 0.0, y: 0.0, text: "" }),
        &TextCommonParams::default(),
        false,
        false,
    ));
    // upstream also sets `onmousemove: eventTool.stop` for mobile devices.
    handleLabel.attrKey("cursor", cursor.into());
    _mountDrag(this, visualMapModel, api, &handleLabel, SliderHandleIndex::Handle(handleIndex));
    handleLabel.ensureState("blur", |state| {
        state.set("style", obj! { opacity: 0.1 });
    });
    *handleLabel.stateTransition.borrow_mut() = Some(ElementAnimateConfig { duration: Some(200.0), ..Default::default() });

    this.group.add(&handleLabel);

    let inner = inner(this);
    let mut shapes = inner.shapes.borrow_mut();
    // handleIndex is 0 then 1
    shapes.handleThumbs.push(handleThumb);
    shapes.handleLabelPoints.push([handleSize, 0.0]);
    shapes.handleLabels.push(handleLabel);
}

fn _createIndicator(
    this: &Rc<View>, visualMapModel: &Rc<ComponentModel>, mainGroup: &El, itemSize: [f64; 2], textSize: f64,
    orient: &Str,
) {
    let scale = parsePercent(&visualMapModel.get("indicatorSize"), itemSize[0]);
    let indicator = createSymbol(
        &visualMapModel.get("indicatorIcon").to_js_string(),
        -scale / 2.0,
        -scale / 2.0,
        scale,
        scale,
        &Value::Null,
        true,
    );
    indicator.attr(&obj! {
        cursor: "move",
        invisible: true,
        silent: true,
        x: itemSize[0] / 2.0,
    });
    let indicatorStyle = visualMapModel.getModel("indicatorStyle").getItemStyle(&[], None);
    if indicator.asPath().is_none() {
        // TODO other properties like x, y ?
        let mut style: Object = ["image", "x", "y", "width", "height"]
            .into_iter()
            .map(|key| (key, indicator.style().at(key).clone()))
            .collect();
        style.extend(&indicatorStyle);
        indicator.useStyle(style);
    } else {
        indicator.useStyle(indicatorStyle);
    }

    mainGroup.add(&indicator);

    let textStyleModel = visualMapModel.getModel("textStyle");
    let indicatorLabel = ZRText::new(createTextStyle(
        &textStyleModel,
        Some(&obj! { x: 0.0, y: 0.0, text: "" }),
        &TextCommonParams::default(),
        false,
        false,
    ));
    indicatorLabel.silent.set(true);
    indicatorLabel.invisible.set(true);
    this.group.add(&indicatorLabel);

    let indicatorLabelPoint =
        [(if *orient == "horizontal" { textSize / 2.0 } else { HOVER_LINK_OUT }) + itemSize[0] / 2.0, 0.0];

    let inner = inner(this);
    let mut shapes = inner.shapes.borrow_mut();
    shapes.indicator = Some(indicator);
    shapes.indicatorLabel = Some(indicatorLabel);
    shapes.indicatorLabelPoint = indicatorLabelPoint;

    inner.firstShowIndicator.set(true);
}

fn _mountDrag(
    this: &Rc<View>, visualMapModel: &Rc<ComponentModel>, api: &Api, el: &El, handleIndex: SliderHandleIndex,
) {
    el.draggable.set(Draggable::Yes);
    {
        let view = Rc::downgrade(this);
        let visualMapModel = visualMapModel.clone();
        let api = api.clone();
        *el.onDrift.borrow_mut() = Some(Rc::new(move |el, dx, dy| {
            if let Some(this) = view.upgrade() {
                _dragHandle(&this, &visualMapModel, &api, el, false, dx, dy);
            }
        }));
    }
    {
        let view = Rc::downgrade(this);
        let visualMapModel = visualMapModel.clone();
        let api = api.clone();
        let el = Rc::downgrade(el);
        el.upgrade().expect("just created").events.on("dragend", move |_| {
            if let (Some(this), Some(el)) = (view.upgrade(), el.upgrade()) {
                // dx is the event when isEnd. It's not used.
                _dragHandle(&this, &visualMapModel, &api, &el, true, 0.0, 0.0);
            }
        });
    }
    elInner(el).0.set(Some(handleIndex));
}

fn _dragHandle(
    this: &Rc<View>, visualMapModel: &Rc<ComponentModel>, api: &Api, sourceEl: &El, isEnd: bool, dx: f64, dy: f64,
) {
    let inner = inner(this);
    if !inner.useHandle.get() {
        return;
    }

    let Some(handleIndex) = elInner(sourceEl).0.get() else { return };

    inner.dragging.set(!isEnd);

    if !isEnd {
        // Transform dx, dy to bar coordination.
        let mainGroup = inner.shapes.borrow().mainGroup.clone().expect("built by _renderBar");
        let vertex = _applyTransform(this, [dx, dy], &mainGroup, true, false);
        _updateInterval(this, visualMapModel, handleIndex, vertex[1]);

        _hideIndicator(this, api);
        // Considering realtime, update view should be executed
        // before dispatch action.
        _updateView(this, visualMapModel, false);
    }

    // dragEnd do not dispatch action when realtime.
    if isEnd != visualMapModel.get("realtime").truthy() {
        let dataInterval = inner.dataInterval.get();
        api.dispatchAction(
            obj! {
                type: "selectDataRange",
                from: this.__id.borrow().clone(),
                visualMapId: visualMapModel.id.clone(),
                selected: vec![dataInterval[0], dataInterval[1]],
            }
            .into(),
        );
    }

    if isEnd {
        if !inner.hovering.get() {
            _clearHoverLinkToSeries(this, visualMapModel, api);
        }
    } else if useHoverLinkOnHandle(visualMapModel) {
        let handleEnds = inner.handleEnds.get();
        let hoverPos = match handleIndex {
            SliderHandleIndex::All => (handleEnds[0] + handleEnds[1]) / 2.0,
            SliderHandleIndex::Handle(handleIndex) => handleEnds[handleIndex],
        };
        _doHoverLinkToSeries(this, visualMapModel, api, hoverPos, false);
    }
}

fn _resetInterval(this: &Rc<View>, visualMapModel: &Rc<ComponentModel>) {
    let inner = inner(this);

    let dataInterval = continuousModel::getSelected(visualMapModel);
    inner.dataInterval.set(dataInterval);
    let dataExtent = visualMapModel::getExtent(visualMapModel);
    let sizeExtent = [0.0, modelInner(visualMapModel).itemSize.get()[1]];

    inner.handleEnds.set([
        linearMap(dataInterval[0], dataExtent, sizeExtent, true),
        linearMap(dataInterval[1], dataExtent, sizeExtent, true),
    ]);
}

/// @param handleIndex 0 or 1 or 'all'
fn _updateInterval(this: &Rc<View>, visualMapModel: &ComponentModel, handleIndex: SliderHandleIndex, delta: f64) {
    let delta = if delta.is_nan() { 0.0 } else { delta }; // upstream: `delta || 0`
    let inner = inner(this);
    let mut handleEnds = inner.handleEnds.get();
    let sizeExtent = [0.0, modelInner(visualMapModel).itemSize.get()[1]];

    sliderMove(
        delta,
        &mut handleEnds,
        sizeExtent,
        handleIndex,
        // cross is forbidden
        Some(0.0),
        None,
    );
    inner.handleEnds.set(handleEnds);

    let dataExtent = visualMapModel::getExtent(visualMapModel);
    // Update data interval.
    inner.dataInterval.set([
        linearMap(handleEnds[0], sizeExtent, dataExtent, true),
        linearMap(handleEnds[1], sizeExtent, dataExtent, true),
    ]);
}

fn _updateView(this: &Rc<View>, visualMapModel: &Rc<ComponentModel>, forSketch: bool) {
    let inner = inner(this);
    let dataExtent = visualMapModel::getExtent(visualMapModel);

    let outOfRangeHandleEnds = [0.0, modelInner(visualMapModel).itemSize.get()[1]];
    let inRangeHandleEnds = if forSketch { outOfRangeHandleEnds } else { inner.handleEnds.get() };

    let visualInRange =
        _createBarVisual(visualMapModel, inner.dataInterval.get(), dataExtent, inRangeHandleEnds, "inRange");
    let visualOutOfRange =
        _createBarVisual(visualMapModel, dataExtent, dataExtent, outOfRangeHandleEnds, "outOfRange");

    let (inRange, outOfRange) = {
        let shapes = inner.shapes.borrow();
        (shapes.inRange.clone().expect("built by _renderBar"), shapes.outOfRange.clone().expect("built by _renderBar"))
    };
    inRange.setStyleValue("fill", visualInRange.barColor.clone());
    inRange.setShapeValue("points", visualInRange.barPoints.clone());
    outOfRange.setStyleValue("fill", visualOutOfRange.barColor);
    outOfRange.setShapeValue("points", visualOutOfRange.barPoints);

    _updateHandle(this, visualMapModel, inRangeHandleEnds, &visualInRange);
}

fn _createBarVisual(
    visualMapModel: &ComponentModel, dataInterval: [f64; 2], _dataExtent: [f64; 2], handleEnds: [f64; 2],
    forceState: &'static str,
) -> BarVisual {
    // upstream: `opts = {forceState, convertOpacityToAlpha: true}`
    let colorStops = _makeColorGradient(visualMapModel, dataInterval, Some(forceState));

    let symbolSizes = [
        visualMapView::getControllerVisual(visualMapModel, dataInterval[0], "symbolSize", Some(forceState), true)
            .to_number(),
        visualMapView::getControllerVisual(visualMapModel, dataInterval[1], "symbolSize", Some(forceState), true)
            .to_number(),
    ];
    let barPoints = _createBarPoints(visualMapModel, handleEnds, symbolSizes);

    BarVisual {
        // upstream: `new LinearGradient(0, 0, 0, 1, colorStops)`
        barColor: obj! {
            type: "linear",
            x: 0.0,
            y: 0.0,
            x2: 0.0,
            y2: 1.0,
            colorStops: colorStops.clone(),
            global: false,
        }
        .into(),
        barPoints,
        handlesColor: [
            colorStops[0].get("color").clone(),
            colorStops[colorStops.len() - 1].get("color").clone(),
        ],
    }
}

fn _makeColorGradient(visualMapModel: &ComponentModel, dataInterval: [f64; 2], forceState: Option<&str>) -> Vec<Value> {
    // Considering colorHue, which is not linear, so we have to sample
    // to calculate gradient color stops, but not only calculate head
    // and tail.
    let sampleNumber = 100; // Arbitrary value.
    let mut colorStops: Vec<Value> = Vec::new();
    let step = (dataInterval[1] - dataInterval[0]) / sampleNumber as f64;

    colorStops.push(
        obj! {
            color: visualMapView::getControllerVisual(visualMapModel, dataInterval[0], "color", forceState, true),
            offset: 0.0,
        }
        .into(),
    );

    for i in 1..sampleNumber {
        let currValue = dataInterval[0] + step * i as f64;
        if currValue > dataInterval[1] {
            break;
        }
        colorStops.push(
            obj! {
                color: visualMapView::getControllerVisual(visualMapModel, currValue, "color", forceState, true),
                offset: i as f64 / sampleNumber as f64,
            }
            .into(),
        );
    }

    colorStops.push(
        obj! {
            color: visualMapView::getControllerVisual(visualMapModel, dataInterval[1], "color", forceState, true),
            offset: 1.0,
        }
        .into(),
    );

    colorStops
}

fn _createBarPoints(visualMapModel: &ComponentModel, handleEnds: [f64; 2], symbolSizes: [f64; 2]) -> Value {
    let itemSize = modelInner(visualMapModel).itemSize.get();

    vec![
        Value::from(vec![itemSize[0] - symbolSizes[0], handleEnds[0]]),
        Value::from(vec![itemSize[0], handleEnds[0]]),
        Value::from(vec![itemSize[0], handleEnds[1]]),
        Value::from(vec![itemSize[0] - symbolSizes[1], handleEnds[1]]),
    ]
    .into()
}

fn _createBarGroup(visualMapModel: &ComponentModel, orient: &Str, itemAlign: &Str) -> El {
    let isVertical = *orient == "vertical";
    let isItemAlignButtom = *itemAlign == "bottom";
    let isItemAlignLeft = *itemAlign == "left";
    let inverse = visualMapModel.get("inverse").truthy();

    let group = Group::new();
    group.attr(&if !isVertical && !inverse {
        obj! { scaleX: if isItemAlignButtom { 1.0 } else { -1.0 }, rotation: PI / 2.0 }
    } else if !isVertical && inverse {
        obj! { scaleX: if isItemAlignButtom { -1.0 } else { 1.0 }, rotation: -PI / 2.0 }
    } else if isVertical && !inverse {
        obj! { scaleX: if isItemAlignLeft { 1.0 } else { -1.0 }, scaleY: -1.0 }
    } else {
        // isVertical && inverse
        obj! { scaleX: if isItemAlignLeft { 1.0 } else { -1.0 } }
    });
    group
}

fn _updateHandle(this: &Rc<View>, visualMapModel: &ComponentModel, handleEnds: [f64; 2], visualInRange: &BarVisual) {
    let inner = inner(this);
    if !inner.useHandle.get() {
        return;
    }

    let (handleThumbs, handleLabels, handleLabelPoints, barGroup) = {
        let shapes = inner.shapes.borrow();
        (
            shapes.handleThumbs.clone(),
            shapes.handleLabels.clone(),
            shapes.handleLabelPoints.clone(),
            shapes.mainGroup.clone().expect("built by _renderBar"),
        )
    };
    let itemSize = modelInner(visualMapModel).itemSize.get();
    let dataExtent = visualMapModel::getExtent(visualMapModel);
    let align = _applyTransformDir(this, "left", &barGroup, false);
    let isVertical = *inner.orient.borrow() == "vertical";
    let mut textPosPair = [Point::new(0.0, 0.0); 2];
    let mut textRectPair = [BoundingRect::new(0.0, 0.0, 0.0, 0.0); 2];

    for handleIndex in 0..2 {
        let handleThumb = &handleThumbs[handleIndex];
        handleThumb.setStyleValue("fill", visualInRange.handlesColor[handleIndex].clone());
        handleThumb.tfMut().y = handleEnds[handleIndex];

        let val = linearMap(handleEnds[handleIndex], [0.0, itemSize[1]], dataExtent, true);
        let symbolSize = visualMapView::getControllerVisual(visualMapModel, val, "symbolSize", None, false).to_number();

        {
            let mut transformable = handleThumb.tfMut();
            transformable.scaleX = symbolSize / itemSize[0];
            transformable.scaleY = transformable.scaleX;
            transformable.x = itemSize[0] - symbolSize / 2.0;
        }

        // Update handle label position.
        let mut textPoint =
            applyTransform(handleLabelPoints[handleIndex], &getTransform(handleThumb, Some(&this.group)), false);

        if !isVertical {
            // If visualMap controls symbol size, an additional offset needs to be added to labels to avoid collision at minimum size.
            // Offset reaches value of 0 at "maximum" position, so maximum position is not altered at all.
            let minimumOffset = if align == "left" || align == "top" {
                (itemSize[0] - symbolSize) / 2.0
            } else {
                (itemSize[0] - symbolSize) / -2.0
            };

            textPoint[1] += minimumOffset;
        }

        handleLabels[handleIndex].setStyle(&obj! {
            x: textPoint[0],
            y: textPoint[1],
            text: visualMapModel::formatValueText(
                visualMapModel,
                &inner.dataInterval.get()[handleIndex].into(),
                false,
                ["<", ">"],
            ),
            verticalAlign: "middle",
            align: if isVertical {
                Value::from(_applyTransformDir(this, "left", &barGroup, false))
            } else {
                "center".into()
            },
        });
        // May be updated if previously overlapped.
        elInner(&handleLabels[handleIndex]).0.set(Some(SliderHandleIndex::Handle(handleIndex)));

        textPosPair[handleIndex] = Point::new(textPoint[0], textPoint[1]);
        textRectPair[handleIndex] = handleLabels[handleIndex].getBoundingRect();
        expandOrShrinkRect(&mut textRectPair[handleIndex], [HANDLE_LABEL_MERGE_MARGIN; 4], false, true, [0.0, 0.0]);
    }

    let mut mtv = Point::new(0.0, 0.0);
    let directionVec = _applyTransform(this, [0.0, 1.0], &barGroup, false, false);
    let labelsOverlap = BoundingRect::intersect(
        &textRectPair[0],
        &textRectPair[1],
        Some(&mut mtv),
        &BoundingRectIntersectOpt {
            direction: Some(directionVec[1].atan2(directionVec[0])),
            bidirectional: Some(false),
            ..Default::default()
        },
        None,
    );
    if labelsOverlap {
        let textPos0 = textPosPair[0].scaleAndAdd(mtv, -0.5);
        let textPos1 = textPosPair[1].scaleAndAdd(mtv, 0.5);
        handleLabels[0].setStyle(&obj! { x: textPos0.x, y: textPos0.y });
        handleLabels[1].setStyle(&obj! { x: textPos1.x, y: textPos1.y });
        // When two handles are too close, the bar is difficult to hit, so dragging in
        // 'all' mode becomes hard to trigger. Therefore, we provide another way for
        // that -- switch labels dragging to 'all' mode.
        elInner(&handleLabels[0]).0.set(Some(SliderHandleIndex::All));
        elInner(&handleLabels[1]).0.set(Some(SliderHandleIndex::All));
    }
}

fn _showIndicator(
    this: &Rc<View>, visualMapModel: &Rc<ComponentModel>, api: &Api, cursorValue: f64, textValue: f64,
    rangeSymbol: Option<&str>, _halfHoverLinkSize: Option<f64>,
) {
    let inner = inner(this);
    let dataExtent = visualMapModel::getExtent(visualMapModel);
    let itemSize = modelInner(visualMapModel).itemSize.get();
    let sizeExtent = [0.0, itemSize[1]];

    let (indicator, indicatorLabel, indicatorLabelPoint, mainGroup, handleLabels) = {
        let shapes = inner.shapes.borrow();
        let Some(indicator) = shapes.indicator.clone() else { return };
        (
            indicator,
            shapes.indicatorLabel.clone().expect("built with the indicator"),
            shapes.indicatorLabelPoint,
            shapes.mainGroup.clone().expect("built by _renderBar"),
            shapes.handleLabels.clone(),
        )
    };

    indicator.attrKey("invisible", false.into());

    // upstream: `opts = {convertOpacityToAlpha: true}`
    let color = visualMapView::getControllerVisual(visualMapModel, cursorValue, "color", None, true);
    let symbolSize = visualMapView::getControllerVisual(visualMapModel, cursorValue, "symbolSize", None, false).to_number();
    let y = linearMap(cursorValue, dataExtent, sizeExtent, true);
    let x = itemSize[0] - symbolSize / 2.0;

    let oldIndicatorPos = [indicator.tf().x, indicator.tf().y];
    // Update handle label position.
    {
        let mut transformable = indicator.tfMut();
        transformable.y = y;
        transformable.x = x;
    }
    let textPoint = applyTransform(indicatorLabelPoint, &getTransform(&indicator, Some(&this.group)), false);

    indicatorLabel.attrKey("invisible", false.into());
    let align = _applyTransformDir(this, "left", &mainGroup, false);
    let isHorizontal = *inner.orient.borrow() == "horizontal";
    indicatorLabel.setStyle(&obj! {
        text: format!(
            "{}{}",
            rangeSymbol.unwrap_or(""),
            visualMapModel::formatValueText(visualMapModel, &textValue.into(), false, ["<", ">"])
        ),
        verticalAlign: if isHorizontal { align } else { "middle" },
        align: if isHorizontal { "center" } else { align },
    });

    let indicatorNewProps = obj! {
        x: x,
        y: y,
        style: obj! { fill: color },
    };
    let labelNewProps = obj! {
        style: obj! { x: textPoint[0], y: textPoint[1] },
    };

    if visualMapModel.ecModel().isAnimationEnabled() && !inner.firstShowIndicator.get() {
        let animationCfg = ElementAnimateConfig {
            duration: Some(100.0),
            easing: Some("cubicInOut".into()),
            additive: true,
            ..Default::default()
        };
        {
            let mut transformable = indicator.tfMut();
            transformable.x = oldIndicatorPos[0];
            transformable.y = oldIndicatorPos[1];
        }
        indicator.animateTo(&indicatorNewProps, &animationCfg, None);
        indicatorLabel.animateTo(&labelNewProps, &animationCfg, None);
    } else {
        indicator.attr(&indicatorNewProps);
        indicatorLabel.attr(&labelNewProps);
    }

    inner.firstShowIndicator.set(false);

    for handleLabel in &handleLabels {
        // Fade out handle labels.
        // NOTE: Must use api enter/leave on emphasis/blur/select state. Or the global states manager will change it.
        api.enterBlur(handleLabel);
    }
}

fn _enableHoverLinkToSeries(this: &Rc<View>, api: &Api) {
    let mainGroup = inner(this).shapes.borrow().mainGroup.clone().expect("built by _renderBar");

    {
        let view = Rc::downgrade(this);
        let api = api.clone();
        mainGroup.events.on("mousemove", move |e| {
            let Some(this) = view.upgrade() else { return };
            let inner = inner(&this);
            inner.hovering.set(true);

            if !inner.dragging.get() {
                let Some(visualMapModel) = this.model() else { return };
                let itemSize = modelInner(&visualMapModel).itemSize.get();
                let mainGroup = inner.shapes.borrow().mainGroup.clone().expect("built by _renderBar");
                let mut pos = _applyTransform(&this, [e.offsetX, e.offsetY], &mainGroup, true, true);
                // For hover link show when hover handle, which might be
                // below or upper than sizeExtent.
                pos[1] = jsMath::min(jsMath::max(0.0, pos[1]), itemSize[1]);
                _doHoverLinkToSeries(&this, &visualMapModel, &api, pos[1], 0.0 <= pos[0] && pos[0] <= itemSize[0]);
            }
        });
    }

    {
        let view = Rc::downgrade(this);
        let api = api.clone();
        mainGroup.events.on("mouseout", move |_| {
            // When mouse is out of handle, hoverLink still need
            // to be displayed when realtime is set as false.
            let Some(this) = view.upgrade() else { return };
            let inner = inner(&this);
            inner.hovering.set(false);
            if !inner.dragging.get() {
                if let Some(visualMapModel) = this.model() {
                    _clearHoverLinkToSeries(&this, &visualMapModel, &api);
                }
            }
        });
    }
}

fn _enableHoverLinkFromSeries(this: &Rc<View>, visualMapModel: &ComponentModel, ecModel: &Rc<GlobalModel>, api: &Api) {
    let inner = inner(this);

    if visualMapModel.get("hoverLink").truthy() {
        if inner.hoverLinkFromSeriesHandlers.get().is_none() {
            let zr = api.getZr();
            let mouseoverId = {
                let view = Rc::downgrade(this);
                let ecModel = ecModel.clone();
                let api = api.clone();
                zr.handler.events.on("mouseover", move |e| {
                    if let Some(this) = view.upgrade() {
                        _hoverLinkFromSeriesMouseOver(&this, &ecModel, &api, e);
                    }
                })
            };
            let mouseoutId = {
                let view = Rc::downgrade(this);
                let api = api.clone();
                zr.handler.events.on("mouseout", move |_| {
                    if let Some(this) = view.upgrade() {
                        _hideIndicator(&this, &api);
                    }
                })
            };
            inner.hoverLinkFromSeriesHandlers.set(Some((mouseoverId, mouseoutId)));
        }
    } else {
        _clearHoverLinkFromSeries(this, api);
    }
}

fn _doHoverLinkToSeries(
    this: &Rc<View>, visualMapModel: &Rc<ComponentModel>, api: &Api, cursorPos: f64, hoverOnBar: bool,
) {
    let inner = inner(this);
    let itemSize = modelInner(visualMapModel).itemSize.get();

    if !visualMapModel.get("hoverLink").truthy() {
        return;
    }

    let sizeExtent = [0.0, itemSize[1]];
    let dataExtent = visualMapModel::getExtent(visualMapModel);

    // For hover link show when hover handle, which might be below or upper than sizeExtent.
    let cursorPos = jsMath::min(jsMath::max(sizeExtent[0], cursorPos), sizeExtent[1]);

    let halfHoverLinkSize = getHalfHoverLinkSize(visualMapModel, dataExtent, sizeExtent);
    let hoverRange = [cursorPos - halfHoverLinkSize, cursorPos + halfHoverLinkSize];
    let cursorValue = linearMap(cursorPos, sizeExtent, dataExtent, true);
    let mut valueRange = [
        linearMap(hoverRange[0], sizeExtent, dataExtent, true),
        linearMap(hoverRange[1], sizeExtent, dataExtent, true),
    ];
    // Consider data range is out of visualMap range, see test/visualMap-continuous.html,
    // where china and india has very large population.
    if hoverRange[0] < sizeExtent[0] {
        valueRange[0] = f64::NEG_INFINITY;
    }
    if hoverRange[1] > sizeExtent[1] {
        valueRange[1] = f64::INFINITY;
    }

    // Do not show indicator when mouse is over handle,
    // otherwise labels overlap, especially when dragging.
    if hoverOnBar {
        if valueRange[0] == f64::NEG_INFINITY {
            _showIndicator(this, visualMapModel, api, cursorValue, valueRange[1], Some("< "), Some(halfHoverLinkSize));
        } else if valueRange[1] == f64::INFINITY {
            _showIndicator(this, visualMapModel, api, cursorValue, valueRange[0], Some("> "), Some(halfHoverLinkSize));
        } else {
            _showIndicator(this, visualMapModel, api, cursorValue, cursorValue, Some("≈ "), Some(halfHoverLinkSize));
        }
    }

    // When realtime is set as false, handles, which are in barGroup,
    // also trigger hoverLink, which help user to realize where they
    // focus on when dragging. (see test/heatmap-large.html)
    // When realtime is set as true, highlight will not show when hover
    // handle, because the label on handle, which displays a exact value
    // but not range, might mislead users.
    let oldBatch = inner.hoverLinkDataIndices.borrow().clone();
    let mut newBatch: Vec<Value> = Vec::new();
    if hoverOnBar || useHoverLinkOnHandle(visualMapModel) {
        newBatch = continuousModel::findTargetDataIndices(visualMapModel, valueRange);
        *inner.hoverLinkDataIndices.borrow_mut() = newBatch.clone();
    }

    let [toDownplay, toHighlight] = compressBatches(&oldBatch, &newBatch);

    _dispatchHighDown(api, "downplay", helper::makeHighDownBatch(toDownplay, visualMapModel));
    _dispatchHighDown(api, "highlight", helper::makeHighDownBatch(toHighlight, visualMapModel));
}

fn _hoverLinkFromSeriesMouseOver(this: &Rc<View>, ecModel: &GlobalModel, api: &Api, e: &ElementEvent) {
    let ecData = RefCell::new(None);

    findEventDispatcher(
        e.target.as_ref(),
        |target| {
            let currECData = getECData(target);
            let found = currECData.borrow().dataIndex.is_some();
            if found {
                *ecData.borrow_mut() = Some(currECData.borrow().clone());
            }
            found
        },
        true,
    );

    let Some(ecData) = ecData.into_inner() else { return };

    let Some(seriesIndex) = ecData.seriesIndex else { return };
    let Some(dataModel) = ecModel.getSeriesByIndex(seriesIndex) else { return };

    let Some(visualMapModel) = this.model() else { return };
    if !visualMapModel::isTargetSeries(&visualMapModel, &dataModel) {
        return;
    }

    let data = dataModel.getDataOf(ecData.dataType.as_deref());
    let Some(dimIndex) = visualMapModel::getDataDimensionIndex(&visualMapModel, &data) else { return };
    let value = data.getStore().get(dimIndex, ecData.dataIndex.expect("found by dataIndex"));

    if !value.is_nan() {
        _showIndicator(this, &visualMapModel, api, value, value, None, None);
    }
}

fn _hideIndicator(this: &Rc<View>, api: &Api) {
    let inner = inner(this);
    let (indicator, indicatorLabel, handleLabels) = {
        let shapes = inner.shapes.borrow();
        (shapes.indicator.clone(), shapes.indicatorLabel.clone(), shapes.handleLabels.clone())
    };
    if let Some(indicator) = indicator {
        indicator.attrKey("invisible", true.into());
    }
    if let Some(indicatorLabel) = indicatorLabel {
        indicatorLabel.attrKey("invisible", true.into());
    }

    for handleLabel in &handleLabels {
        // Fade out handle labels.
        // NOTE: Must use api enter/leave on emphasis/blur/select state. Or the global states manager will change it.
        api.leaveBlur(handleLabel);
    }
}

fn _clearHoverLinkToSeries(this: &Rc<View>, visualMapModel: &ComponentModel, api: &Api) {
    _hideIndicator(this, api);

    let indices = std::mem::take(&mut *inner(this).hoverLinkDataIndices.borrow_mut());
    _dispatchHighDown(api, "downplay", helper::makeHighDownBatch(indices, visualMapModel));
}

fn _clearHoverLinkFromSeries(this: &Rc<View>, api: &Api) {
    _hideIndicator(this, api);

    if let Some((mouseoverId, mouseoutId)) = inner(this).hoverLinkFromSeriesHandlers.take() {
        let zr = api.getZr();
        zr.handler.events.off(None, Some(mouseoverId));
        zr.handler.events.off(None, Some(mouseoutId));
    }
}

fn _applyTransform(this: &Rc<View>, vertex: [f64; 2], element: &El, inverse: bool, global: bool) -> [f64; 2] {
    let transform = getTransform(element, if global { None } else { Some(&this.group) });
    applyTransform(vertex, &transform, inverse)
}

fn _applyTransformDir(this: &Rc<View>, vertex: &str, element: &El, inverse: bool) -> &'static str {
    let transform = getTransform(element, Some(&this.group));
    transformDirection(vertex, &transform, inverse)
}

// TODO: TYPE more specified payload types.
fn _dispatchHighDown(api: &Api, type_: &'static str, batch: Vec<Value>) {
    if !batch.is_empty() {
        api.dispatchAction(obj! { type: type_, batch: batch }.into());
    }
}

fn createPolygon(cursor: Value) -> El {
    let polygon = Path::new(PolygonShape::default());
    // upstream also sets `onmousemove: eventTool.stop`, preventing the screen from
    // sliding on mobile devices; nothing to stop here.
    polygon.attrKey("cursor", cursor);
    polygon
}

fn getHalfHoverLinkSize(visualMapModel: &ComponentModel, dataExtent: [f64; 2], sizeExtent: [f64; 2]) -> f64 {
    let mut halfHoverLinkSize = HOVER_LINK_SIZE / 2.0;
    let hoverLinkDataSize = visualMapModel.get("hoverLinkDataSize");
    if hoverLinkDataSize.truthy() {
        halfHoverLinkSize = linearMap(hoverLinkDataSize.to_number(), dataExtent, sizeExtent, true) / 2.0;
    }
    halfHoverLinkSize
}

fn useHoverLinkOnHandle(visualMapModel: &ComponentModel) -> bool {
    let hoverLinkOnHandle = visualMapModel.get("hoverLinkOnHandle");
    if hoverLinkOnHandle.is_nullish() {
        visualMapModel.get("realtime").truthy()
    } else {
        hoverLinkOnHandle.truthy()
    }
}

fn getCursor(orient: &Str) -> &'static str {
    if *orient == "vertical" {
        "ns-resize"
    } else {
        "ew-resize"
    }
}
