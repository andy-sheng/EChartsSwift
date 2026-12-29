// Ported from echarts/src/component/timeline/SliderTimelineView.ts — keep in sync with upstream
//! `TimelineAxis` is an `Axis` whose model is a timeline.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str, Value};
use zrender::contain::text::parsePercent;
use zrender::core::{matrix, platform, BoundingRect};
use zrender::graphic::shape::LineShape;
use zrender::graphic::{Group, Path, ZRText};
use zrender::element::Draggable;
use zrender::{El, ElementAnimateConfig};

use super::timelineModel::{getCurrentIndex, getPlayState, TimelineModelInner};
use crate::animation::basicTransition::parseEasing;
use crate::coord::axisHelper::createScaleByModel;
use crate::coord::axisNiceTicks::{scaleCalcNiceDirectly, ScaleCalcNiceMethodOpt};
use crate::coord::{Axis, AxisPosition};
use crate::core::{Api, ExtensionAPI};
use crate::label::labelStyle::{createTextStyle, TextCommonParams};
use crate::model::{ComponentModel, GlobalModel, Model};
use crate::scale::ScaleGetTicksOpt;
use crate::util::graphic::{applyTransform, createIcon};
use crate::util::innerStore::getECData;
use crate::util::layout::{getLayoutRect, getRefContainer};
use crate::util::number as numberUtil;
use crate::util::states::enableHoverEmphasis;
use crate::util::symbol::{createSymbol, normalizeSymbolOffset, normalizeSymbolSize, symbolPathSetColor};
use crate::view::{View, ViewHooks};

/// upstream: `labelDataIndexStore`
#[derive(Default)]
struct LabelDataIndexStore {
    dataIndex: Cell<f64>,
}

#[derive(Clone, Copy, PartialEq)]
enum LabelPosOpt {
    Number(f64),
    /// '+'
    Plus,
    /// '-', which is also what an unknown position is treated like
    Minus,
}

impl LabelPosOpt {
    fn isPositive(self) -> bool {
        match self {
            LabelPosOpt::Number(number) => number >= 0.0,
            LabelPosOpt::Plus => true,
            LabelPosOpt::Minus => false,
        }
    }
}

struct LayoutInfo {
    viewRect: BoundingRect,
    isVertical: bool,

    rotation: f64,
    labelRotation: f64,
    labelPosOpt: LabelPosOpt,
    labelAlign: Value,
    labelBaseline: Value,

    playPosition: Option<[f64; 2]>,
    prevBtnPosition: Option<[f64; 2]>,
    nextBtnPosition: Option<[f64; 2]>,
    axisExtent: [f64; 2],

    controlSize: f64,
}

/// Which index a click on a button or on a tick goes to
#[derive(Clone, Copy)]
enum NextIndex {
    /// An index, which is not an integer or too large for other axes than a category axis
    Index(f64),
    /// '+'
    Next,
    /// '-'
    Prev,
}

#[derive(Default)]
struct SliderTimelineViewState {
    uid: RefCell<Str>,
    api: RefCell<Option<Weak<dyn ExtensionAPI>>>,
    model: RefCell<Weak<ComponentModel>>,

    _axis: RefCell<Option<Rc<Axis>>>,

    /// A `platform::setTimeout` id; `0` is none.
    _timer: Cell<f64>,

    _currentPointer: RefCell<Option<El>>,

    _progressLine: RefCell<Option<El>>,

    _mainGroup: RefCell<Option<El>>,

    _tickSymbols: RefCell<Vec<El>>,
    _tickLabels: RefCell<Vec<El>>,
}

#[derive(Default)]
pub struct SliderTimelineView {
    state: Rc<SliderTimelineViewState>,
}

impl ViewHooks for SliderTimelineView {
    fn render(
        &self, this: &Rc<View>, timelineModel: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, api: &Api, _payload: &Value,
    ) {
        let state = &self.state;
        state.uid.replace(this.uid.clone());
        state.model.replace(Rc::downgrade(timelineModel));
        state.api.replace(Some(Rc::downgrade(api)));

        this.group.removeAll();

        if timelineModel.getIgnoreParent("show").truthy() {
            let layoutInfo = _layout(timelineModel, api);
            let mainGroup = Group::new();
            this.group.add(&mainGroup);
            state._mainGroup.replace(Some(mainGroup.clone()));
            let labelGroup = Group::new();
            this.group.add(&labelGroup);

            let axis = _createAxis(&layoutInfo, timelineModel);
            state._axis.replace(Some(axis.clone()));

            // upstream: `timelineModel.formatTooltip = …`
            timelineModel.inner::<TimelineModelInner>().axis.replace(Some(axis.clone()));

            state._renderAxisLine(&mainGroup, &axis, timelineModel);
            state._renderAxisTick(&mainGroup, &axis, timelineModel);
            state._renderControl(&layoutInfo, &mainGroup, timelineModel);
            state._renderCurrentPointer(&mainGroup, &axis, timelineModel);

            state._renderAxisLabel(&layoutInfo, &labelGroup, &axis, timelineModel);
            _position(&layoutInfo, &mainGroup, &labelGroup);
        }

        state._doPlayStop(timelineModel);

        state._updateTicksStatus(timelineModel);
    }

    fn remove(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        self.state._clearTimer();
        this.group.removeAll();
    }

    fn dispose(&self, _: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        self.state._clearTimer();
    }
}

fn _layout(timelineModel: &Rc<ComponentModel>, api: &Api) -> LayoutInfo {
    let labelPosOpt = timelineModel.get(["label", "position"]);
    let isVertical = timelineModel.get("orient").is("vertical");
    let viewRect = getViewRect(timelineModel, api);
    let parsedLabelPos = if labelPosOpt.is_nullish() || labelPosOpt.is("auto") {
        // Auto label offset.
        let isPlus = if isVertical {
            (viewRect.x + viewRect.width / 2.0) < api.getWidth() / 2.0
        } else {
            (viewRect.y + viewRect.height / 2.0) >= api.getHeight() / 2.0
        };
        if isPlus { LabelPosOpt::Plus } else { LabelPosOpt::Minus }
    } else if let Some(labelPosOpt) = labelPosOpt.as_str() {
        if labelPosOpt == (if isVertical { "right" } else { "bottom" }) { LabelPosOpt::Plus } else { LabelPosOpt::Minus }
    } else {
        // is number
        LabelPosOpt::Number(labelPosOpt.to_number())
    };

    let isPositive = parsedLabelPos.isPositive();
    let labelAlign = match (isVertical, isPositive) {
        (false, _) => "center",
        (true, true) => "left",
        (true, false) => "right",
    };

    let labelBaseline = match (isVertical, isPositive) {
        (false, true) => "top",
        (false, false) => "bottom",
        (true, _) => "middle",
    };

    // Position
    let mainLength = if isVertical { viewRect.height } else { viewRect.width };

    let controlModel = timelineModel.getModel("controlStyle");
    let showControl = controlModel.getIgnoreParent("show").truthy();
    let controlSize = if showControl { controlModel.get("itemSize").to_number() } else { 0.0 };
    let controlGap = if showControl { controlModel.get("itemGap").to_number() } else { 0.0 };
    let sizePlusGap = controlSize + controlGap;

    // Special label rotate.
    let mut labelRotation = timelineModel.get(["label", "rotate"]).or_falsy(0.0).to_number();
    labelRotation = labelRotation * PI / 180.0; // To radian.

    let (mut playPosition, mut prevBtnPosition, mut nextBtnPosition) = (None, None, None);
    let controlPosition = controlModel.getIgnoreParent("position");
    let showPlayBtn = showControl && controlModel.getIgnoreParent("showPlayBtn").truthy();
    let showPrevBtn = showControl && controlModel.getIgnoreParent("showPrevBtn").truthy();
    let showNextBtn = showControl && controlModel.getIgnoreParent("showNextBtn").truthy();
    let mut xLeft = 0.0;
    let mut xRight = mainLength;

    // position[0] means left, position[1] means middle.
    if controlPosition.is("left") || controlPosition.is("bottom") {
        if showPlayBtn {
            playPosition = Some([0.0, 0.0]);
            xLeft += sizePlusGap;
        }
        if showPrevBtn {
            prevBtnPosition = Some([xLeft, 0.0]);
            xLeft += sizePlusGap;
        }
    } else {
        // 'top' 'right'
        if showPlayBtn {
            playPosition = Some([xRight - controlSize, 0.0]);
            xRight -= sizePlusGap;
        }
        if showPrevBtn {
            prevBtnPosition = Some([0.0, 0.0]);
            xLeft += sizePlusGap;
        }
    }
    if showNextBtn {
        nextBtnPosition = Some([xRight - controlSize, 0.0]);
        xRight -= sizePlusGap;
    }
    let mut axisExtent = [xLeft, xRight];

    if timelineModel.get("inverse").truthy() {
        axisExtent.reverse();
    }

    LayoutInfo {
        viewRect,
        isVertical,

        rotation: if isVertical { PI / 2.0 } else { 0.0 },
        labelRotation,
        labelPosOpt: parsedLabelPos,
        labelAlign: timelineModel.get(["label", "align"]).or_falsy(labelAlign),
        labelBaseline: timelineModel
            .get(["label", "verticalAlign"])
            .or_falsy(timelineModel.get(["label", "baseline"]))
            .or_falsy(labelBaseline),

        // Based on mainGroup.
        playPosition,
        prevBtnPosition,
        nextBtnPosition,
        axisExtent,

        controlSize,
    }
}

fn _position(layoutInfo: &LayoutInfo, mainGroup: &El, labelGroup: &El) {
    // Position is be called finally, because bounding rect is needed for
    // adapt content to fill viewRect (auto adapt offset).

    // Timeline may be not all in the viewRect when 'offset' is specified
    // as a number, because it is more appropriate that label aligns at
    // 'offset' but not the other edge defined by viewRect.

    let mut viewRect = layoutInfo.viewRect;
    if layoutInfo.isVertical {
        // transform to horizontal, inverse rotate by left-top point.
        let mut m = matrix::create();
        let rotateOriginX = viewRect.x;
        let rotateOriginY = viewRect.y + viewRect.height;
        m = matrix::translate(&m, [-rotateOriginX, -rotateOriginY]);
        m = matrix::rotate(&m, -PI / 2.0, [0.0, 0.0]);
        m = matrix::translate(&m, [rotateOriginX, rotateOriginY]);
        viewRect.applyTransform(Some(&m));
    }

    // [[xmin, xmax], [ymin, ymax]]
    let getBound = |rect: BoundingRect| [[rect.x, rect.x + rect.width], [rect.y, rect.y + rect.height]];

    let viewBound = getBound(viewRect);
    let mainBound = getBound(mainGroup.getBoundingRect());
    let labelBound = getBound(labelGroup.getBoundingRect());

    let position = |group: &El| [group.tf().x, group.tf().y];
    let mut mainPosition = position(mainGroup);
    let mut labelsPosition = position(labelGroup);

    mainPosition[0] = viewBound[0][0];
    labelsPosition[0] = mainPosition[0];

    let toBound = |fromPos: &mut [f64; 2], from: [[f64; 2]; 2], to: [[f64; 2]; 2], dimIdx: usize, boundIdx: usize| {
        fromPos[dimIdx] += to[dimIdx][boundIdx] - from[dimIdx][boundIdx];
    };

    match layoutInfo.labelPosOpt {
        LabelPosOpt::Number(labelPosOpt) => {
            let mainBoundIdx = if labelPosOpt >= 0.0 { 0 } else { 1 };
            toBound(&mut mainPosition, mainBound, viewBound, 1, mainBoundIdx);
            labelsPosition[1] = mainPosition[1] + labelPosOpt;
        }
        // '+' or '-'
        labelPosOpt => {
            let mainBoundIdx = if labelPosOpt == LabelPosOpt::Plus { 0 } else { 1 };
            toBound(&mut mainPosition, mainBound, viewBound, 1, mainBoundIdx);
            toBound(&mut labelsPosition, labelBound, viewBound, 1, 1 - mainBoundIdx);
        }
    }

    for (targetGroup, [x, y]) in [(mainGroup, mainPosition), (labelGroup, labelsPosition)] {
        targetGroup.setPosition(x, y);
        let mut transform = targetGroup.tfMut();
        transform.rotation = layoutInfo.rotation;
        // upstream: `setOrigin`
        transform.originX = viewBound[0][0] - x;
        transform.originY = viewBound[1][0] - y;
    }
}

fn _createAxis(layoutInfo: &LayoutInfo, timelineModel: &Rc<ComponentModel>) -> Rc<Axis> {
    let data = timelineModel.getData();
    let axisType = match timelineModel.get("axisType").or_falsy(timelineModel.get("type")).as_str() {
        Some("category") => "category",
        Some("time") => "time",
        _ => "value",
    };

    let scale = createScaleByModel(timelineModel, axisType);

    // Customize scale. The `tickValue` is `dataIndex`.
    scale.customTicks.replace(Some((0..data.count()).map(|idx| data.get("value", idx)).collect()));

    let dataExtent = data.getDataExtent("value");
    scale.setExtent(dataExtent[0], dataExtent[1]);
    scaleCalcNiceDirectly(&scale, &ScaleCalcNiceMethodOpt { fixMinMax: [true, true], ..Default::default() });

    // upstream: `TimelineAxis.isHorizontal`
    let isHorizontal = timelineModel.get("orient").is("horizontal");
    let position = if isHorizontal { AxisPosition::Bottom } else { AxisPosition::Left };
    let axis = Rc::new(Axis::new2D("value", scale, layoutInfo.axisExtent, axisType, position));
    axis.setModel(timelineModel);

    axis
}

/// The index of an item. Upstream uses the value of a tick as the index, also if the axis is not a category axis. There is
/// usually no item with that index then.
///
/// Deviation: a data index is an integer here. So the `dataIndex` of an event of a tick at a negative or fractional value
/// (`axisType: 'value'`) is not that value, but the largest integer.
fn toIndex(tickValue: f64) -> usize {
    if tickValue >= 0.0 && tickValue.fract() == 0.0 { tickValue as usize } else { usize::MAX }
}

impl SliderTimelineViewState {
    fn _renderAxisLine(&self, group: &El, axis: &Axis, timelineModel: &ComponentModel) {
        let axisExtent = axis.getExtent();

        if !timelineModel.get(["lineStyle", "show"]).truthy() {
            return;
        }

        let line =
            Path::new(LineShape { x1: axisExtent[0].into(), x2: axisExtent[1].into(), ..Default::default() });
        let mut style = obj! { lineCap: "round" };
        style.extend(&timelineModel.getModel("lineStyle").getLineStyle(&[]));
        line.setStyle(&style);
        line.silent.set(true);
        line.z2.set(1.0);
        group.add(&line);

        let x2 = self._currentPointer.borrow().as_ref().map_or(axisExtent[0], |pointer| pointer.tf().x);
        let progressLine = Path::new(LineShape { x1: axisExtent[0].into(), x2: x2.into(), ..Default::default() });
        let mut style = obj! { lineCap: "round", lineWidth: line.style().at("lineWidth").clone() };
        style.defaults(&timelineModel.getModel(["progress", "lineStyle"]).getLineStyle(&[]));
        progressLine.setStyle(&style);
        progressLine.silent.set(true);
        progressLine.z2.set(1.0);
        group.add(&progressLine);
        self._progressLine.replace(Some(progressLine));
    }

    fn _renderAxisTick(self: &Rc<Self>, group: &El, axis: &Axis, timelineModel: &Rc<ComponentModel>) {
        let data = timelineModel.getData();
        // Show all ticks, despite ignoring strategy.
        let ticks = axis.scale.getTicks(ScaleGetTicksOpt::default());

        // The value is dataIndex, see the customized scale.
        let makeTick = |tickValue: f64| {
            let tickCoord = axis.dataToCoord(tickValue, false);
            let itemModel = data.getItemModel(toIndex(tickValue));
            let itemStyleModel = itemModel.getModel("itemStyle");
            let hoverStyleModel = itemModel.getModel(["emphasis", "itemStyle"]);
            let progressStyleModel = itemModel.getModel(["progress", "itemStyle"]);

            let symbolOpt = obj! {
                x: tickCoord,
                y: 0.0
            };
            let el = giveSymbol(&itemModel, &itemStyleModel, group, symbolOpt, None, &|_| {});
            self._onclick(&el, move |this| this._changeTimeline(NextIndex::Index(tickValue)));
            el.ensureState("emphasis", |state| state.set("style", hoverStyleModel.getItemStyle(&[], None)));
            el.ensureState("progress", |state| state.set("style", progressStyleModel.getItemStyle(&[], None)));

            enableHoverEmphasis(&el, &Value::Undefined, &Value::Undefined);

            let ecData = getECData(&el);
            let mut ecData = ecData.borrow_mut();
            if itemModel.get("tooltip").truthy() {
                ecData.dataIndex = Some(toIndex(tickValue));
                ecData.dataModel = Some(Rc::downgrade(timelineModel));
            } else {
                ecData.dataIndex = None;
                ecData.dataModel = None;
            }

            el
        };
        self._tickSymbols.replace(ticks.iter().map(|tick| makeTick(tick.value)).collect());
    }

    fn _renderAxisLabel(
        self: &Rc<Self>, layoutInfo: &LayoutInfo, group: &El, axis: &Rc<Axis>, timelineModel: &Rc<ComponentModel>,
    ) {
        let labelModel = axis.getLabelModel();

        if !labelModel.get("show").truthy() {
            return;
        }

        let data = timelineModel.getData();
        let labels = axis.getViewLabels(None);

        let mut tickLabels = Vec::new();

        for labelItem in labels.iter() {
            if labelItem.tick.offInterval {
                continue;
            }
            // The tickValue is dataIndex, see the customized scale.
            let dataIndex = labelItem.tick.value;

            let itemModel = data.getItemModel(toIndex(dataIndex));
            let normalLabelModel = itemModel.getModel("label");
            let hoverLabelModel = itemModel.getModel(["emphasis", "label"]);
            let progressLabelModel = itemModel.getModel(["progress", "label"]);

            let tickCoord = axis.dataToCoord(dataIndex, false);
            let common = TextCommonParams::default();
            let specified = obj! {
                text: labelItem.formattedLabel.clone(),
                align: layoutInfo.labelAlign.clone(),
                verticalAlign: layoutInfo.labelBaseline.clone()
            };
            let textEl = ZRText::new(createTextStyle(&normalLabelModel, Some(&specified), &common, false, false));
            textEl.attr(&obj! {
                x: tickCoord,
                y: 0.0,
                rotation: layoutInfo.labelRotation - layoutInfo.rotation
            });
            self._onclick(&textEl, move |this| this._changeTimeline(NextIndex::Index(dataIndex)));

            let styleOf = |model: &Model| createTextStyle(model, None, &common, false, false);
            textEl.ensureState("emphasis", |state| state.set("style", styleOf(&hoverLabelModel)));
            textEl.ensureState("progress", |state| state.set("style", styleOf(&progressLabelModel)));

            group.add(&textEl);
            enableHoverEmphasis(&textEl, &Value::Undefined, &Value::Undefined);

            textEl.inner::<LabelDataIndexStore>().dataIndex.set(dataIndex);

            tickLabels.push(textEl);
        }
        self._tickLabels.replace(tickLabels);
    }

    fn _renderControl(self: &Rc<Self>, layoutInfo: &LayoutInfo, group: &El, timelineModel: &ComponentModel) {
        let controlSize = layoutInfo.controlSize;
        let rotation = layoutInfo.rotation;

        let itemStyle = timelineModel.getModel("controlStyle").getItemStyle(&[], None);
        let hoverStyle = timelineModel.getModel(["emphasis", "controlStyle"]).getItemStyle(&[], None);
        let playState = getPlayState(timelineModel);
        let inverse = timelineModel.getIgnoreParent("inverse").truthy();

        let makeBtn = |position: Option<[f64; 2]>, iconName: &str, willRotate: bool| {
            let position = position?;
            let btnSize = timelineModel.get(["controlStyle", &*format!("{iconName}BtnSize")]);
            let iconSize = parsePercent(&btnSize.or(controlSize), controlSize);
            let rect = BoundingRect { x: 0.0, y: -iconSize / 2.0, width: iconSize, height: iconSize };
            let opts = obj! {
                x: position[0],
                y: position[1],
                originX: controlSize / 2.0,
                originY: 0.0,
                rotation: if willRotate { -rotation } else { 0.0 },
                rectHover: true
            };
            let btn = makeControlIcon(timelineModel, &format!("{iconName}Icon"), rect, &opts, &itemStyle)?;
            btn.ensureState("emphasis", |state| state.set("style", hoverStyle.clone()));
            group.add(&btn);
            enableHoverEmphasis(&btn, &Value::Undefined, &Value::Undefined);
            Some(btn)
        };

        if let Some(btn) = makeBtn(layoutInfo.nextBtnPosition, "next", false) {
            let nextIndex = if inverse { NextIndex::Prev } else { NextIndex::Next };
            self._onclick(&btn, move |this| this._changeTimeline(nextIndex));
        }
        if let Some(btn) = makeBtn(layoutInfo.prevBtnPosition, "prev", false) {
            let nextIndex = if inverse { NextIndex::Next } else { NextIndex::Prev };
            self._onclick(&btn, move |this| this._changeTimeline(nextIndex));
        }
        if let Some(btn) = makeBtn(layoutInfo.playPosition, if playState { "stop" } else { "play" }, true) {
            self._onclick(&btn, move |this| this._handlePlayClick(!playState));
        }
    }

    fn _renderCurrentPointer(self: &Rc<Self>, mainGroup: &El, axis: &Axis, timelineModel: &Rc<ComponentModel>) {
        let data = timelineModel.getData();
        let currentIndex = getCurrentIndex(timelineModel);
        let pointerModel = data.getItemModel(toIndex(currentIndex)).getModel("checkpointStyle");

        let progressLine = self._progressLine.borrow().clone();
        let oldPointer = self._currentPointer.borrow().clone();
        let isNew = oldPointer.is_none();
        let callback = |pointer: &El| {
            if isNew {
                pointer.draggable.set(Draggable::Yes);
                // (Upstream does it in `drift`, which gets the event there. `drag` comes with the same event.)
                pointer.onDrift.replace(Some(Rc::new(|_, _, _| {})));
                let this = Rc::downgrade(self);
                pointer.events.on("drag", move |e| {
                    if let Some(this) = this.upgrade() {
                        this._handlePointerDrag([e.offsetX, e.offsetY]);
                    }
                });
                let this = Rc::downgrade(self);
                pointer.events.on("dragend", move |e| {
                    if let Some(this) = this.upgrade() {
                        this._handlePointerDragend([e.offsetX, e.offsetY]);
                    }
                });
            }
            pointerMoveTo(pointer, progressLine.as_ref(), currentIndex, axis, timelineModel, isNew);
        };

        // Reuse when exists, for animation and drag.
        let pointer = giveSymbol(&pointerModel, &pointerModel, mainGroup, Object::new(), oldPointer, &callback);
        self._currentPointer.replace(Some(pointer));
    }

    /// upstream: `onclick: bind(method, this)`
    fn _onclick(self: &Rc<Self>, el: &El, method: impl Fn(&Self) + 'static) {
        let this = Rc::downgrade(self);
        el.events.on("click", move |_| {
            if let Some(this) = this.upgrade() {
                method(&this);
            }
        });
    }

    fn _dispatchAction(&self, mut payload: Object) {
        let api = self.api.borrow().as_ref().and_then(Weak::upgrade);
        if let Some(api) = api {
            payload.set("from", self.uid.borrow().clone());
            api.dispatchAction(payload.into());
        }
    }

    fn _handlePlayClick(&self, nextState: bool) {
        self._clearTimer();
        self._dispatchAction(obj! {
            type: "timelinePlayChange",
            playState: nextState
        });
    }

    fn _handlePointerDrag(&self, mousePos: [f64; 2]) {
        self._clearTimer();
        self._pointerChangeTimeline(mousePos, false);
    }

    fn _handlePointerDragend(&self, mousePos: [f64; 2]) {
        self._pointerChangeTimeline(mousePos, true);
    }

    fn _pointerChangeTimeline(&self, mousePos: [f64; 2], trigger: bool) {
        let (axis, model) = (self._axis.borrow().clone(), self.model.borrow().upgrade());
        let (Some(axis), Some(timelineModel)) = (axis, model) else { return };
        let mut toCoord = self._toAxisCoord(mousePos)[0];

        let mut axisExtent = axis.getExtent();
        numberUtil::asc(&mut axisExtent);

        if toCoord > axisExtent[1] {
            toCoord = axisExtent[1];
        }
        if toCoord < axisExtent[0] {
            toCoord = axisExtent[0];
        }

        if let Some(currentPointer) = &*self._currentPointer.borrow() {
            currentPointer.tfMut().x = toCoord;
            currentPointer.markRedraw();
        }

        if let Some(progressLine) = &*self._progressLine.borrow() {
            progressLine.setShapeValue("x2", toCoord);
        }

        let targetDataIndex = self._findNearestTick(&axis, &timelineModel, toCoord);

        if trigger
            || (targetDataIndex != Some(getCurrentIndex(&timelineModel)) && timelineModel.get("realtime").truthy())
        {
            // (Without any data there is no index, and nothing happens in the action.)
            if let Some(targetDataIndex) = targetDataIndex {
                self._changeTimeline(NextIndex::Index(targetDataIndex));
            }
        }
    }

    fn _doPlayStop(self: &Rc<Self>, timelineModel: &ComponentModel) {
        self._clearTimer();

        if getPlayState(timelineModel) {
            let this = Rc::downgrade(self);
            let playInterval = timelineModel.get("playInterval").to_number();
            self._timer.set(platform::setTimeout(
                move || {
                    let Some(this) = this.upgrade() else { return };
                    // Do not cache
                    let timelineModel = this.model.borrow().upgrade();
                    if let Some(timelineModel) = timelineModel {
                        let step = if timelineModel.getIgnoreParent("rewind").truthy() { -1.0 } else { 1.0 };
                        this._changeTimeline(NextIndex::Index(getCurrentIndex(&timelineModel) + step));
                    }
                },
                playInterval,
            ));
        }
    }

    fn _toAxisCoord(&self, vertex: [f64; 2]) -> [f64; 2] {
        let trans = self._mainGroup.borrow().as_ref().map_or_else(matrix::create, |group| group.getLocalTransform());
        applyTransform(vertex, &trans, true)
    }

    fn _findNearestTick(&self, axis: &Axis, timelineModel: &ComponentModel, axisCoord: f64) -> Option<f64> {
        let data = timelineModel.getData();
        let mut dist = f64::INFINITY;
        let mut targetDataIndex = None;

        for dataIndex in 0..data.count() {
            let coord = axis.dataToCoord(data.get("value", dataIndex), false);
            let d = (coord - axisCoord).abs();
            if d < dist {
                dist = d;
                targetDataIndex = Some(dataIndex as f64);
            }
        }

        targetDataIndex
    }

    fn _clearTimer(&self) {
        platform::clearTimeout(self._timer.replace(0.0));
    }

    fn _changeTimeline(&self, nextIndex: NextIndex) {
        let Some(model) = self.model.borrow().upgrade() else { return };
        let currentIndex = getCurrentIndex(&model);

        let nextIndex = match nextIndex {
            NextIndex::Index(nextIndex) => nextIndex,
            NextIndex::Next => currentIndex + 1.0,
            NextIndex::Prev => currentIndex - 1.0,
        };

        self._dispatchAction(obj! {
            type: "timelineChange",
            currentIndex: nextIndex
        });
    }

    fn _updateTicksStatus(&self, timelineModel: &ComponentModel) {
        let currentIndex = getCurrentIndex(timelineModel);
        let progress = Str::from("progress");

        for (i, tickSymbol) in self._tickSymbols.borrow().iter().enumerate() {
            tickSymbol.toggleState(&progress, (i as f64) < currentIndex);
        }
        for tickLabel in self._tickLabels.borrow().iter() {
            let dataIndex = tickLabel.inner::<LabelDataIndexStore>().dataIndex.get();
            tickLabel.toggleState(&progress, dataIndex <= currentIndex);
        }
    }
}

fn getViewRect(model: &ComponentModel, api: &Api) -> BoundingRect {
    getLayoutRect(&model.getBoxLayoutParams(), &getRefContainer(model, api), &model.get("padding")).rect
}

fn makeControlIcon(
    timelineModel: &ComponentModel, objPath: &str, rect: BoundingRect, opts: &Object, style: &Object,
) -> Option<El> {
    let icon = createIcon(&timelineModel.get(["controlStyle", objPath]).to_js_string(), opts, Some(rect))?;

    // TODO createIcon won't use style in opt.
    icon.setStyle(style);

    Some(icon)
}

/// Create symbol or update symbol
/// opt: basic position and event handlers
///
/// @param callback upstream: `onCreate` or `onUpdate`
fn giveSymbol(
    hostModel: &Model, itemStyleModel: &Model, group: &El, mut opt: Object, symbol: Option<El>, callback: &dyn Fn(&El),
) -> El {
    let color = itemStyleModel.get("color");

    let symbol = match symbol {
        None => {
            let symbolType = hostModel.get("symbol");
            let symbol = createSymbol(symbolType.as_str().unwrap_or(""), -1.0, -1.0, 2.0, 2.0, &color, false);
            symbol.setStyleValue("strokeNoScale", true);
            symbol
        }
        Some(symbol) => {
            symbolPathSetColor(&symbol, &color, &Value::Undefined);
            symbol
        }
    };
    group.add(&symbol); // Group may be new, also need to add.
    callback(&symbol);

    // Style
    let itemStyle = itemStyleModel.getItemStyle(&["color"], None);
    symbol.setStyle(&itemStyle);

    // Transform and events.
    opt.defaults(&obj! {
        rectHover: true,
        z2: 100.0
    });

    let symbolSize = normalizeSymbolSize(&hostModel.get("symbolSize"));

    opt.set("scaleX", symbolSize[0] / 2.0);
    opt.set("scaleY", symbolSize[1] / 2.0);

    if let Some(symbolOffset) = normalizeSymbolOffset(&hostModel.get("symbolOffset"), symbolSize) {
        opt.set("x", opt.at("x").clone().or(0.0).to_number() + symbolOffset[0]);
        opt.set("y", opt.at("y").clone().or(0.0).to_number() + symbolOffset[1]);
    }

    let symbolRotate = hostModel.get("symbolRotate");
    let rotation = symbolRotate.or_falsy(0.0).to_number() * PI / 180.0;
    opt.set("rotation", if rotation.is_nan() { 0.0 } else { rotation });

    symbol.attr(&opt);

    // FIXME
    // (1) When symbol.style.strokeNoScale is true and updateTransform is not performed,
    // getBoundingRect will return wrong result.
    // (This is supposed to be resolved in zrender, but it is a little difficult to
    // leverage performance and auto updateTransform)
    // (2) All of ancesters of symbol do not scale, so we can just updateTransform symbol.
    symbol.updateTransform();

    symbol
}

fn pointerMoveTo(
    pointer: &El, progressLine: Option<&El>, dataIndex: f64, axis: &Axis, timelineModel: &ComponentModel, noAnimation: bool,
) {
    if pointer.dragging.get() {
        return;
    }

    let pointerModel = timelineModel.getModel("checkpointStyle");
    let toCoord = axis.dataToCoord(timelineModel.getData().get("value", toIndex(dataIndex)), false);

    let pointerTarget = obj! {
        x: toCoord,
        y: 0.0
    };
    let progressTarget = obj! {
        shape: obj! { x2: toCoord }
    };
    if noAnimation || !pointerModel.getIgnoreParent("animation").truthy() {
        pointer.attr(&pointerTarget);
        if let Some(progressLine) = progressLine {
            progressLine.attr(&progressTarget);
        }
    } else {
        let animationCfg = ElementAnimateConfig {
            duration: pointerModel.getIgnoreParent("animationDuration").as_f64(),
            easing: parseEasing(&pointerModel.getIgnoreParent("animationEasing")),
            ..Default::default()
        };
        pointer.stopAnimation(None, true);
        pointer.animateTo(&pointerTarget, &animationCfg, None);
        if let Some(progressLine) = progressLine {
            progressLine.animateTo(&progressTarget, &animationCfg, None);
        }
    }
}
