// Ported from echarts/src/component/tooltip/TooltipView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str, Value};
use zrender::core::platform;
use zrender::core::{jsMath, BoundingRect};
use zrender::graphic::shape::RectShape;
use zrender::graphic::Path;
use zrender::El;

use super::helper::shouldTooltipConfine;
use super::tooltipMarkup::{buildTooltipMarkup, TooltipMarkupFragment, TooltipMarkupSection, TooltipMarkupStyleCreator};
use super::{TooltipContent, TooltipHTMLContent, TooltipRichContent};
use crate::component::axisPointer::findPointFromSeries::findPointFromSeries;
use crate::component::axisPointer::modelHelper::CoordSysAxesInfoStore;
use crate::component::axisPointer::{globalListener, viewHelper as axisPointerViewHelper};
use crate::coord::axisHelper;
use crate::core::{Api, ExtensionAPI};
use crate::data::indexToValue;
use crate::model::mixin::normalizeTooltipFormatResult;
use crate::model::{ComponentModel, GlobalModel, Model};
use crate::scale::ScaleTick;
use crate::util::event::findEventDispatcher;
use crate::util::format::{convertToColorString, encodeHTML, formatTpl};
use crate::util::innerStore::{getECData, TooltipConfig};
use crate::util::layout::getLayoutRect;
use crate::util::model::{getTooltipRenderMode, preParseFinder, queryReferringComponents, QueryReferringOpt};
use crate::util::number::parsePercent;
use crate::util::time::format as timeFormat;
use crate::util::types::getECElement;
use crate::view::{View, ViewHooks};

thread_local! {
    /// upstream: a module-level shared element.
    static PROXY_RECT: El = Path::new(RectShape { x: -1.0, y: -1.0, width: 2.0, height: 2.0, ..Default::default() });
}

fn proxyRect() -> El {
    PROXY_RECT.with(El::clone)
}

/// upstream: `Math.random() + ''`
fn randomTicket() -> Str {
    jsvalue::num_to_string(platform::random()).into()
}

/// upstream: `TryShowParams`
#[derive(Default)]
struct TryShowParams {
    target: Option<El>,

    offsetX: Value,
    offsetY: Value,

    /// Used for axis trigger.
    dataByCoordSys: Value,

    tooltipOption: Value,

    position: Value,
    /// If `position` is not set in payload nor option, use it.
    positionDefault: Value,
}

pub struct TooltipView {
    state: Rc<TooltipViewState>,
}

impl TooltipView {
    #[allow(clippy::new_without_default)]
    pub fn new() -> TooltipView {
        let state = Rc::new(TooltipViewState {
            this: RefCell::new(Weak::new()),
            uid: RefCell::default(),
            _renderMode: RefCell::default(),
            _tooltipModel: RefCell::default(),
            _ecModel: RefCell::default(),
            _api: RefCell::default(),
            _tooltipContent: RefCell::default(),
            _refreshUpdateTimeout: Cell::new(0.0),
            _lastX: RefCell::default(),
            _lastY: RefCell::default(),
            _ticket: RefCell::default(),
            _showTimout: Cell::new(0.0),
            _lastDataByCoordSys: RefCell::default(),
            _cbParamsList: RefCell::default(),
        });
        state.this.replace(Rc::downgrade(&state));
        TooltipView { state }
    }
}

impl ViewHooks for TooltipView {
    fn init(&self, this: &Rc<View>, ecModel: &Rc<GlobalModel>, api: &Api) {
        self.state.uid.replace(this.uid.clone());

        // (upstream returns early in a node environment or without a DOM; a native host always renders.)

        let tooltipModel = ecModel.getComponent("tooltip", None);
        let renderMode = getTooltipRenderMode(&tooltipModel.map_or(Value::Undefined, |model| model.get("renderMode")));
        self.state._renderMode.replace(renderMode.clone());

        let content: Rc<dyn TooltipContent> =
            if &*renderMode == "richText" { TooltipRichContent::new(api) } else { TooltipHTMLContent::new(api) };
        self.state._tooltipContent.replace(Some(content));
    }

    fn render(&self, this: &Rc<View>, tooltipModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, _payload: &Value) {
        let state = &self.state;

        // Reset
        this.group.removeAll();

        state._tooltipModel.replace(Some(tooltipModel.clone()));

        state._ecModel.replace(Some(ecModel.clone()));

        state._api.replace(Some(Rc::downgrade(api)));

        let tooltipContent = state._tooltipContent.borrow().clone().expect("`init` created the content");
        tooltipContent.update(&tooltipModel.model);
        tooltipContent.setEnterable(tooltipModel.get("enterable").truthy());

        state._initGlobalListener();

        state._keepShow();

        // upstream throttles `_updatePosition` in 50ms if there is a transition in the HTML render mode, because the
        // transition of a `<div>` is laggy in some browsers. Here it is one of the animations of the canvas.
    }

    fn callMethod(
        &self,
        _this: &Rc<View>,
        method: &str,
        model: &Rc<ComponentModel>,
        ecModel: &Rc<GlobalModel>,
        api: &Api,
        payload: &Value,
    ) {
        match method {
            "manuallyShowTip" => self.state.manuallyShowTip(model, ecModel, api, payload),
            "manuallyHideTip" => self.state.manuallyHideTip(model, ecModel, api, payload),
            _ => {}
        }
    }

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, api: &Api) {
        // (upstream returns early in a node environment or without a DOM.)
        // (`_updatePosition` is never throttled here, there is no throttle to clear.)
        let state = &self.state;
        if let Some(tooltipContent) = state._tooltipContent.take() {
            tooltipContent.dispose();
        }
        globalListener::unregister("itemTooltip", api);

        state._tooltipModel.replace(None);
        state._lastDataByCoordSys.replace(Value::Null);
        state._cbParamsList.replace(None);
    }
}

struct TooltipViewState {
    /// The view knows itself for its timers and listeners.
    this: RefCell<Weak<TooltipViewState>>,

    uid: RefCell<Str>,

    /// `html` or `richText`
    _renderMode: RefCell<Str>,

    _tooltipModel: RefCell<Option<Rc<ComponentModel>>>,

    _ecModel: RefCell<Option<Rc<GlobalModel>>>,

    _api: RefCell<Option<Weak<dyn ExtensionAPI>>>,

    _tooltipContent: RefCell<Option<Rc<dyn TooltipContent>>>,

    /// A `platform::setTimeout` id; `0` is none.
    _refreshUpdateTimeout: Cell<f64>,

    _lastX: RefCell<Value>,
    _lastY: RefCell<Value>,

    _ticket: RefCell<Str>,

    /// A `platform::setTimeout` id; `0` is none.
    _showTimout: Cell<f64>,

    _lastDataByCoordSys: RefCell<Value>,
    _cbParamsList: RefCell<Option<Vec<Object>>>,
}

impl TooltipViewState {
    fn api(&self) -> Option<Api> {
        self._api.borrow().as_ref().and_then(Weak::upgrade)
    }

    fn content(&self) -> Rc<dyn TooltipContent> {
        self._tooltipContent.borrow().clone().expect("`init` created the content")
    }

    fn _initGlobalListener(&self) {
        let tooltipModel = self._tooltipModel.borrow().clone().expect("`render` set it");
        let triggerOn = tooltipModel.get("triggerOn").to_js_string();

        let Some(api) = self.api() else { return };
        let this = self.this.borrow().clone();
        globalListener::register(
            "itemTooltip",
            &api,
            Some(Rc::new(move |currTrigger: &str, e, dispatchAction: &Value| {
                let Some(this) = this.upgrade() else { return };
                // If 'none', it is not controlled by mouse totally.
                if triggerOn != "none" {
                    if triggerOn.contains(currTrigger) {
                        this._tryShow(
                            TryShowParams {
                                target: e.and_then(|e: &zrender::ElementEvent| e.target.clone()),
                                offsetX: e.map(|e| e.offsetX).into(),
                                offsetY: e.map(|e| e.offsetY).into(),
                                ..TryShowParams::default()
                            },
                            dispatchAction,
                        );
                    } else if currTrigger == "leave" {
                        this._hide(dispatchAction);
                    }
                }
            })),
        );
    }

    fn _keepShow(&self) {
        let tooltipModel = self._tooltipModel.borrow().clone().expect("`render` set it");
        let triggerOn = tooltipModel.get("triggerOn");

        if !tooltipModel.get("trigger").is("axis") {
            // _lastDataByCoordSys and _cbParamsList are used for axis tooltip only.
            self._lastDataByCoordSys.replace(Value::Null);
            self._cbParamsList.replace(None);
        }

        // Try to keep the tooltip show when refreshing
        if !self._lastX.borrow().is_nullish()
            && !self._lastY.borrow().is_nullish()
            // When user is willing to control tooltip totally using API,
            // self.manuallyShowTip({x, y}) might cause tooltip hide,
            // which is not expected.
            && !triggerOn.is("none")
            && !triggerOn.is("click")
        {
            let this = self.this.borrow().clone();
            platform::clearTimeout(self._refreshUpdateTimeout.replace(0.0));
            self._refreshUpdateTimeout.set(platform::setTimeout(
                move || {
                    let Some(this) = this.upgrade() else { return };
                    let (Some(tooltipModel), Some(ecModel), Some(api)) =
                        (this._tooltipModel.borrow().clone(), this._ecModel.borrow().clone(), this.api())
                    else {
                        return;
                    };
                    // Show tip next tick after other charts are rendered
                    // In case highlight action has wrong result
                    // FIXME
                    if !api.isDisposed() {
                        let payload: Value = obj! {
                            x: this._lastX.borrow().clone(),
                            y: this._lastY.borrow().clone(),
                            dataByCoordSys: this._lastDataByCoordSys.borrow().clone()
                        }
                        .into();
                        this.manuallyShowTip(&tooltipModel, &ecModel, &api, &payload);
                    }
                },
                0.0,
            ));
        }
    }

    /// Show tip manually by
    /// dispatchAction({
    ///     type: 'showTip',
    ///     x: 10,
    ///     y: 10
    /// });
    /// Or
    /// dispatchAction({
    ///      type: 'showTip',
    ///      seriesIndex: 0,
    ///      dataIndex or dataIndexInside or name
    /// });
    ///
    ///  TODO Batch
    fn manuallyShowTip(&self, tooltipModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
        if payload.get("from").is(&self.uid.borrow()) {
            return;
        }

        let dispatchAction = makeDispatchAction(payload, api);

        // Reset ticket
        self._ticket.replace(Str::default());

        // When triggered from axisPointer.
        let dataByCoordSys = payload.get("dataByCoordSys");

        let cmptRef = findComponentReference(payload, ecModel, api);

        if let Some(cmptRef) = cmptRef {
            let mut rect = cmptRef.el.getBoundingRect();
            rect.applyTransform(cmptRef.el.transform().as_ref());
            self._tryShow(
                TryShowParams {
                    offsetX: (rect.x + rect.width / 2.0).into(),
                    offsetY: (rect.y + rect.height / 2.0).into(),
                    target: Some(cmptRef.el),
                    position: payload.get("position").clone(),
                    // When manully trigger, the mouse is not on the el, so we'd better to
                    // position tooltip on the bottom of the el and display arrow is possible.
                    positionDefault: "bottom".into(),
                    ..TryShowParams::default()
                },
                &dispatchAction,
            );
        } else if payload.get("tooltip").truthy() && !payload.get("x").is_nullish() && !payload.get("y").is_nullish() {
            let el = proxyRect();
            el.setProp("x", payload.get("x").clone());
            el.setProp("y", payload.get("y").clone());
            el.update();
            let tooltip = payload.get("tooltip");
            getECData(&el).borrow_mut().tooltipConfig = Some(TooltipConfig {
                name: Str::default(), // upstream: null
                // upstream keeps a plain string and converts it in `_showComponentItemTooltip`;
                // the Rust `TooltipConfig::option` is an object, so convert it up front.
                option: match tooltip.as_str() {
                    Some(content) => obj! {
                        content: content.to_owned(),
                        // Fixed formatter
                        formatter: content.to_owned(),
                        // when `tooltipConfig.option` is a string rather than an object,
                        // we can't know if the content needs to be encoded
                        // for the sake of security, encode it by default.
                        encodeHTMLContent: true
                    },
                    None => tooltip.as_object().cloned().unwrap_or_default(),
                },
            });
            // Manually show tooltip while view is not using zrender elements.
            self._tryShow(
                TryShowParams {
                    offsetX: payload.get("x").clone(),
                    offsetY: payload.get("y").clone(),
                    target: Some(el),
                    ..TryShowParams::default()
                },
                &dispatchAction,
            );
        } else if dataByCoordSys.truthy() {
            self._tryShow(
                TryShowParams {
                    offsetX: payload.get("x").clone(),
                    offsetY: payload.get("y").clone(),
                    position: payload.get("position").clone(),
                    dataByCoordSys: dataByCoordSys.clone(),
                    tooltipOption: payload.get("tooltipOption").clone(),
                    ..TryShowParams::default()
                },
                &dispatchAction,
            );
        } else if !payload.get("seriesIndex").is_nullish() {
            if self._manuallyAxisShowTip(tooltipModel, ecModel, api, payload) {
                return;
            }

            let pointInfo = findPointFromSeries(payload, ecModel);
            let cx = pointInfo.point.first().copied();
            let cy = pointInfo.point.get(1).copied();
            if let (Some(cx), Some(cy)) = (cx, cy) {
                self._tryShow(
                    TryShowParams {
                        offsetX: cx.into(),
                        offsetY: cy.into(),
                        target: pointInfo.el,
                        position: payload.get("position").clone(),
                        // When manully trigger, the mouse is not on the el, so we'd better to
                        // position tooltip on the bottom of the el and display arrow is possible.
                        positionDefault: "bottom".into(),
                        ..TryShowParams::default()
                    },
                    &dispatchAction,
                );
            }
        } else if !payload.get("x").is_nullish() && !payload.get("y").is_nullish() {
            // FIXME
            // should wrap dispatchAction like `axisPointer/globalListener` ?
            api.dispatchAction(
                obj! {
                    type: "updateAxisPointer",
                    x: payload.get("x").clone(),
                    y: payload.get("y").clone()
                }
                .into(),
            );

            self._tryShow(
                TryShowParams {
                    offsetX: payload.get("x").clone(),
                    offsetY: payload.get("y").clone(),
                    position: payload.get("position").clone(),
                    target: api
                        .getZr()
                        .handler
                        .findHover(payload.get("x").to_number(), payload.get("y").to_number(), None)
                        .target,
                    ..TryShowParams::default()
                },
                &dispatchAction,
            );
        }
    }

    fn manuallyHideTip(&self, _tooltipModel: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
        if let Some(tooltipModel) = &*self._tooltipModel.borrow() {
            self.content().hideLater(tooltipModel.get("hideDelay").to_number());
        }

        self._lastX.replace(Value::Null);
        self._lastY.replace(Value::Null);
        self._lastDataByCoordSys.replace(Value::Null);
        self._cbParamsList.replace(None);

        if !payload.get("from").is(&self.uid.borrow()) {
            self._hide(&makeDispatchAction(payload, api));
        }
    }

    // Be compatible with previous design, that is, when tooltip.type is 'axis' and
    // dispatchAction 'showTip' with seriesIndex and dataIndex will trigger axis pointer
    // and tooltip.
    fn _manuallyAxisShowTip(
        &self,
        tooltipModel: &Rc<ComponentModel>,
        ecModel: &Rc<GlobalModel>,
        api: &Api,
        payload: &Value,
    ) -> bool {
        let seriesIndex = payload.get("seriesIndex");
        let dataIndex = payload.get("dataIndex");
        let coordSysAxesInfo = ecModel
            .getComponent("axisPointer", None)
            .and_then(|axisPointer| axisPointer.inner::<CoordSysAxesInfoStore>().coordSysAxesInfo.borrow().clone());

        if seriesIndex.is_nullish() || dataIndex.is_nullish() || coordSysAxesInfo.is_none() {
            return false;
        }

        let Some(seriesModel) = ecModel.getSeriesByIndex(seriesIndex.to_number() as usize) else {
            return false;
        };

        let data = seriesModel.getData();
        let tooltipCascadedModel = buildTooltipModel(
            &[
                Some(TooltipModelOptionCascade::Model(data.getItemModel(dataIndex.to_number() as usize))),
                Some(TooltipModelOptionCascade::Model(seriesModel.model.clone())),
                seriesModel
                    .coordinateSystem()
                    .and_then(|coordSys| coordSys.model())
                    .map(|model| TooltipModelOptionCascade::Model(model.model.clone())),
            ],
            tooltipModel,
            None,
        );

        if !tooltipCascadedModel.get("trigger").is("axis") {
            return false;
        }

        api.dispatchAction(
            obj! {
                type: "updateAxisPointer",
                seriesIndex: seriesIndex.clone(),
                dataIndex: dataIndex.clone(),
                position: payload.get("position").clone()
            }
            .into(),
        );

        true
    }

    fn _tryShow(&self, e: TryShowParams, dispatchAction: &Value) {
        let el = e.target.clone();
        if self._tooltipModel.borrow().is_none() {
            return;
        }

        // Save mouse x, mouse y. So we can try to keep showing the tip if chart is refreshed
        self._lastX.replace(e.offsetX.clone());
        self._lastY.replace(e.offsetY.clone());

        let dataByCoordSys = &e.dataByCoordSys;
        if dataByCoordSys.as_array().is_some_and(|dataByCoordSys| !dataByCoordSys.is_empty()) {
            self._showAxisTooltip(dataByCoordSys.clone(), e);
        } else if let Some(el) = el {
            if getECData(&el).borrow().ssrType == Some("legend") {
                // Don't trigger tooltip for legend tooltip item
                return;
            }
            self._lastDataByCoordSys.replace(Value::Null);
            self._cbParamsList.replace(None);

            let seriesDispatcher: RefCell<Option<El>> = RefCell::new(None);
            let cmptDispatcher: RefCell<Option<El>> = RefCell::new(None);
            findEventDispatcher(
                Some(&el),
                |target| {
                    if getECElement(target).tooltipDisabled.get() {
                        seriesDispatcher.replace(None);
                        cmptDispatcher.replace(None);
                        return true;
                    }
                    if seriesDispatcher.borrow().is_some() || cmptDispatcher.borrow().is_some() {
                        return false;
                    }
                    // Always show item tooltip if mouse is on the element with dataIndex
                    if getECData(target).borrow().dataIndex.is_some() {
                        seriesDispatcher.replace(Some(target.clone()));
                    }
                    // Tooltip provided directly. Like legend.
                    else if getECData(target).borrow().tooltipConfig.is_some() {
                        cmptDispatcher.replace(Some(target.clone()));
                    }
                    false
                },
                true,
            );

            if let Some(seriesDispatcher) = seriesDispatcher.into_inner() {
                self._showSeriesItemTooltip(e, &seriesDispatcher, dispatchAction);
            } else if let Some(cmptDispatcher) = cmptDispatcher.into_inner() {
                self._showComponentItemTooltip(e, &cmptDispatcher, dispatchAction);
            } else {
                self._hide(dispatchAction);
            }
        } else {
            self._lastDataByCoordSys.replace(Value::Null);
            self._cbParamsList.replace(None);
            self._hide(dispatchAction);
        }
    }

    fn _showOrMove(&self, tooltipModel: &Model, cb: impl FnOnce(&TooltipViewState) + 'static) {
        // showDelay is used in this case: tooltip.enterable is set
        // as true. User intent to move mouse into tooltip and click
        // something. `showDelay` makes it easier to enter the content
        // but tooltip do not move immediately.
        let delay = tooltipModel.get("showDelay").to_number();
        platform::clearTimeout(self._showTimout.replace(0.0));
        if delay > 0.0 {
            let this = self.this.borrow().clone();
            self._showTimout.set(platform::setTimeout(
                move || {
                    if let Some(this) = this.upgrade() {
                        cb(&this);
                    }
                },
                delay,
            ));
        } else {
            cb(self);
        }
    }

    fn _showAxisTooltip(&self, dataByCoordSys: Value, e: TryShowParams) {
        let ecModel = self._ecModel.borrow().clone().expect("`render` set it");
        let globalTooltipModel = self._tooltipModel.borrow().clone().expect("checked in `_tryShow`");
        let point = [e.offsetX.to_number(), e.offsetY.to_number()];
        let singleTooltipModel =
            buildTooltipModel(&[Some(TooltipModelOptionCascade::Option(e.tooltipOption.clone()))], &globalTooltipModel, None);
        let renderMode = &*self._renderMode.borrow().clone();
        let mut cbParamsList: Vec<Object> = Vec::new();
        let mut articleMarkup = TooltipMarkupSection { noHeader: true, ..TooltipMarkupSection::default() };
        // Only for legacy: `Serise['formatTooltip']` returns a string.
        let mut markupTextArrLegacy: Vec<Str> = Vec::new();
        let markupStyleCreator = TooltipMarkupStyleCreator::new();

        for itemCoordSys in dataByCoordSys.as_array().map_or(&[][..], |list| list) {
            for axisItem in itemCoordSys.get("dataByAxis").as_array().map_or(&[][..], |list| list) {
                let axisModel =
                    ecModel.getComponent(&format!("{}Axis", axisItem.get("axisDim").to_js_string()), Some(axisItem.get("axisIndex").to_number() as usize));
                let axisValue = axisItem.get("value");
                let (Some(axisModel), false) = (axisModel, axisValue.is_nullish()) else {
                    continue;
                };
                let Some(axis) = axisModel.axis() else { continue };
                let axisValueParsed = axis.scale.parse(axisValue);
                // FIXME: when using `tooltip.trigger: 'axis'`, the precision of the axis value displayed in tooltip
                //  should match the original series values rather than using the default strategy in Interval.ts
                //  (getPrecision(interval) + 2); otherwise it may cause confusion.
                let axisValueLabel = axisPointerViewHelper::getValueLabel(
                    axisValue,
                    &axis,
                    &ecModel,
                    axisItem.get("seriesDataIndices").as_array().map_or(&[][..], |list| list),
                    &axisPointerViewHelper::GetValueLabelOpt {
                        precision: axisItem.get("valueLabelOpt").get("precision").clone(),
                        formatter: axisItem.get("valueLabelOpt").get("formatter").clone(),
                    },
                );
                let mut axisSectionMarkup = TooltipMarkupSection {
                    header: axisValueLabel.clone().into(),
                    noHeader: axisValueLabel.trim().is_empty(),
                    sortBlocks: true,
                    ..TooltipMarkupSection::default()
                };

                for idxItem in axisItem.get("seriesDataIndices").as_array().map_or(&[][..], |list| list) {
                    let Some(series) = ecModel.getSeriesByIndex(idxItem.get("seriesIndex").to_number() as usize) else {
                        continue;
                    };
                    let dataIndex = idxItem.get("dataIndexInside").to_number() as usize;
                    let mut cbParams = series.getDataParams(dataIndex, None);
                    // Can't find data.
                    if cbParams.at("dataIndex").to_number() < 0.0 {
                        continue;
                    }

                    cbParams.set("axisDim", axisItem.get("axisDim").clone());
                    cbParams.set("axisIndex", axisItem.get("axisIndex").clone());
                    cbParams.set("axisType", axisItem.get("axisType").clone());
                    cbParams.set("axisId", axisItem.get("axisId").clone());
                    cbParams.set("axisValue", axisHelper::getAxisRawValue(&axis, &ScaleTick::new(axisValueParsed)));
                    cbParams.set("axisValueLabel", axisValueLabel.clone());
                    // Pre-create marker style for makers. Users can assemble richText
                    // text in `formatter` callback and use those markers style.
                    let marker = markupStyleCreator.makeTooltipMarker(
                        &"item".into(),
                        &convertToColorString(cbParams.at("color"), None),
                        renderMode,
                    );
                    cbParams.set("marker", marker);

                    let seriesTooltipResult = normalizeTooltipFormatResult(series.formatTooltip(dataIndex, true, None));
                    if let Some(frag) = seriesTooltipResult.frag {
                        let valueFormatter =
                            buildTooltipModel(&[Some(TooltipModelOptionCascade::Model(series.model.clone()))], &globalTooltipModel, None)
                                .get("valueFormatter");
                        axisSectionMarkup.blocks.push(if valueFormatter.truthy() {
                            frag.withValueFormatter(&valueFormatter)
                        } else {
                            frag
                        });
                    }
                    if let Some(text) = seriesTooltipResult.text {
                        markupTextArrLegacy.push(text);
                    }
                    cbParamsList.push(cbParams);
                }

                articleMarkup.blocks.push(TooltipMarkupFragment::Section(axisSectionMarkup));
            }
        }

        // In most cases, the second axis is displays upper on the first one.
        // So we reverse it to look better.
        articleMarkup.blocks.reverse();
        markupTextArrLegacy.reverse();

        let positionExpr = e.position.clone();
        let orderMode = singleTooltipModel.get("order");

        let builtMarkupText = buildTooltipMarkup(
            Some(&TooltipMarkupFragment::Section(articleMarkup)),
            &markupStyleCreator,
            renderMode,
            &orderMode,
            ecModel.get("useUTC").truthy(),
            &singleTooltipModel.get("textStyle"),
        );
        if let Some(builtMarkupText) = builtMarkupText {
            markupTextArrLegacy.insert(0, builtMarkupText.into());
        }
        let blockBreak = if renderMode == "richText" { "\n\n" } else { "<br/>" };
        let allMarkupText = markupTextArrLegacy.iter().map(|text| &**text).collect::<Vec<&str>>().join(blockBreak);

        let cbParamsListValue: Value = cbParamsList.iter().cloned().map(Value::from).collect::<Vec<Value>>().into();
        self._showOrMove(&singleTooltipModel.clone(), move |this| {
            if this._updateContentNotChangedOnAxis(&dataByCoordSys, cbParamsList) {
                this._updatePosition(
                    &singleTooltipModel,
                    &positionExpr,
                    point[0],
                    point[1],
                    &this.content(),
                    &cbParamsListValue,
                    None,
                );
            } else {
                this._showTooltipContent(
                    &singleTooltipModel,
                    &allMarkupText.into(),
                    &cbParamsListValue,
                    randomTicket(),
                    point[0],
                    point[1],
                    &positionExpr,
                    None,
                    &markupStyleCreator,
                );
            }
        });

        // Do not trigger events here, because this branch only be entered
        // from dispatchAction.
    }

    fn _showSeriesItemTooltip(&self, e: TryShowParams, dispatcher: &El, dispatchAction: &Value) {
        let ecModel = self._ecModel.borrow().clone().expect("`render` set it");
        let globalTooltipModel = self._tooltipModel.borrow().clone().expect("checked in `_tryShow`");
        let ecData = getECData(dispatcher);
        // Use dataModel in element if possible
        // Used when mouseover on a element like markPoint or edge
        // In which case, the data is not main data in series.
        let (seriesIndex, dataModel, dataIndex, dataType) = {
            let ecData = ecData.borrow();
            let seriesIndex = ecData.seriesIndex;
            let seriesModel = seriesIndex.and_then(|seriesIndex| ecModel.getSeriesByIndex(seriesIndex));

            // For example, graph link.
            let dataModel = ecData.dataModel.as_ref().and_then(Weak::upgrade).or(seriesModel);
            (seriesIndex, dataModel, ecData.dataIndex, ecData.dataType.clone())
        };
        let (Some(dataModel), Some(dataIndex)) = (dataModel, dataIndex) else { return };
        let seriesModel = seriesIndex.and_then(|seriesIndex| ecModel.getSeriesByIndex(seriesIndex));
        let data = dataModel.getDataOf(dataType.as_deref());
        let renderMode = &*self._renderMode.borrow().clone();

        let positionDefault = &e.positionDefault;
        let tooltipModel = buildTooltipModel(
            &[
                Some(TooltipModelOptionCascade::Model(data.getItemModel(dataIndex))),
                Some(TooltipModelOptionCascade::Model(dataModel.model.clone())),
                seriesModel
                    .and_then(|seriesModel| seriesModel.coordinateSystem())
                    // (Upstream has no `model` for a calendar and a matrix, and so ignores their `tooltip`.)
                    .and_then(|coordSys| coordSys.model())
                    .map(|model| TooltipModelOptionCascade::Model(model.model.clone())),
            ],
            &globalTooltipModel,
            positionDefault.truthy().then(|| obj! { position: positionDefault.clone() }),
        );

        let tooltipTrigger = tooltipModel.get("trigger");
        if !tooltipTrigger.is_nullish() && !tooltipTrigger.is("item") {
            return;
        }

        let mut params = dataModel.getDataParams(dataIndex, dataType.as_deref());
        let markupStyleCreator = TooltipMarkupStyleCreator::new();
        // Pre-create marker style for makers. Users can assemble richText
        // text in `formatter` callback and use those markers style.
        let marker = markupStyleCreator.makeTooltipMarker(&"item".into(), &convertToColorString(params.at("color"), None), renderMode);
        params.set("marker", marker);

        let seriesTooltipResult = normalizeTooltipFormatResult(dataModel.formatTooltip(dataIndex, false, dataType.as_deref()));
        let orderMode = tooltipModel.get("order");
        let valueFormatter = tooltipModel.get("valueFormatter");
        let markupText: Value = match seriesTooltipResult.frag {
            Some(frag) => buildTooltipMarkup(
                Some(&if valueFormatter.truthy() { frag.withValueFormatter(&valueFormatter) } else { frag }),
                &markupStyleCreator,
                renderMode,
                &orderMode,
                ecModel.get("useUTC").truthy(),
                &tooltipModel.get("textStyle"),
            )
            .map_or(Value::Undefined, Value::from),
            None => seriesTooltipResult.text.map_or(Value::Undefined, Value::from),
        };

        let asyncTicket = Str::from(format!("item_{}_{}", dataModel.name(), dataIndex));

        {
            let tooltipModel = tooltipModel.clone();
            let params: Value = params.into();
            let offsetX = e.offsetX.to_number();
            let offsetY = e.offsetY.to_number();
            let position = e.position.clone();
            let target = e.target.clone();
            self._showOrMove(&tooltipModel.clone(), move |this| {
                this._showTooltipContent(
                    &tooltipModel,
                    &markupText,
                    &params,
                    asyncTicket,
                    offsetX,
                    offsetY,
                    &position,
                    target.as_ref(),
                    &markupStyleCreator,
                );
            });
        }

        // FIXME
        // duplicated showtip if manuallyShowTip is called from dispatchAction.
        dispatch(
            dispatchAction,
            obj! {
                type: "showTip",
                dataIndexInside: indexToValue(dataIndex),
                dataIndex: indexToValue(data.getRawIndex(dataIndex)),
                seriesIndex: seriesIndex.map_or(Value::Undefined, Value::from),
                from: self.uid.borrow().clone()
            }
            .into(),
        );
    }

    fn _showComponentItemTooltip(&self, e: TryShowParams, el: &El, dispatchAction: &Value) {
        // (upstream also has a plain string as `tooltipConfig.option`, see `manuallyShowTip`.)
        let isHTMLRenderMode = &**self._renderMode.borrow() == "html";
        let ecData = getECData(el);
        let tooltipConfig = ecData.borrow().tooltipConfig.clone();
        let Some(tooltipConfig) = tooltipConfig else { return };
        let mut tooltipOpt = tooltipConfig.option;
        if tooltipOpt.at("encodeHTMLContent").truthy() && isHTMLRenderMode && tooltipOpt.at("content").truthy() {
            let content = encodeHTML(&tooltipOpt.at("content").to_js_string());
            tooltipOpt.set("content", content);
        }
        let tooltipOpt: Value = tooltipOpt.into();

        let ecModel = self._ecModel.borrow().clone().expect("`render` set it");
        let globalTooltipModel = self._tooltipModel.borrow().clone().expect("checked in `_tryShow`");

        let mut tooltipModelCascade: Vec<Option<TooltipModelOptionCascade>> =
            vec![Some(TooltipModelOptionCascade::Option(tooltipOpt.clone()))];
        let cmpt = {
            let ecData = ecData.borrow();
            ecData
                .componentMainType
                .clone()
                .and_then(|componentMainType| ecModel.getComponent(&componentMainType, ecData.componentIndex))
        };
        if let Some(cmpt) = &cmpt {
            tooltipModelCascade.push(Some(TooltipModelOptionCascade::Model(cmpt.model.clone())));
        }
        // In most cases, component tooltip formatter has different params with series tooltip formatter,
        // so that they cannot share the same formatter. Since the global tooltip formatter is used for series
        // by convention, we do not use it as the default formatter for component.
        tooltipModelCascade.push(Some(TooltipModelOptionCascade::Option(
            obj! { formatter: tooltipOpt.get("content").clone() }.into(),
        )));

        let positionDefault = &e.positionDefault;
        let subTooltipModel = buildTooltipModel(
            &tooltipModelCascade,
            &globalTooltipModel,
            positionDefault.truthy().then(|| obj! { position: positionDefault.clone() }),
        );

        let defaultHtml = subTooltipModel.get("content");
        let asyncTicket = randomTicket();
        // PENDING: this case do not support richText style yet.
        let markupStyleCreator = TooltipMarkupStyleCreator::new();

        // Do not check whether `trigger` is 'none' here, because `trigger`
        // only works on coordinate system. In fact, we have not found case
        // that requires setting `trigger` nothing on component yet.

        {
            let subTooltipModel = subTooltipModel.clone();
            let offsetX = e.offsetX.to_number();
            let offsetY = e.offsetY.to_number();
            let position = e.position.clone();
            let el = el.clone();
            self._showOrMove(&subTooltipModel.clone(), move |this| {
                // Use formatterParams from element defined in component
                // Avoid users modify it.
                let formatterParams = subTooltipModel.get("formatterParams").clone().or_falsy(Object::new());
                this._showTooltipContent(
                    &subTooltipModel,
                    &defaultHtml,
                    &formatterParams,
                    asyncTicket,
                    offsetX,
                    offsetY,
                    &position,
                    Some(&el),
                    &markupStyleCreator,
                );
            });
        }

        // If not dispatch showTip, tip may be hide triggered by axis.
        dispatch(
            dispatchAction,
            obj! {
                type: "showTip",
                from: self.uid.borrow().clone()
            }
            .into(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn _showTooltipContent(
        &self,
        // This model may be from series or other options, instead of the top level tooltip.
        tooltipModel: &Model,
        defaultHtml: &Value,
        params: &Value,
        asyncTicket: Str,
        x: f64,
        y: f64,
        positionExpr: &Value,
        el: Option<&El>,
        markupStyleCreator: &Rc<TooltipMarkupStyleCreator>,
    ) {
        // Reset ticket
        self._ticket.replace(Str::default());

        if !tooltipModel.get("showContent").truthy() || !tooltipModel.get("show").truthy() {
            return;
        }

        let tooltipContent = self.content();
        tooltipContent.setEnterable(tooltipModel.get("enterable").truthy());

        let formatter = tooltipModel.get("formatter");
        let positionExpr = positionExpr.clone().or_falsy(tooltipModel.get("position"));
        let mut html = defaultHtml.clone();
        let nearPointColor = self._getNearestPoint(
            [x, y],
            params,
            &tooltipModel.get("trigger"),
            &tooltipModel.get("borderColor"),
            &tooltipModel.getIgnoreParent("defaultBorderColor"),
        );

        if formatter.truthy() {
            if let Some(formatter) = formatter.as_str() {
                let useUTC = tooltipModel.ecModel().is_some_and(|ecModel| ecModel.get("useUTC").truthy());
                let params0 = match params.as_array() {
                    Some(params) => params.first().cloned().unwrap_or_default(),
                    None => params.clone(),
                };
                let isTimeAxis = params0.get("axisType").as_str().is_some_and(|axisType| axisType.contains("time"));
                let mut formatted = formatter.to_owned();
                if isTimeAxis {
                    formatted = timeFormat(crate::util::number::parseDate(params0.get("axisValue")), &formatted, useUTC, None);
                }
                let paramsList: Vec<Object> = match params.as_array() {
                    Some(params) => params.iter().filter_map(|params| params.as_object().cloned()).collect(),
                    None => params.as_object().cloned().into_iter().collect(),
                };
                html = formatTpl(&formatted, &paramsList, true).into();
            } else if let Value::Func(formatterFunc) = &formatter {
                let callback = {
                    let this = self.this.borrow().clone();
                    let tooltipModel = tooltipModel.clone();
                    let positionExpr = positionExpr.clone();
                    let params = params.clone();
                    let el = el.cloned();
                    let markupStyleCreator = markupStyleCreator.clone();
                    let nearPointColor = nearPointColor.clone();
                    Value::func(move |args: &[Value]| {
                        let cbTicket = args.first().cloned().unwrap_or_default();
                        let html = args.get(1).cloned().unwrap_or_default();
                        if let Some(this) = this.upgrade() {
                            if cbTicket.is(&this._ticket.borrow()) {
                                let tooltipContent = this.content();
                                tooltipContent.setContent(&html, &markupStyleCreator, &tooltipModel, &nearPointColor, &positionExpr);
                                this._updatePosition(&tooltipModel, &positionExpr, x, y, &tooltipContent, &params, el.as_ref());
                            }
                        }
                        Value::Undefined
                    })
                };
                self._ticket.replace(asyncTicket.clone());
                html = (formatterFunc.0)(&[params.clone(), asyncTicket.into(), callback]);
            } else {
                html = formatter.clone();
            }
        }

        tooltipContent.setContent(&html, markupStyleCreator, tooltipModel, &nearPointColor, &positionExpr);
        tooltipContent.show(tooltipModel, &nearPointColor);
        self._updatePosition(tooltipModel, &positionExpr, x, y, &tooltipContent, params, el);
    }

    /// The color to use (upstream returns `{color}`).
    fn _getNearestPoint(
        &self,
        _point: [f64; 2],
        tooltipDataParams: &Value,
        trigger: &Value,
        borderColor: &Value,
        defaultBorderColor: &Value,
    ) -> Value {
        if trigger.is("axis") || tooltipDataParams.as_array().is_some() {
            return borderColor.clone().or_falsy(defaultBorderColor.clone());
        }

        borderColor
            .clone()
            .or_falsy(tooltipDataParams.get("color").clone())
            .or_falsy(tooltipDataParams.get("borderColor").clone())
    }

    #[allow(clippy::too_many_arguments)]
    fn _updatePosition(
        &self,
        tooltipModel: &Model,
        positionExpr: &Value,
        mut x: f64, // Mouse x
        mut y: f64, // Mouse y
        content: &Rc<dyn TooltipContent>,
        params: &Value,
        el: Option<&El>,
    ) {
        let Some(api) = self.api() else { return };
        let viewWidth = api.getWidth();
        let viewHeight = api.getHeight();

        let mut positionExpr = positionExpr.clone().or_falsy(tooltipModel.get("position"));

        let contentSize = content.getSize();
        let mut align = tooltipModel.get("align");
        let mut vAlign = tooltipModel.get("verticalAlign");
        let rect = el.map(|el| {
            let mut rect = el.getBoundingRect();
            rect.applyTransform(el.transform().as_ref());
            rect
        });

        if let Value::Func(positionFunc) = &positionExpr.clone() {
            // Callback of position can be an array or a string specify the position
            positionExpr = (positionFunc.0)(&[
                Value::from(&[x, y][..]),
                params.clone(),
                // TODO: upstream also passes the tooltip element as `content.el`
                Value::Undefined,
                rect.as_ref().map_or(Value::Undefined, |rect| {
                    obj! { x: rect.x, y: rect.y, width: rect.width, height: rect.height }.into()
                }),
                obj! {
                    viewSize: &[viewWidth, viewHeight][..],
                    contentSize: &contentSize[..]
                }
                .into(),
            ]);
        }

        if let Some(position) = positionExpr.as_array() {
            x = parsePercent(position.first().unwrap_or(&Value::Undefined), viewWidth, 0.0);
            y = parsePercent(position.get(1).unwrap_or(&Value::Undefined), viewHeight, 0.0);
        } else if let Some(boxLayoutPosition) = positionExpr.as_object() {
            let mut boxLayoutPosition = boxLayoutPosition.clone();
            boxLayoutPosition.set("width", contentSize[0]);
            boxLayoutPosition.set("height", contentSize[1]);
            let layoutRect = getLayoutRect(
                &boxLayoutPosition,
                &BoundingRect { x: 0.0, y: 0.0, width: viewWidth, height: viewHeight },
                &Value::Undefined,
            );
            x = layoutRect.x;
            y = layoutRect.y;
            align = Value::Null;
            // When positionExpr is left/top/right/bottom,
            // align and verticalAlign will not work.
            vAlign = Value::Null;
        }
        // Specify tooltip position by string 'top' 'bottom' 'left' 'right' around graphic element
        else if let (Some(position), Some(rect)) = (positionExpr.as_str(), &rect) {
            let pos = calcTooltipPosition(position, rect, contentSize, tooltipModel.get("borderWidth").to_number());
            x = pos[0];
            y = pos[1];
        } else {
            let pos = refixTooltipPosition(
                x,
                y,
                content,
                viewWidth,
                viewHeight,
                if align.truthy() { None } else { Some(20.0) },
                if vAlign.truthy() { None } else { Some(20.0) },
            );
            x = pos[0];
            y = pos[1];
        }

        if align.truthy() {
            x -= if isCenterAlign(&align) {
                contentSize[0] / 2.0
            } else if align.is("right") {
                contentSize[0]
            } else {
                0.0
            };
        }
        if vAlign.truthy() {
            y -= if isCenterAlign(&vAlign) {
                contentSize[1] / 2.0
            } else if vAlign.is("bottom") {
                contentSize[1]
            } else {
                0.0
            };
        }

        if shouldTooltipConfine(tooltipModel) {
            let pos = confineTooltipPosition(x, y, content, viewWidth, viewHeight);
            x = pos[0];
            y = pos[1];
        } else if &**self._renderMode.borrow() == "html" && tooltipModel.get("confine").is_nullish() {
            // The HTML of a page may leave the chart. Here the rest would be cut off, so only an explicit `false` lets it.
            let pos = confineTooltipPosition(x, y, content, viewWidth, viewHeight);
            // More than what adding and subtracting the size changes
            if (pos[0] - x).abs() > 1e-6 || (pos[1] - y).abs() > 1e-6 {
                content.removeArrow();
            }
            x = pos[0];
            y = pos[1];
        }

        content.moveTo(x, y);
    }

    // FIXME
    // Should we remove this but leave this to user?
    fn _updateContentNotChangedOnAxis(&self, dataByCoordSys: &Value, cbParamsList: Vec<Object>) -> bool {
        let lastCoordSys = self._lastDataByCoordSys.borrow().clone();
        let lastCbParamsList = self._cbParamsList.borrow().clone();
        let lastCoordSysList = lastCoordSys.as_array().map_or(&[][..], |list| list);
        let thisCoordSysList = dataByCoordSys.as_array().map_or(&[][..], |list| list);
        let mut contentNotChanged = lastCoordSys.truthy() && lastCoordSysList.len() == thisCoordSysList.len();

        if contentNotChanged {
            for (indexCoordSys, lastItemCoordSys) in lastCoordSysList.iter().enumerate() {
                let lastDataByAxis = lastItemCoordSys.get("dataByAxis").as_array().map_or(&[][..], |list| list);
                let thisItemCoordSys = thisCoordSysList.get(indexCoordSys).cloned().unwrap_or_default();
                let thisDataByAxis = thisItemCoordSys.get("dataByAxis").as_array().map_or(&[][..], |list| list);
                contentNotChanged = contentNotChanged && lastDataByAxis.len() == thisDataByAxis.len();

                if contentNotChanged {
                    for (indexAxis, lastItem) in lastDataByAxis.iter().enumerate() {
                        let thisItem = thisDataByAxis.get(indexAxis).cloned().unwrap_or_default();
                        let lastIndices = lastItem.get("seriesDataIndices").as_array().map_or(&[][..], |list| list);
                        let newIndices = thisItem.get("seriesDataIndices").as_array().map_or(&[][..], |list| list);

                        contentNotChanged = contentNotChanged
                            && lastItem.get("value") == thisItem.get("value")
                            && lastItem.get("axisType") == thisItem.get("axisType")
                            && lastItem.get("axisId") == thisItem.get("axisId")
                            && lastIndices.len() == newIndices.len();

                        if contentNotChanged {
                            for (j, lastIdxItem) in lastIndices.iter().enumerate() {
                                let newIdxItem = &newIndices[j];
                                contentNotChanged = contentNotChanged
                                    && lastIdxItem.get("seriesIndex") == newIdxItem.get("seriesIndex")
                                    && lastIdxItem.get("dataIndex") == newIdxItem.get("dataIndex");
                            }
                        }

                        // check is cbParams data value changed
                        if let Some(lastCbParamsList) = &lastCbParamsList {
                            for idxItem in lastIndices {
                                // (upstream indexes both lists by `seriesIndex`, not by their position)
                                let seriesIdx = idxItem.get("seriesIndex").to_number() as usize;
                                let cbParams = cbParamsList.get(seriesIdx);
                                let lastCbParams = lastCbParamsList.get(seriesIdx);
                                if let (Some(cbParams), Some(lastCbParams)) = (cbParams, lastCbParams) {
                                    // upstream compares `data` by object identity; shared values
                                    // keep their identity here, so equality behaves the same.
                                    if lastCbParams.at("data") != cbParams.at("data") {
                                        contentNotChanged = false;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        self._lastDataByCoordSys.replace(dataByCoordSys.clone());
        self._cbParamsList.replace(Some(cbParamsList));

        contentNotChanged
    }

    fn _hide(&self, dispatchAction: &Value) {
        // Do not directly hideLater here, because this behavior may be prevented
        // in dispatchAction when showTip is dispatched.

        // FIXME
        // duplicated hideTip if manuallyHideTip is called from dispatchAction.
        self._lastDataByCoordSys.replace(Value::Null);
        self._cbParamsList.replace(None);
        dispatch(
            dispatchAction,
            obj! {
                type: "hideTip",
                from: self.uid.borrow().clone()
            }
            .into(),
        );
    }
}

/// upstream: `Model<TooltipableOption> | CommonTooltipOption<unknown> | string`
enum TooltipModelOptionCascade {
    Model(Model),
    Option(Value),
}

/// From top to bottom. (the last one should be globalTooltipModel);
fn buildTooltipModel(
    modelCascade: &[Option<TooltipModelOptionCascade>],
    globalTooltipModel: &Rc<ComponentModel>,
    defaultTooltipOption: Option<Object>,
) -> Model {
    // Last is always tooltip model.
    let ecModel = Rc::downgrade(&globalTooltipModel.ecModel());
    let mut resultModel = if let Some(defaultTooltipOption) = defaultTooltipOption {
        // upstream also gives `defaultTooltipOption` the global model as its parent; every key
        // queried here exists in the merged global tooltip option, so that fallback never fires.
        let defaults = Model::new(defaultTooltipOption.into(), None, ecModel.clone());
        Model::new(globalTooltipModel.model.option().clone(), Some(defaults), ecModel.clone())
    } else {
        globalTooltipModel.model.clone()
    };

    for tooltipOpt in modelCascade.iter().rev() {
        let Some(tooltipOpt) = tooltipOpt else { continue };
        let mut tooltipOpt = match tooltipOpt {
            TooltipModelOptionCascade::Model(model) => model.getIgnoreParent("tooltip"),
            TooltipModelOptionCascade::Option(option) => option.clone(),
        };
        // In each data item tooltip can be simply write:
        // {
        //  value: 10,
        //  tooltip: 'Something you need to know'
        // }
        if let Some(formatter) = tooltipOpt.as_str() {
            tooltipOpt = obj! { formatter: formatter.to_owned() }.into();
        }
        if tooltipOpt.truthy() {
            resultModel = Model::new(tooltipOpt, Some(resultModel), ecModel.clone());
        }
    }

    resultModel
}

fn makeDispatchAction(payload: &Value, api: &Api) -> Value {
    let dispatchAction = payload.get("dispatchAction");
    if let Value::Func(_) = dispatchAction {
        return dispatchAction.clone();
    }
    let api = Rc::downgrade(api);
    Value::func(move |args: &[Value]| {
        if let (Some(api), Some(payload)) = (api.upgrade(), args.first()) {
            api.dispatchAction(payload.clone());
        }
        Value::Undefined
    })
}

/// Calls a dispatchAction made by `makeDispatchAction` or `globalListener::makeDispatchAction`.
fn dispatch(dispatchAction: &Value, payload: Value) {
    if let Value::Func(dispatchAction) = dispatchAction {
        (dispatchAction.0)(&[payload]);
    }
}

fn refixTooltipPosition(
    mut x: f64,
    mut y: f64,
    content: &Rc<dyn TooltipContent>,
    viewWidth: f64,
    viewHeight: f64,
    gapH: Option<f64>,
    gapV: Option<f64>,
) -> [f64; 2] {
    let size = content.getSize();
    let width = size[0];
    let height = size[1];

    if let Some(gapH) = gapH {
        // Add extra 2 pixels for this case:
        // At present the "values" in default tooltip are using CSS `float: right`.
        // When the right edge of the tooltip box is on the right side of the
        // viewport, the `float` layout might push the "values" to the second line.
        if x + width + gapH + 2.0 > viewWidth {
            x -= width + gapH;
        } else {
            x += gapH;
        }
    }
    if let Some(gapV) = gapV {
        if y + height + gapV > viewHeight {
            y -= height + gapV;
        } else {
            y += gapV;
        }
    }
    [x, y]
}

fn confineTooltipPosition(
    mut x: f64,
    mut y: f64,
    content: &Rc<dyn TooltipContent>,
    viewWidth: f64,
    viewHeight: f64,
) -> [f64; 2] {
    let size = content.getSize();
    let width = size[0];
    let height = size[1];

    x = jsMath::min(x + width, viewWidth) - width;
    y = jsMath::min(y + height, viewHeight) - height;
    x = jsMath::max(x, 0.0);
    y = jsMath::max(y, 0.0);

    [x, y]
}

fn calcTooltipPosition(position: &str, rect: &BoundingRect, contentSize: [f64; 2], borderWidth: f64) -> [f64; 2] {
    let domWidth = contentSize[0];
    let domHeight = contentSize[1];
    let offset = (std::f64::consts::SQRT_2 * borderWidth).ceil() + 8.0;
    let mut x = 0.0;
    let mut y = 0.0;
    let rectWidth = rect.width;
    let rectHeight = rect.height;
    match position {
        "inside" => {
            x = rect.x + rectWidth / 2.0 - domWidth / 2.0;
            y = rect.y + rectHeight / 2.0 - domHeight / 2.0;
        }
        "top" => {
            x = rect.x + rectWidth / 2.0 - domWidth / 2.0;
            y = rect.y - domHeight - offset;
        }
        "bottom" => {
            x = rect.x + rectWidth / 2.0 - domWidth / 2.0;
            y = rect.y + rectHeight + offset;
        }
        "left" => {
            x = rect.x - domWidth - offset;
            y = rect.y + rectHeight / 2.0 - domHeight / 2.0;
        }
        "right" => {
            x = rect.x + rectWidth + offset;
            y = rect.y + rectHeight / 2.0 - domHeight / 2.0;
        }
        _ => {}
    }
    [x, y]
}

fn isCenterAlign(align: &Value) -> bool {
    align.is("center") || align.is("middle")
}

struct ComponentReference {
    el: El,
}

/// Find target component by payload like:
/// ```js
/// { legendId: 'some_id', name: 'xxx' }
/// { toolboxIndex: 1, name: 'xxx' }
/// { geoName: 'some_name', name: 'xxx' }
/// ```
/// PENDING: at present only
///
/// If not found, return null/undefined.
fn findComponentReference(payload: &Value, ecModel: &Rc<GlobalModel>, api: &Api) -> Option<ComponentReference> {
    let queryOptionMap = preParseFinder(payload, None).queryOptionMap;
    let (componentMainType, [index, id, name]) = queryOptionMap.into_iter().next()?;
    if componentMainType == "series" {
        return None;
    }

    let queryResult = queryReferringComponents(
        ecModel,
        &componentMainType,
        index,
        id,
        name,
        QueryReferringOpt { useDefault: false, enableAll: false, enableNone: false },
    );
    let model = queryResult.models.first()?;

    let view = api.getViewOfModel(model)?;
    let mut el: Option<El> = None;
    view.group.traverse(&mut |subEl| {
        let tooltipConfig = getECData(subEl).borrow().tooltipConfig.clone();
        if let Some(tooltipConfig) = tooltipConfig {
            if el.is_none() && payload.get("name").is(&tooltipConfig.name) {
                el = Some(subEl.clone());
                return true; // stop
            }
        }
        false
    });

    el.map(|el| ComponentReference { el })
}
