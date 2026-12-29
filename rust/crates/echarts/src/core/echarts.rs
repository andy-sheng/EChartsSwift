// Ported from echarts/src/core/echarts.ts — keep in sync with upstream
//! The chart instance.
//!
//! See `EC_CYCLE` in upstream for the terms: a full update prepares the views, creates the coordinate systems,
//! processes the data, computes the visuals and layouts and renders. A partial update is a shortcut for one action.
//!
//! The host has the pixels: so `getDataURL` and `getConnectedDataURL` tell it what to render, and there is no
//! `renderToCanvas` and no `renderToSVGString`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str, Value};
use zrender::core::platform::{ChartOfImage, ChartsImage};
use zrender::core::{jsMath, platform, Eventful, HandlerId};
use zrender::{El, ElementAnimateConfig, ElementEvent, PainterBase, ZRender, ZRenderInitOpt};

use super::action::{connectionEventTypes, getAction, publicEventTypes};
use super::coordinateSystem::{CoordinateSystemCreator, CoordinateSystemManager};
use super::lifecycle::{trigger as triggerLifecycle, triggerAfterInit, LifecycleEvent, UpdateLifecycleParams};
use super::locale::{createLocaleObject, SYSTEM_LANG};
use super::scheduler::{shownSeries, PerformStageTaskOpt, Scheduler, VisualType};
use super::{Api, ExtensionAPI};
use crate::animation::basicTransition::{isElementRemoved, parseEasing};
use crate::component::tooltip::IsHTMLTooltip;
use crate::coord::geo::geoSourceManager;
use crate::coord::CoordinateSystemMaster;
use crate::extension::{getPreprocessors, installBuiltins};
use crate::legacy::dataSelectAction::handleLegacySelectEvents;
use crate::loading::{LoadingEffect, LoadingEffectCreator};
use crate::model::{parseClassType, ComponentModel, GlobalModel, ResetOptionType, SeriesModel};
use crate::preprocessor::backwardCompat::globalBackwardCompat;
use crate::util::cycleCache::{resetCachePerECFullUpdate, resetCachePerECPrepare};
use crate::util::event::findEventDispatcher;
use crate::util::graphic::{
    retrieveZInfo, traverseUpdateZ, HOVER_LAYER_FOR_INCREMENTAL, HOVER_LAYER_FROM_THRESHOLD, HOVER_LAYER_NO,
};
use crate::util::innerStore::{getECData, Inner};
use crate::util::model::{
    convertOptionIdName, makeQueryConditionKindA, normalizeToArray, parseFinder, preParseFinder, ParseFinderOpt,
    ParsedModelFinder,
};
use crate::util::states::{
    self, allLeaveBlur, blurComponent, blurSeriesFromHighlightPayload, findComponentHighDownDispatchers,
    handleGlobalMouseOutForHighDown, handleGlobalMouseOverForHighDown, isHighDownDispatcher, isHighDownPayload,
    isSelectChangePayload, savePathStates, toggleSelectionFromPayload, updateSeriesElementSelection,
    HIGHLIGHT_ACTION_TYPE, HOVER_STATE_BLUR, HOVER_STATE_EMPHASIS,
};
use crate::util::types::getECElement;
use crate::util::{ECEventProcessor, EventInfo};
use crate::view::{createView, ChartMethod, View};
use crate::visual::helper::{getItemVisualFromData, getVisualFromData};

pub const version: &str = "6.1.0";

#[derive(Debug, Clone, Default)]
pub struct EChartsInitOpts {
    /// A name of a registered locale, or a locale
    pub locale: Value,
    /// See `ZRenderInitOpt`
    pub pointerSize: f64,
    pub ssr: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SetOptionOpts {
    pub notMerge: bool,
    /// Useful when setOption frequently.
    pub lazyUpdate: bool,
    pub silent: bool,
    // Rule: only `id` mapped will be merged,
    // other components of the certain `mainType` will be removed.
    pub replaceMerge: Vec<Str>,
    pub transition: Value,
}

#[derive(Debug, Clone, Default)]
pub struct ResizeOpts {
    pub width: f64,
    pub height: f64,
    pub devicePixelRatio: f64,
    /// `{duration, easing, delay}`. No animation by default.
    pub animation: Value,
    /// by default false.
    pub silent: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct DispatchActionOpt {
    /// Whether trigger events.
    pub silent: bool,
    /// true: Flush immediately, and then pixel in canvas can be fetched
    ///     immediately. Caution: it might affect performance.
    pub flush: bool,
}

#[derive(Debug, Clone, Default)]
pub struct DataURLOpts {
    /// file type 'png' by default, or 'jpeg'
    pub type_: Str,
    /// 0 for the one of the chart
    pub pixelRatio: f64,
    /// The one of the option by default
    pub backgroundColor: Value,
    /// Only for `getConnectedDataURL`
    pub connectedBackgroundColor: Value,
    /// component type array
    pub excludeComponents: Vec<Str>,
}

#[derive(Clone)]
struct PendingUpdate {
    silent: bool,
    updateParams: UpdateLifecycleParams,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConnectStatus {
    Pending,
    Updating,
    Updated,
}

/// What a component or chart has to be found again by
#[derive(Default)]
struct ViewRootGroup {
    /// main type, index
    __ecComponentInfo: RefCell<Option<(Str, usize)>>,
}

const TEST_FRAME_REMAIN_TIME: f64 = 1.0;

const MOUSE_EVENT_NAMES: [&str; 9] = [
    "click", "dblclick", "mouseover", "mouseout", "mousemove", "mousedown", "mouseup", "globalout", "contextmenu",
];

#[derive(Default)]
struct Views {
    list: RefCell<Vec<Rc<View>>>,
    /// By the id of the view
    map: RefCell<HashMap<Str, Rc<View>>>,
}

impl Views {
    fn all(&self) -> Vec<Rc<View>> {
        self.list.borrow().clone()
    }

    fn ofModel(&self, model: &ComponentModel) -> Option<Rc<View>> {
        self.map.borrow().get(&*model.__viewId.borrow()).cloned()
    }
}

pub struct ECharts {
    this: Weak<ECharts>,

    pub id: Str,

    /// Group id
    pub group: RefCell<Option<Str>>,

    events: Eventful<Value>,
    _eventProcessor: Rc<ECEventProcessor>,

    _ssr: bool,

    _zr: Rc<ZRender>,

    _model: RefCell<Option<Rc<GlobalModel>>>,

    _theme: RefCell<Value>,

    _locale: Value,

    _chartsViews: Views,
    _componentsViews: Views,

    _coordSysMgr: CoordinateSystemManager,

    _api: Api,

    _scheduler: Scheduler,

    _messageCenter: Eventful<Value>,

    // Can't dispatch action during rendering procedure
    _pendingActions: RefCell<VecDeque<Value>>,

    _disposed: Cell<bool>,

    _loadingFX: RefCell<Option<LoadingEffect>>,

    // Using hoverLayer due to over hoverLayerThreshold.
    _usingTHL: Cell<bool>,
    /// How long the last painting took, in milliseconds
    _paintTime: Cell<f64>,

    __pendingUpdate: RefCell<Option<PendingUpdate>>,
    __flagInMainProcess: Cell<bool>,
    // Useful for detecting outdated rendering results for the following scenarios:
    //  - In EC_PARTIAL_UPDATE_CYCLE, some rendering may be skipped.
    //  - Asynchronously update rendered view (e.g., graph force layout).
    //  - Multiple ChartView/ComponentView render to one group cooperatively.
    __mainProcessVersion: Cell<u32>,
    __connectUpdateStatus: Cell<ConnectStatus>,
    __needsUpdateStatus: Cell<bool>,
}

/// While it exists, the chart is in the "main process". It ends with an error, too.
struct Cycle<'a> {
    chart: &'a ECharts,
    /// Whether this cycle does what is pending
    endsPendingUpdate: bool,
}

impl<'a> Cycle<'a> {
    fn begin(chart: &'a ECharts) -> Cycle<'a> {
        chart.__flagInMainProcess.set(true);
        // upstream: `updateECUpdateCycleVersion`
        chart.__mainProcessVersion.set((chart.__mainProcessVersion.get() + 1) % 1_000_000);
        Cycle { chart, endsPendingUpdate: false }
    }

    fn endPendingUpdate(&mut self) {
        self.endsPendingUpdate = true;
    }
}

impl Drop for Cycle<'_> {
    fn drop(&mut self) {
        self.chart.__flagInMainProcess.set(false);
        if self.endsPendingUpdate {
            self.chart.__pendingUpdate.take();
        }
    }
}

fn error(message: &str) {
    platform::log(message);
}

impl ECharts {
    fn new(id: Str, painter: Box<dyn PainterBase>, theme: &Value, opts: &EChartsInitOpts) -> Rc<ECharts> {
        let _eventProcessor = Rc::new(ECEventProcessor::default());
        let events = Eventful::default();
        events.setEventProcessor(_eventProcessor.clone());

        let locale = opts.locale.clone().or_falsy(SYSTEM_LANG);
        let chart = Rc::new_cyclic(|this: &Weak<ECharts>| {
            let api: Api = Rc::new(EChartsAPI { ecIns: this.clone(), inner: Inner::default() });
            ECharts {
                this: this.clone(),
                id,
                group: RefCell::default(),
                events,
                _eventProcessor,
                _ssr: opts.ssr,
                _zr: ZRender::new(painter, ZRenderInitOpt { pointerSize: opts.pointerSize, ssr: opts.ssr }),
                _model: RefCell::default(),
                _theme: RefCell::default(),
                _locale: createLocaleObject(&locale),
                _chartsViews: Views::default(),
                _componentsViews: Views::default(),
                _coordSysMgr: CoordinateSystemManager::default(),
                _scheduler: Scheduler::new(api.clone()),
                _api: api,
                _messageCenter: Eventful::default(),
                _pendingActions: RefCell::default(),
                _disposed: Cell::new(false),
                _loadingFX: RefCell::default(),
                _usingTHL: Cell::new(false),
                _paintTime: Cell::new(0.0),
                __pendingUpdate: RefCell::default(),
                __flagInMainProcess: Cell::new(false),
                __mainProcessVersion: Cell::new(1),
                __connectUpdateStatus: Cell::new(ConnectStatus::Updated),
                __needsUpdateStatus: Cell::new(false),
            }
        });

        chart._updateTheme(theme);

        // Init mouse events
        chart._initEvents();

        chart._zr.animation.events.on("frame", chart.bind(|this, _| this._onframe()));

        chart._zr.handler.events.on("imageloaded", chart.bind(|this, _| this._onImageLoaded()));

        chart.bindRenderedEvent();

        chart.bindMouseEvent();

        chart
    }

    /// A handler that does not keep the chart
    fn bind<E: 'static>(&self, handler: impl Fn(&Rc<ECharts>, &E) + 'static) -> impl Fn(&E) + 'static {
        let this = self.this.clone();
        move |event| {
            if let Some(this) = this.upgrade().filter(|this| !this._disposed.get()) {
                handler(&this, event);
            }
        }
    }

    /// The layout depends on the size of an image that has arrived now, like the one of a label with an icon.
    ///
    /// upstream does not do this. An app has to call `resize` when its images are there.
    fn _onImageLoaded(&self) {
        // What is pending will do the layout.
        if self.__flagInMainProcess.get() || self.__pendingUpdate.borrow().is_some() || self.getModel().is_none() {
            return;
        }
        {
            let _cycle = Cycle::begin(self);
            self.update(&Value::Undefined, &UpdateLifecycleParams::default());
        }
        self.flushPendingActions(true);
        self.triggerUpdatedEvent(true);
    }

    fn _onframe(&self) {
        self.applyChangedStates();

        // Lazy update
        let pending = self.__pendingUpdate.borrow().clone();
        if let Some(PendingUpdate { silent, updateParams }) = pending {
            {
                let mut cycle = Cycle::begin(self);
                cycle.endPendingUpdate();

                self.prepare();
                self.update(&Value::Undefined, &updateParams);

                // At present, in each frame, zrender performs:
                //   (1) animation step forward.
                //   (2) trigger('frame') (where this `_onframe` is called)
                //   (3) zrender flush (render).
                // If we do nothing here, since we use `setToFinal: true`, the step (3) above
                // will render the final state of the elements before the real animation started.
                self._zr.flush();
            }

            self.flushPendingActions(silent);
            self.triggerUpdatedEvent(silent);
        }
        // Avoid do both lazy update and progress in one frame.
        else if let (true, Some(ecModel)) = (self._scheduler.unfinished.get(), self.getModel()) {
            let scheduler = &self._scheduler;

            // Stream progress.
            // Upstream always takes `TEST_FRAME_REMAIN_TIME`. But a painting goes through all elements that are there. If
            // they are very many, that takes far longer than the progress of a frame, and all frames together take much
            // longer than all of the progress at once. So the progress gets as much time as the painting then.
            let paintTime = if self._usingTHL.get() { self._paintTime.get() } else { 0.0 };
            let mut remainTime = TEST_FRAME_REMAIN_TIME.max(paintTime);

            // PENDING: guard the following by `this[IN_EC_CYCLE_KEY] = true`?

            loop {
                // Reset to false per iteration. Otherwise the last zr.flush
                // can not be triggered and 'finish' event can not be triggered.
                scheduler.unfinished.set(false);

                let startTime = platform::getTime();

                scheduler.performSeriesTasks(&ecModel);

                // Currently dataProcessorFuncs do not check threshold.
                scheduler.performDataProcessorTasks(&ecModel, Some(&Value::Undefined));

                self.updateStreamModes(&ecModel);

                // Do not update coordinate system here. Because that coord system update in
                // each frame is not a good user experience. So we follow the rule that
                // the extent of the coordinate system is determined in the first frame (the
                // frame is executed immediately after task reset.
                // this._coordSysMgr.update(ecModel, api);

                scheduler.performVisualTasks(&ecModel, Some(&Value::Undefined), PerformStageTaskOpt::default());

                self.renderSeries(&ecModel, None, &UpdateLifecycleParams::default(), None);

                remainTime -= platform::getTime() - startTime;

                if !(remainTime > 0.0 && scheduler.unfinished.get()) {
                    break;
                }
            }

            // Call flush explicitly for trigger finished event.
            if !scheduler.unfinished.get() {
                self._zr.flush();
            }
            // Else, zr flushing be ensue within the same frame,
            // because zr flushing is after onframe event.
        }
    }

    pub fn getId(&self) -> &Str {
        &self.id
    }

    pub fn getZr(&self) -> &Rc<ZRender> {
        &self._zr
    }

    pub fn isSSR(&self) -> bool {
        self._ssr
    }

    /// Whether the call is allowed now
    fn _ready(&self, method: &str) -> bool {
        if self.__flagInMainProcess.get() {
            error(&format!("`{method}` should not be called during main process."));
            return false;
        }
        !self._warnDisposed()
    }

    fn _warnDisposed(&self) -> bool {
        if self._disposed.get() {
            error(&format!("Instance {} has been disposed", self.id));
        }
        self._disposed.get()
    }

    pub fn setOption(&self, option: Value, opts: SetOptionOpts) {
        if !self._ready("setOption") {
            return;
        }

        {
            let mut cycle = Cycle::begin(self);

            if self._model.borrow().is_none() || opts.notMerge {
                let ecModel = GlobalModel::new(self._theme.borrow().clone(), self._locale.clone(), self._api.clone());
                ecModel.ssr.set(self._ssr);
                self._model.replace(Some(ecModel));
            }

            self._getModel().setOption(option, &opts.replaceMerge, &getPreprocessors());

            let updateParams = UpdateLifecycleParams {
                seriesTransition: opts.transition,
                optionChanged: true,
                ..Default::default()
            };

            if opts.lazyUpdate {
                self.__pendingUpdate.replace(Some(PendingUpdate { silent: opts.silent, updateParams }));

                // `setOption(option, {lazyMode: true})` may be called when zrender has been slept.
                // It should wake it up to make sure zrender start to render at the next frame.
                self._zr.wakeUp();
                return;
            }

            cycle.endPendingUpdate();
            self.prepare();
            self.update(&Value::Undefined, &updateParams);

            // Ensure zr refresh sychronously, and then pixel in canvas can be
            // fetched after `setOption`.
            if !self._ssr {
                // not use flush when using ssr mode.
                self._zr.flush();
            }
        }

        self.flushPendingActions(opts.silent);
        self.triggerUpdatedEvent(opts.silent);
    }

    /// Update theme with name or theme option and repaint the chart.
    /// @param theme Theme name or theme option.
    pub fn setTheme(&self, theme: &Value, silent: Option<bool>) {
        if !self._ready("setTheme") {
            return;
        }

        let Some(ecModel) = self._model.borrow().clone() else { return };

        let pending = self.__pendingUpdate.take();
        let silent = silent.unwrap_or(pending.as_ref().is_some_and(|pending| pending.silent));
        let updateParams = pending.map(|pending| pending.updateParams).unwrap_or_default();

        {
            let _cycle = Cycle::begin(self);

            self._updateTheme(theme);
            ecModel.setTheme(self._theme.borrow().clone());

            self.prepare();
            self.update(&obj! { type: "setTheme" }.into(), &updateParams);
        }

        self.flushPendingActions(silent);
        self.triggerUpdatedEvent(silent);
    }

    fn _updateTheme(&self, theme: &Value) {
        let theme = match theme {
            Value::Str(name) => themeStorage.with_borrow(|themes| themes.get(name).cloned()).unwrap_or_default(),
            theme => theme.clone(),
        };

        if let Value::Object(theme) = theme {
            let mut theme = (*theme).clone();
            globalBackwardCompat(&mut theme, true);
            self._theme.replace(theme.into());
        }
    }

    /// (Developers do not use it directly.) `None` before `setOption`
    pub fn getModel(&self) -> Option<Rc<GlobalModel>> {
        self._model.borrow().clone()
    }

    fn _getModel(&self) -> Rc<GlobalModel> {
        self.getModel().expect("`setOption` has been called")
    }

    pub fn getOption(&self) -> Value {
        self.getModel().map_or(Value::Undefined, |ecModel| ecModel.getOption())
    }

    pub fn getWidth(&self) -> f64 {
        self._zr.getWidth()
    }

    pub fn getHeight(&self) -> f64 {
        self._zr.getHeight()
    }

    pub fn getDevicePixelRatio(&self) -> f64 {
        self._zr.painter.getDevicePixelRatio()
    }

    /// (A canvas in upstream)
    fn renderToCanvas(&self, opts: &DataURLOpts) -> ChartOfImage {
        let backgroundColor = || self.getModel().map_or(Value::Undefined, |ecModel| ecModel.get("backgroundColor"));
        ChartOfImage {
            zr: self._zr.clone(),
            x: 0.0,
            y: 0.0,
            backgroundColor: if opts.backgroundColor.truthy() { opts.backgroundColor.clone() } else { backgroundColor() },
            pixelRatio: if opts.pixelRatio > 0.0 { opts.pixelRatio } else { self.getDevicePixelRatio() },
        }
    }

    /// Calls `render` with what an image of the chart has to show, and with the excluded components hidden.
    ///
    /// upstream: returns the data URL of the image
    pub fn getDataURL(&self, opts: &DataURLOpts, render: &dyn Fn(&ChartsImage)) {
        if self._warnDisposed() {
            return;
        }

        let mut excludesComponentViews: Vec<Rc<View>> = Vec::new();

        if let Some(ecModel) = self.getModel() {
            for componentType in &opts.excludeComponents {
                ecModel.eachComponent(componentType, |component, _| {
                    let Some(view) = self._viewOfModel(component) else { return };
                    if !view.group.ignore.get() {
                        view.group.ignore.set(true);
                        excludesComponentViews.push(view);
                    }
                });
            }
        }

        let tooltips = hideHTMLTooltips(&self._zr);
        let chart = self.renderToCanvas(opts);
        render(&ChartsImage {
            zr: self._zr.clone(),
            type_: imageType(opts),
            width: self.getWidth() * chart.pixelRatio,
            height: self.getHeight() * chart.pixelRatio,
            connectedBackgroundColor: Value::Undefined,
            charts: vec![chart],
        });

        for view in excludesComponentViews {
            view.group.ignore.set(false);
        }
        for tooltip in tooltips {
            tooltip.ignore.set(false);
        }
    }

    /// Calls `render` with what an image of all charts of the group has to show, if `connect` has been called for it.
    /// (As in upstream, `excludeComponents` has no effect then.) Otherwise it is an image of this chart.
    pub fn getConnectedDataURL(&self, opts: &DataURLOpts, render: &dyn Fn(&ChartsImage)) {
        if self._warnDisposed() {
            return;
        }

        if !self._isConnected() {
            return self.getDataURL(opts, render);
        }

        let [mut left, mut top] = [f64::INFINITY; 2];
        let [mut right, mut bottom] = [f64::NEG_INFINITY; 2];
        let mut canvasList: Vec<ChartOfImage> = Vec::new();
        let mut tooltips = Vec::new();
        let dpr = if opts.pixelRatio > 0.0 { opts.pixelRatio } else { self.getDevicePixelRatio() };

        for chart in getInstances() {
            if *chart.group.borrow() == *self.group.borrow() {
                let boundingRect = chart._zr.painter.getBoundingClientRect();
                left = jsMath::min(boundingRect.x, left);
                top = jsMath::min(boundingRect.y, top);
                right = jsMath::max(boundingRect.x + boundingRect.width, right);
                bottom = jsMath::max(boundingRect.y + boundingRect.height, bottom);
                tooltips.extend(hideHTMLTooltips(&chart._zr));
                canvasList.push(ChartOfImage { x: boundingRect.x, y: boundingRect.y, ..chart.renderToCanvas(opts) });
            }
        }

        left *= dpr;
        top *= dpr;
        right *= dpr;
        bottom *= dpr;
        for item in &mut canvasList {
            item.x = item.x * dpr - left;
            item.y = item.y * dpr - top;
        }

        render(&ChartsImage {
            zr: self._zr.clone(),
            type_: imageType(opts),
            width: right - left,
            height: bottom - top,
            // Background between the charts
            connectedBackgroundColor: opts.connectedBackgroundColor.clone().or_falsy(Value::Undefined),
            charts: canvasList,
        });
        for tooltip in tooltips {
            tooltip.ignore.set(false);
        }
    }

    /// Convert from logical coordinate system to pixel coordinate system.
    /// See CoordinateSystem#convertToPixel.
    ///
    /// TODO / PENDING:
    ///  currently `convertToPixel` `convertFromPixel` `convertToLayout` may not be suitable
    ///  for some extremely performance-sensitive scenarios (such as, handling massive amounts of data),
    ///  since it performce "find component" every time.
    ///  And it is not friendly to the nuances between different coordinate systems.
    ///  @see <https://github.com/apache/echarts/issues/20985> for details
    ///
    /// @see CoordinateSystem['dataToPoint'] for parameters and return.
    pub fn convertToPixel(&self, finder: &Value, value: &Value, opt: &Value) -> Value {
        self.doConvertPixel(finder, |coordSys, ecModel, finder| coordSys.convertToPixel(ecModel, finder, value, opt))
    }

    /// Convert from logical coordinate system to pixel coordinate system.
    /// See CoordinateSystem#convertToPixel.
    ///
    /// @see CoordinateSystem['dataToLayout'] for parameters and return.
    pub fn convertToLayout(&self, finder: &Value, value: &Value, opt: &Value) -> Value {
        self.doConvertPixel(finder, |coordSys, ecModel, finder| coordSys.convertToLayout(ecModel, finder, value, opt))
    }

    /// Convert from pixel coordinate system to logical coordinate system.
    /// See CoordinateSystem#convertFromPixel.
    ///
    /// @see CoordinateSystem['pointToData'] for parameters and return.
    pub fn convertFromPixel(&self, finder: &Value, value: &Value, opt: &Value) -> Value {
        self.doConvertPixel(finder, |coordSys, ecModel, finder| coordSys.convertFromPixel(ecModel, finder, value, opt))
    }

    fn doConvertPixel(
        &self,
        finder: &Value,
        convert: impl Fn(&dyn CoordinateSystemMaster, &GlobalModel, &ParsedModelFinder) -> Option<Value>,
    ) -> Value {
        if self._warnDisposed() {
            return Value::Undefined;
        }
        let Some(ecModel) = self.getModel() else { return Value::Undefined };
        let parsedFinder = parseFinder(&ecModel, finder, ParseFinderOpt::default());
        let coordSysList = self._coordSysMgr.getCoordinateSystems();
        coordSysList.iter().find_map(|coordSys| convert(&**coordSys, &ecModel, &parsedFinder)).unwrap_or_default()
    }

    /// Is the specified coordinate systems or components contain the given pixel point.
    pub fn containPixel(&self, finder: &Value, value: [f64; 2]) -> bool {
        if self._warnDisposed() {
            return false;
        }
        let Some(ecModel) = self.getModel() else { return false };
        let findResult = parseFinder(&ecModel, finder, ParseFinderOpt::default());
        let masters = self._coordSysMgr.getCoordinateSystems();

        let containPoint = |model: &Rc<ComponentModel>| {
            if let Some(coordSys) = model.coordinateSystem() {
                return coordSys.containPoint(value);
            }
            let master = masters.iter().find(|master| master.model().is_some_and(|host| Rc::ptr_eq(&host, model)));
            if let Some(master) = master {
                return master.containPoint(value);
            }
            let view = self._chartsViews.ofModel(model).filter(|_| model.isSeries());
            view.and_then(|view| view.hooks.containPoint(&view, value, model)).unwrap_or(false)
        };
        let contains = findResult.iter().any(|(_, models)| models.iter().any(containPoint));
        contains
    }

    /// Get visual from series or data.
    /// @param finder
    ///        If string, e.g., 'series', means {seriesIndex: 0}.
    ///        If Object, could contain some of these properties below:
    ///        {
    ///            seriesIndex / seriesId / seriesName,
    ///            dataIndex / dataIndexInside
    ///        }
    ///        If dataIndex is not specified, series visual will be fetched,
    ///        but not data item visual.
    ///        If all of seriesIndex, seriesId, seriesName are not specified,
    ///        visual will be fetched from first series.
    /// @param visualType 'color', 'symbol', 'symbolSize'
    pub fn getVisual(&self, finder: &Value, visualType: &str) -> Value {
        let Some(ecModel) = self.getModel() else { return Value::Undefined };

        let opt = ParseFinderOpt { defaultMainType: Some("series"), includeMainTypes: None };
        let parsedFinder = parseFinder(&ecModel, finder, opt);

        let Some(seriesModel) = parsedFinder.model("series") else {
            error("There is no specified series model");
            return Value::Undefined;
        };

        let data = seriesModel.getData();
        let index = |value: &Value| value.as_f64().filter(|index| *index >= 0.0).map(|index| index as usize);

        let dataIndexInside = if !matches!(parsedFinder.dataIndexInside, Value::Undefined) {
            index(&parsedFinder.dataIndexInside)
        } else {
            index(&parsedFinder.dataIndex).and_then(|rawIndex| data.indexOfRawIndex(rawIndex))
        };

        match dataIndexInside {
            Some(dataIndexInside) => getItemVisualFromData(&data, dataIndexInside, visualType),
            None => getVisualFromData(&data, visualType),
        }
    }

    // ------------------------------------------------------------------ Events

    /// Event name is all lowercase. `query`: see `ECEventProcessor`
    pub fn on(&self, eventName: &str, query: Value, handler: impl Fn(&Value) + 'static) -> HandlerId {
        self.events.onQuery(eventName.to_lowercase(), query, handler)
    }

    pub fn off(&self, eventName: Option<&str>, handler: Option<HandlerId>) {
        self.events.off(eventName.map(str::to_lowercase).as_deref(), handler);
    }

    pub fn isSilent(&self, eventName: &str) -> bool {
        self.events.isSilent(eventName)
    }

    pub fn trigger(&self, eventName: &str, params: Value) {
        self.events.trigger(eventName, &params);
    }

    fn _initEvents(&self) {
        for eveName in MOUSE_EVENT_NAMES {
            // Consider that some component (like tooltip, brush, ...)
            // register zr event handler, but user event handler might
            // do anything, such as call `setOption` or `dispatchAction`,
            // which probably update any of the content and probably
            // cause problem if it is called previous other inner handlers.
            self._zr.handler.events.onAtLast(eveName, self.bind(move |this, e| this._onMouseEvent(eveName, e)));
        }

        for eventType in publicEventTypes() {
            let name = eventType.clone();
            self._messageCenter.on(eventType, self.bind(move |this, event: &Value| this.trigger(&name, event.clone())));
        }

        let legacy = |this: &Rc<ECharts>, params: &Value| {
            if let Some(ecModel) = this.getModel() {
                handleLegacySelectEvents(this, &ecModel, params);
            }
        };
        self._messageCenter.on(states::SELECT_CHANGED_EVENT_TYPE, self.bind(legacy));
    }

    fn _onMouseEvent(&self, eveName: &'static str, e: &ElementEvent) {
        let Some(ecModel) = self.getModel() else { return };
        let el = e.target.as_ref();
        let mut params: Option<Object> = None;
        // no e.target when 'globalout'.
        if eveName == "globalout" {
            params = Some(Object::new());
        } else {
            let mut current = el.cloned();
            while let (None, Some(parent)) = (&params, &current) {
                let ecData = getECData(parent).borrow().clone();
                if let Some(dataIndex) = ecData.dataIndex {
                    let dataModel = ecData.dataModel.and_then(|model| model.upgrade());
                    let dataModel = dataModel.or_else(|| ecModel.getSeriesByIndex(ecData.seriesIndex?));
                    let dataParams = dataModel.map(|model| {
                        let mut dataParams = model.getDataParams(dataIndex, ecData.dataType.as_deref());
                        model.hooks.addDataParamsOfElement(&mut dataParams, parent);
                        dataParams
                    });
                    params = Some(dataParams.unwrap_or_default());
                }
                // If element has custom eventData of components
                else if let Some(eventData) = ecData.eventData {
                    params = Some(eventData);
                } else {
                    current = parent.hostTarget().or_else(|| parent.parent());
                }
            }
        }

        // Contract: if params prepared in mouse event,
        // these properties must be specified:
        // {
        //    componentType: string (component main type)
        //    componentIndex: number
        // }
        // Otherwise event query can not work.

        let Some(mut params) = params else { return };
        // Special handling for historic reason: when trigger by
        // markLine/markPoint/markArea, the componentType is
        // 'markLine'/'markPoint'/'markArea', but we should better
        // enable them to be queried by seriesIndex, since their
        // option is set in each series.
        let (componentType, componentIndex) = match params.at("componentType").as_str() {
            Some("markLine" | "markPoint" | "markArea") => ("series", params.at("seriesIndex").as_f64()),
            componentType => (componentType.unwrap_or(""), params.at("componentIndex").as_f64()),
        };
        let model = componentIndex.and_then(|index| ecModel.getComponent(componentType, Some(index as usize)));
        let view = model.as_ref().and_then(|model| self._viewOfModel(model));

        params.set("event", Value::Native(Rc::new(e.clone())));
        params.set("type", eveName);

        let packedEvent = Value::from(params);
        let eventInfo = EventInfo { targetEl: el.cloned(), packedEvent: packedEvent.clone(), model, view };
        self._eventProcessor.eventInfo.replace(Some(Rc::new(eventInfo)));

        self.trigger(eveName, packedEvent);
    }

    pub fn isDisposed(&self) -> bool {
        self._disposed.get()
    }

    pub fn clear(&self) {
        let opts = SetOptionOpts { notMerge: true, ..Default::default() };
        self.setOption(obj! { series: Vec::<Value>::new() }.into(), opts);
    }

    pub fn dispose(&self) {
        if self._warnDisposed() {
            return;
        }
        self._disposed.set(true);

        if let Some(ecModel) = self.getModel() {
            for views in [&self._componentsViews, &self._chartsViews] {
                // (Rust frees what is not used, so there is less to set to null than in upstream.)
                for view in views.list.take() {
                    view.hooks.dispose(&view, &ecModel, &self._api);
                }
                views.map.take();
            }
        }

        // Dispose after all views disposed
        self._zr.dispose();
        self._loadingFX.take();
        // It has models and elements, whose handlers can have the api, and views, whose tasks have it.
        self._api.innerStore().clear();

        instances.with_borrow_mut(|all| all.retain(|chart| !std::ptr::eq(chart.as_ptr(), self)));
    }

    /// Resize the chart
    pub fn resize(&self, opts: ResizeOpts) {
        if !self._ready("resize") {
            return;
        }

        self._zr.resize(opts.width, opts.height, opts.devicePixelRatio);

        // Resize loading effect
        let loadingFX = self._loadingFX.borrow().clone();
        if let Some(loadingFX) = loadingFX {
            (loadingFX.resize)();
        }

        let Some(ecModel) = self.getModel() else { return };

        let mut needPrepare = ecModel.resetOption(ResetOptionType::Media, &[]);

        // There is some real cases that:
        // chart.setOption(option, { lazyUpdate: true });
        // chart.resize();
        let pending = self.__pendingUpdate.take();
        needPrepare |= pending.is_some();
        let silent = opts.silent.unwrap_or(pending.is_some_and(|pending| pending.silent));

        {
            let _cycle = Cycle::begin(self);

            if needPrepare {
                self.prepare();
            }
            // Disable animation
            let mut animation = obj! { duration: 0 };
            animation.extend(opts.animation.as_object().unwrap_or(&Object::new()));
            self.update(&obj! { type: "resize", animation: animation }.into(), &UpdateLifecycleParams::default());
        }

        self.flushPendingActions(silent);

        self.triggerUpdatedEvent(silent);
    }

    /// Show loading effect
    /// @param name 'default' by default. It can be left out: `showLoading(cfg, undefined)`.
    /// @param cfg cfg of registered loading effect
    pub fn showLoading(&self, name: &Value, cfg: &Value) {
        if self._warnDisposed() {
            return;
        }

        let (name, cfg) = if name.as_object().is_some() { (&Value::Undefined, name) } else { (name, cfg) };
        let name = name.clone().or_falsy("default").to_js_string();

        self.hideLoading();
        let Some(loadingEffect) = loadingEffects.with_borrow(|effects| effects.get(&*name).copied()) else {
            error(&format!("Loading effects {name} not exists."));
            return;
        };
        let el = loadingEffect(&self._api, cfg);
        self._zr.add(&el.group);
        self._loadingFX.replace(Some(el));
    }

    /// Hide loading effect
    pub fn hideLoading(&self) {
        if self._warnDisposed() {
            return;
        }
        if let Some(loadingFX) = self._loadingFX.take() {
            self._zr.remove(&loadingFX.group);
        }
    }

    pub fn makeActionFromEvent(&self, eventObj: &Value) -> Value {
        let mut payload = eventObj.as_object().cloned().unwrap_or_default();
        let actionType = connectionEventTypes().into_iter().find(|(eventType, _)| eventObj.get("type").is(eventType));
        payload.set("type", actionType.map(|(_, actionType)| actionType));
        payload.into()
    }

    pub fn dispatchAction(&self, payload: Value, opt: DispatchActionOpt) {
        if self._warnDisposed() {
            return;
        }

        if payload.get("type").as_str().and_then(getAction).is_none() {
            return;
        }

        // Avoid dispatch action before setOption. Especially in `connect`.
        if self._model.borrow().is_none() {
            return;
        }

        // May dispatchAction in rendering procedure
        if self.__flagInMainProcess.get() {
            self._pendingActions.borrow_mut().push_back(payload);
            return;
        }

        self.doDispatchAction(payload, opt.silent);

        if opt.flush {
            self._zr.flush();
        }

        self.flushPendingActions(opt.silent);

        self.triggerUpdatedEvent(opt.silent);
    }

    pub fn updateLabelLayout(&self) {
        if let Some(ecModel) = self.getModel() {
            // Not adding series labels.
            // TODO
            triggerLifecycle(LifecycleEvent::SeriesLayoutlabels, &ecModel, &self._api, &<_>::default());
        }
    }

    /// @param params `{seriesIndex, data}`
    pub fn appendData(&self, params: &Value) {
        if self._warnDisposed() {
            return;
        }

        let Some(ecModel) = self.getModel() else { return };
        let seriesIndex = params.get("seriesIndex").as_f64().unwrap_or(0.0) as usize;
        let seriesModel = ecModel.getSeriesByIndex(seriesIndex);
        let Some(seriesModel) = seriesModel.filter(|_| params.get("data").truthy()) else {
            error("`appendData` needs data and the index of a series.");
            return;
        };

        seriesModel.appendData(params.get("data"));

        // NOTICE:
        // `appendData` does not support to update axis scale extent of coordinate
        // systems. In the expected usage of `appendData`, the initial extent of
        // coordinate system should be explicitly specified (by `xxxAxis.data` for
        // 'category' axis or by `xxxAxis.min/max` for other axes). Otherwise, if
        // the extent keep changing while `appendData`, the location of the painted
        // graphic elements have to be changed frequently.
        self._scheduler.unfinished.set(true);

        self._zr.wakeUp();
    }

    // ------------------------------------------------------------------ upstream: `internalField`

    fn prepare(&self) {
        let ecModel = self._getModel();
        resetCachePerECPrepare(&ecModel);

        let scheduler = &self._scheduler;

        scheduler.restorePipelines(&ecModel);
        scheduler.prepareStageTasks(&ecModel);

        self.prepareView(&ecModel, true);
        self.prepareView(&ecModel, false);

        scheduler.plan();
    }

    /// Prepare view instances of charts and components
    fn prepareView(&self, ecModel: &Rc<GlobalModel>, isComponent: bool) {
        let views = if isComponent { &self._componentsViews } else { &self._chartsViews };
        let zr = &self._zr;
        let api = &self._api;

        views.list.borrow().iter().for_each(|view| view.__alive.set(false));

        let doPrepare = |model: &Rc<ComponentModel>| {
            // By default view will be reused if possible for the case that `setOption` with "notMerge"
            // mode and need to enable transition animation. (Usually, when they have the same id, or
            // especially no id but have the same type & name & index. See the `model.id` generation
            // rule in `makeIdAndName` and `viewId` generation rule here).
            // But in `replaceMerge` mode, this feature should be able to disabled when it is clear that
            // the new model has nothing to do with the old model.
            // This command should not work twice.
            let requireNewView = model.__requireNewView.replace(false);
            // Consider: id same and type changed.
            let viewId = Str::from(format!("_ec_{}_{}", model.id, model.type_()));
            let known = views.map.borrow().get(&viewId).cloned().filter(|_| !requireNewView);
            let view = known.or_else(|| {
                let view = createView(model)?;
                view.hooks.init(&view, ecModel, api);
                views.map.borrow_mut().insert(viewId.clone(), view.clone());
                views.list.borrow_mut().push(view.clone());
                zr.add(&view.group);
                Some(view)
            });
            let Some(view) = view else {
                // (`dataset` and others only have a model.)
                if model.isSeries() {
                    error(&format!("{} does not exist.", model.subType));
                }
                return;
            };

            model.__viewId.replace(viewId.clone());
            view.__id.replace(viewId);
            view.__alive.set(true);
            view.__model.replace(Rc::downgrade(model));
            let info = (model.mainType.clone(), model.componentIndex);
            view.group.inner::<ViewRootGroup>().__ecComponentInfo.replace(Some(info));
            if !isComponent {
                self._scheduler.prepareView(&view, model, ecModel);
            }
        };

        if isComponent {
            let mut models = Vec::new();
            ecModel.eachComponentOfAll(|componentType, model, _| {
                if *componentType != "series" {
                    models.push(model.clone());
                }
            });
            models.iter().for_each(doPrepare);
        } else {
            let mut models = Vec::new();
            ecModel.eachSeries(|model, _| models.push(model.clone()));
            models.iter().for_each(doPrepare);
        }

        let (alive, removed) = views.list.take().into_iter().partition::<Vec<_>, _>(|view| view.__alive.get());
        views.list.replace(alive);
        for view in removed {
            if !isComponent {
                view.renderTask().dispose();
            }
            zr.remove(&view.group);
            view.hooks.dispose(&view, ecModel, api);
            let mut map = views.map.borrow_mut();
            if map.get(&*view.__id.borrow()).is_some_and(|known| Rc::ptr_eq(known, &view)) {
                map.remove(&*view.__id.borrow());
            }
            view.group.inner::<ViewRootGroup>().__ecComponentInfo.take();
        }
    }

    fn _viewOfModel(&self, model: &ComponentModel) -> Option<Rc<View>> {
        if model.isSeries() { self._chartsViews.ofModel(model) } else { self._componentsViews.ofModel(model) }
    }

    fn updateDirectly(&self, method: &str, payload: &Value, mainType: &str, subType: &str) {
        let ecModel = self._getModel();

        ecModel.setUpdatePayload(payload.clone());

        let callView = |view: &Rc<View>| {
            let Some(model) = view.model().filter(|_| view.__alive.get()) else { return };
            let (hooks, api) = (&view.hooks, &self._api);
            match method {
                "highlight" if view.isChart => hooks.highlight(view, &model, &ecModel, api, payload),
                "downplay" if view.isChart => hooks.downplay(view, &model, &ecModel, api, payload),
                "updateView" => hooks.updateView(view, &model, &ecModel, api, payload),
                "updateLayout" => hooks.updateLayout(view, &model, &ecModel, api, payload),
                "updateVisual" => hooks.updateVisual(view, &model, &ecModel, api, payload),
                method => hooks.callMethod(view, method, &model, &ecModel, api, payload),
            }
        };

        // broadcast (e.g., for ':updateAxisPointer')
        if mainType.is_empty() {
            // FIXME
            // Chart will not be update directly here, except set dirty.
            // But there is no such scenario now.
            self._componentsViews.all().iter().chain(&self._chartsViews.all()).for_each(callView);
            return;
        }

        let condition = makeQueryConditionKindA(payload, mainType, subType);

        let excludeSeriesId = payload.get("excludeSeriesId");
        let excluded: Vec<Str> = if excludeSeriesId.is_nullish() {
            Vec::new()
        } else {
            normalizeToArray(excludeSeriesId).iter().filter_map(convertOptionIdName).collect()
        };

        // If dispatchAction before setOption, do nothing.
        let models = ecModel.queryComponents(&condition);
        let models = || models.iter().filter(|model| !excluded.contains(&model.id));
        let isHighlight = payload.get("type").is(HIGHLIGHT_ACTION_TYPE);
        let notBlur = payload.get("notBlur").truthy();

        for model in models() {
            if isHighDownPayload(payload) {
                if model.isSeries() {
                    if isHighlight && !notBlur && !model.get(["emphasis", "disabled"]).truthy() {
                        blurSeriesFromHighlightPayload(model, payload, &self._api);
                    }
                } else {
                    let mainType = Some(&*model.mainType);
                    let componentIndex = Some(model.componentIndex);
                    let name = payload.get("name").as_str();
                    let found = findComponentHighDownDispatchers(mainType, componentIndex, name, &self._api);
                    if isHighlight && found.focusSelf && !notBlur {
                        blurComponent(mainType, componentIndex, &self._api);
                    }
                    // PENDING:
                    // Whether to put this "enter emphasis" code in `ComponentView`,
                    // which will be the same as `ChartView` but might be not necessary
                    // and will be far from this logic.
                    for dispatcher in found.dispatchers.iter().flatten() {
                        if isHighlight {
                            states::enterEmphasis(dispatcher, None);
                        } else {
                            states::leaveEmphasis(dispatcher, None);
                        }
                    }
                }
            } else if isSelectChangePayload(payload) {
                // TODO geo
                if model.isSeries() {
                    toggleSelectionFromPayload(model, payload);
                    updateSeriesElementSelection(model);
                    self.markStatusToUpdate();
                }
            }
        }

        models().filter_map(|model| self._viewOfModel(model)).for_each(|view| callView(&view));
    }

    /// upstream: `updateMethods`
    fn callUpdateMethod(&self, method: &str, payload: &Value) {
        match method {
            "prepareAndUpdate" => {
                self.prepare();
                // Needs to mark option changed if newOption is given.
                // It's from MagicType.
                // TODO If use a separate flag optionChanged in payload?
                let optionChanged = !payload.get("newOption").is_nullish();
                self.update(payload, &UpdateLifecycleParams { optionChanged, ..Default::default() });
            }
            "update" | "updateLayout" => self.update(payload, &UpdateLifecycleParams::default()),
            "updateTransform" => self.updateTransform(payload),
            "updateView" => self.updateView(payload),
            "updateVisual" => self.updateVisual(payload),
            _ => error(&format!("Unknown update method {method}")),
        }
    }

    fn update(&self, payload: &Value, updateParams: &UpdateLifecycleParams) {
        // update before setOption
        let Some(ecModel) = self.getModel() else { return };
        let api = &self._api;
        let zr = &self._zr;
        let scheduler = &self._scheduler;

        resetCachePerECFullUpdate(&ecModel);
        ecModel.setUpdatePayload(payload.clone());

        scheduler.restoreData(&ecModel, Some(payload));

        scheduler.performSeriesTasks(&ecModel);

        // TODO
        // Save total ecModel here for undo/redo (after restoring data and before processing data).
        // Undo (restoration of total ecModel) can be carried out in 'action' or outside API call.

        // Create new coordinate system each update
        // In LineView may save the old coordinate system and use it to get the original point.
        self._coordSysMgr.create(&ecModel, api);

        triggerLifecycle(LifecycleEvent::CoordsysAftercreate, &ecModel, api, updateParams);

        scheduler.performDataProcessorTasks(&ecModel, Some(payload));

        // Current stream render is not supported in data process. So we can update
        // stream modes after data processing, where the filtered data is used to
        // determine whether to use progressive rendering.
        self.updateStreamModes(&ecModel);

        // We update stream modes before coordinate system updated, then the modes info
        // can be fetched when coord sys updating (consider the barGrid extent fix). But
        // the drawback is the full coord info can not be fetched. Fortunately this full
        // coord is not required in stream mode updater currently.
        self._coordSysMgr.update(&ecModel, api);

        clearColorPalette(&ecModel);
        scheduler.performVisualTasks(&ecModel, Some(payload), PerformStageTaskOpt::default());

        // Set background and dark mode before rendering, because they affect auto-color-determination
        // in zrender Text, and consequently affect the bounding rect if stroke is added.
        let backgroundColor = ecModel.get("backgroundColor").or_falsy("transparent");
        zr.setBackgroundColor(backgroundColor);
        // Force set dark mode.
        let darkMode = ecModel.get("darkMode");
        if !darkMode.is_nullish() && !darkMode.is("auto") {
            zr.setDarkMode(darkMode.truthy());
        }

        self.render(&ecModel, payload, updateParams, ChartMethod::Render);

        triggerLifecycle(LifecycleEvent::Afterupdate, &ecModel, api, updateParams);
    }

    /// PENDING: See INCONSISTENCY_OF_BRUSH_SELECTED_EVENT_IN_UPDATE_TRANSFORM
    fn updateTransform(&self, payload: &Value) {
        // update before setOption
        let Some(ecModel) = self.getModel() else { return };
        let api = &self._api;

        ecModel.setUpdatePayload(payload.clone());

        // Currently, not call render of components. Geo render cost a lot.
        for view in self._componentsViews.all() {
            if let Some(model) = view.model().filter(|_| view.__alive.get()) {
                view.hooks.updateTransform(&view, &model, &ecModel, api, payload);
            }
        }

        let mut seriesDirtyMap = HashSet::new();
        for seriesModel in shownSeries(&ecModel) {
            let Some(chartView) = self._chartsViews.ofModel(&seriesModel) else { continue };
            // Use the progressive pass if enabled, where each frame renders only a small amount.
            // And `ISymbolDraw['updateLayout']` and `ILineDraw['updateLayout']` do not support
            // progressive case.
            let update = seriesModel.series.pipelineContext.get().progressiveRender
                || chartView.hooks.updateTransform(&chartView, &seriesModel, &ecModel, api, payload).unwrap_or(true);
            if update {
                seriesDirtyMap.insert(seriesModel.uid.clone());
            }
        }

        // Palette should not be cleared, otherwise the variation of dirty series
        // can cause color change unexpectedly.
        // clearColorPalette(ecModel);

        // NOTICE: series data tasks must NOT be dirty, otherwise series data will be recreated.

        // Keep pipe to the exist pipeline because it depends on the render task of the full pipeline.
        let opt = PerformStageTaskOpt { setDirty: true, dirtyMap: Some(&seriesDirtyMap), ..Default::default() };
        self._scheduler.performVisualTasks(&ecModel, Some(payload), opt);

        let updateParams = UpdateLifecycleParams::default();
        self.renderSeries(&ecModel, Some((payload, ChartMethod::Render)), &updateParams, Some(&seriesDirtyMap));

        triggerLifecycle(LifecycleEvent::Afterupdate, &ecModel, api, &updateParams);
    }

    fn updateView(&self, payload: &Value) {
        // update before setOption
        let Some(ecModel) = self.getModel() else { return };

        ecModel.setUpdatePayload(payload.clone());

        clearColorPalette(&ecModel);

        // Keep pipe to the exist pipeline because it depends on the render task of the full pipeline.
        let opt = PerformStageTaskOpt { setDirty: true, ..Default::default() };
        self._scheduler.performVisualTasks(&ecModel, Some(payload), opt);

        let updateParams = UpdateLifecycleParams::default();
        self.render(&ecModel, payload, &updateParams, ChartMethod::UpdateView);

        triggerLifecycle(LifecycleEvent::Afterupdate, &ecModel, &self._api, &updateParams);
    }

    fn updateVisual(&self, payload: &Value) {
        // update before setOption
        let Some(ecModel) = self.getModel() else { return };
        let api = &self._api;

        ecModel.setUpdatePayload(payload.clone());

        // clear all visual
        ecModel.eachSeries(|seriesModel, _| seriesModel.getData().clearAllVisual());

        clearColorPalette(&ecModel);

        // Perform visual
        // Keep pipe to the exist pipeline because it depends on the render task of the full pipeline.
        let opt = PerformStageTaskOpt { visualType: Some(VisualType::Visual), setDirty: true, ..Default::default() };
        self._scheduler.performVisualTasks(&ecModel, Some(payload), opt);

        // FIXME: `visualType` may be removed, since it conflicts with `priority` of task. `updateVisual`
        // can be altered to start the pipeline with a certain priority, rather than only execute tasks
        // with `visualType: 'visual'`, otherwise, PRIORITY_VISUAL_POST_CHART_LAYOUT is omitted in this
        // case. Currently, only "brush" uses `updateVisual`, and it works by coincidence.

        for view in self._componentsViews.all().into_iter().chain(self._chartsViews.all()) {
            if let Some(model) = view.model().filter(|_| view.__alive.get()) {
                view.hooks.updateVisual(&view, &model, &ecModel, api, payload);
            }
        }

        triggerLifecycle(LifecycleEvent::Afterupdate, &ecModel, api, &UpdateLifecycleParams::default());
    }

    fn doDispatchAction(&self, mut payload: Value, silent: bool) {
        let ecModel = self._getModel();
        let api = &self._api;
        let Some(actionInfo) = payload.get("type").as_str().and_then(getAction) else { return };
        let escapeConnect = payload.get("escapeConnect").clone();

        // `mainType.subType:method`
        let (cptType, updateMethod) = match actionInfo.update.rsplit_once(':') {
            Some((cptType, method)) => (Some(parseClassType(cptType)), method),
            None => (None, actionInfo.update),
        };

        let mut eventObjBatch: Vec<Value> = Vec::new();
        let mut eventObj: Option<Object> = None;
        let mut actionResultBatch: Vec<Object> = Vec::new();
        let batched = payload.get("batch").truthy();

        {
            let _cycle = Cycle::begin(self);

            // Batch action
            let mut payloads = if batched {
                let batch = payload.get("batch").as_array().unwrap_or(&[]);
                let own = payload.as_object().cloned().unwrap_or_default();
                let item = |item: &Value| {
                    let mut item = item.as_object().cloned().unwrap_or_default();
                    item.defaults(&own);
                    item.set("batch", Value::Null);
                    Value::from(item)
                };
                batch.iter().map(item).collect()
            } else {
                vec![payload.clone()]
            };

            let isSelectChange = isSelectChangePayload(&payload);
            let isHighDown = isHighDownPayload(&payload);

            // Only leave blur once if there are multiple batches.
            if isHighDown {
                allLeaveBlur(api);
            }

            for batchItem in &mut payloads {
                // Action can specify the event by return it.
                let actionResult = (actionInfo.action)(batchItem, &ecModel, api);
                if let Some(changed) = ecModel.changedPayload.take() {
                    *batchItem = changed;
                    if !batched {
                        payload = batchItem.clone();
                    }
                }
                // (With `refineEvent`, upstream keeps the event of the first item for all of them. It is only for
                // `connect`.)
                if actionInfo.refineEvent.is_some() {
                    actionResultBatch.push(actionResult.unwrap_or_default());
                } else {
                    eventObj = actionResult;
                }
                let eventObj = eventObj.get_or_insert_with(|| batchItem.as_object().cloned().unwrap_or_default());
                eventObj.set("type", actionInfo.nonRefinedEventType.clone());
                eventObjBatch.push(eventObj.clone().into());

                // light update does not perform data process, layout and visual.
                if isHighDown {
                    let queryOptionMap = preParseFinder(&payload, None).queryOptionMap;
                    let componentMainType = queryOptionMap.first().map_or("series", |(mainType, _)| mainType);
                    self.updateDirectly(updateMethod, batchItem, componentMainType, "");
                    self.markStatusToUpdate();
                } else if isSelectChange {
                    // At present `dispatchAction({ type: 'select', ... })` is not supported on components.
                    // geo still use 'geoselect'.
                    self.updateDirectly(updateMethod, batchItem, "series", "");
                    self.markStatusToUpdate();
                } else if let Some((main, sub)) = cptType {
                    self.updateDirectly(updateMethod, batchItem, main, sub);
                }
            }

            if updateMethod != "none" && !isHighDown && !isSelectChange && cptType.is_none() {
                // Still dirty
                if self.__pendingUpdate.take().is_some() {
                    self.prepare();
                    self.update(&payload, &UpdateLifecycleParams::default());
                } else {
                    self.callUpdateMethod(updateMethod, &payload);
                }
            }
        }

        if silent {
            return;
        }

        // Follow the rule of action batch
        let eventType = actionInfo.nonRefinedEventType.clone();
        let eventObj = if batched {
            obj! { type: eventType.clone(), escapeConnect: escapeConnect, batch: eventObjBatch }.into()
        } else {
            eventObjBatch.into_iter().next().unwrap_or_default()
        };

        let refinedEvent = actionInfo.refineEvent.map(|refineEvent| {
            let mut refinedEvent = obj! { type: actionInfo.refinedEventType.clone() };
            refinedEvent.defaults(&refineEvent(&actionResultBatch, &payload, &ecModel, api));
            refinedEvent.set("fromAction", payload.get("type").clone());
            refinedEvent.set("fromActionPayload", payload.clone());
            refinedEvent.set("escapeConnect", true);
            Value::from(refinedEvent)
        });

        // - If `refineEvent` created a `refinedEvent`, `eventObj` (replicated from the original payload)
        //  is still needed to be triggered for the feature `connect`. But it will not be triggered to
        //  users in this case.
        // - If no `refineEvent` used, `eventObj` will be triggered for both `connect` and users.
        self._messageCenter.trigger(&eventType, &eventObj);
        if let Some(refinedEvent) = refinedEvent {
            self._messageCenter.trigger(&actionInfo.refinedEventType, &refinedEvent);
        }
    }

    fn flushPendingActions(&self, silent: bool) {
        loop {
            let payload = self._pendingActions.borrow_mut().pop_front();
            let Some(payload) = payload.filter(|_| !self._disposed.get()) else { break };
            self.doDispatchAction(payload, silent);
        }
    }

    fn updateStreamModes(&self, ecModel: &GlobalModel) {
        for seriesModel in shownSeries(ecModel) {
            if let Some(view) = self._chartsViews.ofModel(&seriesModel) {
                self._scheduler.updateStreamModes(&seriesModel, &view);
            }
        }
    }

    fn triggerUpdatedEvent(&self, silent: bool) {
        if !silent {
            self.trigger("updated", Value::Undefined);
        }
    }

    /// Event `rendered` is triggered when zr
    /// rendered. It is useful for realtime
    /// snapshot (reflect animation).
    ///
    /// Event `finished` is triggered when:
    /// (1) zrender rendering finished.
    /// (2) initial animation finished.
    /// (3) progressive rendering finished.
    /// (4) no pending action.
    /// (5) no delayed setOption needs to be processed.
    fn bindRenderedEvent(&self) {
        let onRendered = |this: &Rc<ECharts>, event: &ElementEvent| {
            this._paintTime.set(event.data.at("elapsedTime").to_number());
            this.trigger("rendered", event.data.clone().into());
            // The `finished` event should not be triggered repeatedly,
            // so it should only be triggered when rendering indeed happens
            // in zrender. (Consider the case that dispatchAction is keep
            // triggering when mouse move).
            if
            // Although zr is dirty if initial animation is not finished
            // and this checking is called on frame, we also check
            // animation finished for robustness.
            this._zr.animation.isFinished()
                && this.__pendingUpdate.borrow().is_none()
                && !this._scheduler.unfinished.get()
                && this._pendingActions.borrow().is_empty()
            {
                this.trigger("finished", Value::Undefined);
            } else {
                // Make sure this method can be entered again in next frames.
                this._zr.refresh();
            }
        };
        self._zr.handler.events.on("rendered", self.bind(onRendered));
    }

    fn bindMouseEvent(&self) {
        let events = &self._zr.handler.events;
        let onHover = |handle: fn(&El, &ElementEvent, &Api)| {
            self.bind(move |this, e: &ElementEvent| {
                if let Some(dispatcher) = findEventDispatcher(e.target.as_ref(), isHighDownDispatcher, false) {
                    // (There is no element before `setOption` has been called.)
                    handle(&dispatcher, e, &this._api);
                    this.markStatusToUpdate();
                }
            })
        };
        events.on("mouseover", onHover(handleGlobalMouseOverForHighDown));
        events.on("mouseout", onHover(handleGlobalMouseOutForHighDown));
        let onClick = |this: &Rc<ECharts>, e: &ElementEvent| {
            let hasData = |target: &El| getECData(target).borrow().dataIndex.is_some();
            if let Some(dispatcher) = findEventDispatcher(e.target.as_ref(), hasData, true) {
                let actionType = if getECElement(&dispatcher).selected.get() { "unselect" } else { "select" };
                let ecData = getECData(&dispatcher).borrow().clone();
                this._api.dispatchAction(
                    obj! {
                        type: actionType,
                        dataType: ecData.dataType,
                        dataIndexInside: ecData.dataIndex,
                        seriesIndex: ecData.seriesIndex,
                        isFromClick: true,
                    }
                    .into(),
                );
            }
        };
        events.on("click", self.bind(onClick));
    }

    fn render(
        &self,
        ecModel: &Rc<GlobalModel>,
        payload: &Value,
        updateParams: &UpdateLifecycleParams,
        method: ChartMethod,
    ) {
        allocateZlevels(ecModel);

        self.renderComponents(ecModel, payload);

        self._chartsViews.all().iter().for_each(|chart| chart.__alive.set(false));

        self.renderSeries(ecModel, Some((payload, method)), updateParams, None);

        // Remove groups of unrendered charts
        for chart in self._chartsViews.all() {
            if !chart.__alive.get() {
                chart.hooks.remove(&chart, ecModel, &self._api);
            }
        }
    }

    fn renderComponents(&self, ecModel: &Rc<GlobalModel>, payload: &Value) {
        for componentView in self._componentsViews.all() {
            let Some(componentModel) = componentView.model() else { continue };
            clearStates(&componentView);

            componentView.hooks.render(&componentView, &componentModel, ecModel, &self._api, payload);

            updateZ(&componentModel, &componentView);

            updateStates(&componentModel, &componentView);
        }
    }

    /// Render each chart and component
    ///
    /// @param payload None is `'remain'` in upstream: the render tasks keep theirs.
    /// @param dirtyMap The uid of the series to render again
    fn renderSeries(
        &self,
        ecModel: &Rc<GlobalModel>,
        payload: Option<(&Value, ChartMethod)>,
        updateParams: &UpdateLifecycleParams,
        dirtyMap: Option<&HashSet<Str>>,
    ) {
        let api = &self._api;
        let scheduler = &self._scheduler;
        let remain = payload.is_none();
        let updateParams = &UpdateLifecycleParams { updatedSeries: ecModel.getSeries(), remain, ..updateParams.clone() };

        // TODO progressive?
        triggerLifecycle(LifecycleEvent::SeriesBeforeupdate, ecModel, api, updateParams);

        let mut unfinished = false;

        // Render all charts
        for seriesModel in shownSeries(ecModel) {
            let Some(chartView) = self._chartsViews.ofModel(&seriesModel) else { continue };
            chartView.__alive.set(true);

            let renderTask = chartView.renderTask();
            if let Some((payload, updateMethod)) = payload {
                scheduler.updatePayload(renderTask, Some(payload));
                renderTask.context.borrow_mut().updateMethod = updateMethod;
            }

            // TODO states on marker.
            clearStates(&chartView);

            if dirtyMap.is_some_and(|dirtyMap| dirtyMap.contains(&seriesModel.uid)) {
                renderTask.dirty();
            }
            if renderTask.perform(&scheduler.getPerformArgs(renderTask, false)) {
                unfinished = true;
            }

            chartView.group.silent.set(seriesModel.get("silent").truthy());
            // Should not call markRedraw on group, because it will disable zrender
            // incremental render (always render from the __startIndex each frame)
            // chartView.group.markRedraw();

            updateBlend(&seriesModel, &chartView);

            // Without a selected datum, new elements are not selected, and the others have not changed.
            if !remain || seriesModel.option().get("selectedMap").truthy() {
                updateSeriesElementSelection(&seriesModel);
            }
        }

        scheduler.unfinished.set(unfinished || scheduler.unfinished.get());

        triggerLifecycle(LifecycleEvent::SeriesLayoutlabels, ecModel, api, updateParams);

        // transition after label is layouted.
        triggerLifecycle(LifecycleEvent::SeriesTransition, ecModel, api, updateParams);

        for seriesModel in shownSeries(ecModel) {
            let Some(chartView) = self._chartsViews.ofModel(&seriesModel) else { continue };
            // Update Z after labels updated. Before applying states.
            updateZ(&seriesModel, &chartView);

            // NOTE: Update states after label is updated.
            // label should be in normal status when layouting.
            updateStates(&seriesModel, &chartView);
        }

        // If use hover layer
        self.updateHoverLayerStatus(ecModel);

        triggerLifecycle(LifecycleEvent::SeriesAfterupdate, ecModel, api, updateParams);
    }

    fn markStatusToUpdate(&self) {
        self.__needsUpdateStatus.set(true);
        // Wake up zrender if it's sleep. Let it update states in the next frame.
        self._zr.wakeUp();
    }

    fn applyChangedStates(&self) {
        if !self.__needsUpdateStatus.get() {
            return;
        }

        self._zr.storage.traverse(&mut |el| {
            // Not applied on removed elements, it may still in fading.
            if !isElementRemoved(el) {
                applyElementStates(el);
            }
            false
        });

        self.__needsUpdateStatus.set(false);
    }

    fn updateHoverLayerStatus(&self, ecModel: &GlobalModel) {
        // (The default is in the global default option.)
        let threshold = ecModel.get("hoverLayerThreshold").to_number();
        let mut elCount = 0.0;
        self._zr.storage.getRoots().iter().for_each(|root| countElements(root, threshold, &mut elCount));
        let shouldUseHoverLayer = elCount > threshold;

        if self._usingTHL.get() || shouldUseHoverLayer {
            for seriesModel in shownSeries(ecModel) {
                if seriesModel.hooks.seriesProps().preventUsingHoverLayer {
                    continue;
                }
                let Some(chartView) = self._chartsViews.ofModel(&seriesModel) else { continue };
                if chartView.__alive.get() {
                    chartView.eachRendered(&mut |el| {
                        // NOTICE: Do not call any method that can set REDRAW_BIT,
                        // otherwise progressive rendering is broken.
                        let mut elStates = el.states.borrow_mut();
                        if let Some(emphasis) = elStates.get_mut("emphasis").and_then(Value::object_mut) {
                            if emphasis.at("hoverLayer").as_f64() != Some(HOVER_LAYER_FOR_INCREMENTAL) {
                                let hoverLayer =
                                    if shouldUseHoverLayer { HOVER_LAYER_FROM_THRESHOLD } else { HOVER_LAYER_NO };
                                emphasis.set("hoverLayer", hoverLayer);
                            }
                        }
                        false
                    });
                }
            }
            self._usingTHL.set(shouldUseHoverLayer);
        }
    }

    /// upstream: `connectedGroups[chart.group]`
    fn _isConnected(&self) -> bool {
        let group = self.group.borrow();
        group.as_ref().is_some_and(|group| connectedGroups.with_borrow(|groups| groups.contains(group)))
    }

    fn enableConnect(&self) {
        for (eventType, _) in connectionEventTypes() {
            let handler = |chart: &Rc<ECharts>, event: &Value| {
                if !chart._isConnected() || chart.__connectUpdateStatus.get() == ConnectStatus::Pending {
                    return;
                }
                if event.get("escapeConnect").truthy() {
                    return;
                }

                let action = chart.makeActionFromEvent(event);
                let otherCharts: Vec<Rc<ECharts>> = getInstances()
                    .into_iter()
                    .filter(|other| !Rc::ptr_eq(other, chart) && *other.group.borrow() == *chart.group.borrow())
                    .collect();

                otherCharts.iter().for_each(|chart| chart.__connectUpdateStatus.set(ConnectStatus::Pending));
                for otherChart in &otherCharts {
                    if otherChart.__connectUpdateStatus.get() != ConnectStatus::Updating {
                        otherChart.dispatchAction(action.clone(), DispatchActionOpt::default());
                    }
                }
                otherCharts.iter().for_each(|chart| chart.__connectUpdateStatus.set(ConnectStatus::Updated));
            };
            self._messageCenter.on(eventType, self.bind(handler));
        }
    }
}

fn clearColorPalette(ecModel: &GlobalModel) {
    ecModel.clearColorPalette();
    ecModel.eachSeries(|seriesModel, _| seriesModel.clearColorPalette());
}

/// Allocate zlevels for series and components
fn allocateZlevels(ecModel: &GlobalModel) {
    struct ZLevelItem {
        z: f64,
        zlevel: f64,
        model: Rc<ComponentModel>,
        key: Str,
    }
    let mut componentZLevels = Vec::new();
    let mut seriesZLevels = Vec::new();
    let mut hasSeparateZLevel = false;
    ecModel.eachComponentOfAll(|componentType, componentModel, _| {
        let zlevel = componentModel.get("zlevel").or_falsy(0.0).to_number();
        let z = componentModel.get("z").or_falsy(0.0).to_number();
        let key = componentModel.hooks.getZLevelKey(componentModel);
        hasSeparateZLevel |= !key.is_empty();
        let list = if *componentType == "series" { &mut seriesZLevels } else { &mut componentZLevels };
        list.push(ZLevelItem { z, zlevel, model: componentModel.clone(), key });
    });

    if !hasSeparateZLevel {
        return;
    }
    // Series after component
    let mut zLevels = componentZLevels;
    zLevels.extend(seriesZLevels);
    let mut lastSeriesZLevel: Option<f64> = None;
    let mut lastSeriesKey = Str::from("");

    zLevels.sort_by(|a, b| {
        let (a, b) = if a.zlevel == b.zlevel { (a.z, b.z) } else { (a.zlevel, b.zlevel) };
        jsMath::compare(a, b)
    });
    for item in zLevels {
        let mut zlevel = item.zlevel;
        if let Some(last) = lastSeriesZLevel {
            zlevel = jsMath::max(last, zlevel);
        }
        if !item.key.is_empty() {
            if Some(zlevel) == lastSeriesZLevel && item.key != lastSeriesKey {
                zlevel += 1.0;
            }
            lastSeriesKey = item.key.clone();
        } else if !lastSeriesKey.is_empty() {
            if Some(zlevel) == lastSeriesZLevel {
                zlevel += 1.0;
            }
            lastSeriesKey = "".into();
        }
        lastSeriesZLevel = Some(zlevel);
        item.model.setZLevel(zlevel);
    }
}

fn applyElementStates(el: &El) {
    let ec = getECElement(el);
    // Keep other states.
    let mut newStates: Vec<Str> = el
        .currentStates
        .borrow()
        .iter()
        .filter(|stateName| !matches!(&***stateName, "emphasis" | "blur" | "select"))
        .cloned()
        .collect();

    {
        // Only use states when it's exists.
        let elStates = el.states.borrow();
        if ec.selected.get() && elStates.at("select").truthy() {
            newStates.push("select".into());
        }
        if ec.hoverState.get() == HOVER_STATE_EMPHASIS && elStates.at("emphasis").truthy() {
            newStates.push("emphasis".into());
        } else if ec.hoverState.get() == HOVER_STATE_BLUR && elStates.at("blur").truthy() {
            newStates.push("blur".into());
        }
    }
    el.useStates(&newStates, false, false);
}

/// Counts what is no group, up to the first one beyond `limit`. This runs in every frame of a progressive rendering.
fn countElements(el: &El, limit: f64, count: &mut f64) {
    if !el.isGroup() {
        *count += 1.0;
        return;
    }
    let mut i = 0;
    while let Some(child) = el.childAt(i).filter(|_| *count <= limit) {
        countElements(&child, limit, count);
        i += 1;
    }
}

/// Update chart and blend.
fn updateBlend(seriesModel: &SeriesModel, chartView: &View) {
    let blendMode = seriesModel.get("blendMode").or_falsy(Value::Null);
    chartView.eachRendered(&mut |el| {
        // NOTICE: Do not call any method that can set REDRAW_BIT,
        // otherwise progressive rendering is broken.

        // FIXME marker and other components
        if !el.isGroup() {
            // DON'T mark the element dirty. In case element is incremental and don't want to rerender.
            el.setBlend(&blendMode);
        }
        false
    });
}

fn updateZ(model: &ComponentModel, view: &View) {
    if model.preventAutoZ.get() {
        return;
    }
    let [z, zlevel] = retrieveZInfo(model);
    // Set z and zlevel
    view.eachRendered(&mut |el| {
        traverseUpdateZ(el, z, zlevel);
        // Don't traverse the children because it has been traversed in _updateZ.
        true
    });
}

/// Clear states without animation.
// TODO States on component.
fn clearStates(view: &View) {
    view.eachRendered(&mut |el| {
        // Not applied on removed elements, it may still in fading.
        if isElementRemoved(el) {
            return false;
        }

        el.stateTransition.take();
        for attached in [el.getTextContent(), el.getTextGuideLine()].into_iter().flatten() {
            attached.stateTransition.take();
        }

        // TODO If el is incremental.
        if el.hasState() {
            let currentStates = el.currentStates.borrow().clone();
            el.prevStates.replace(currentStates);
            el.clearStates(false);
        } else {
            el.prevStates.take();
        }
        false
    });
}

fn updateStates(model: &ComponentModel, view: &View) {
    let stateAnimationModel = model.getModel("stateAnimation");
    let enableAnimation = model.isAnimationEnabled();
    let duration = stateAnimationModel.get("duration").to_number();
    let stateTransition = (duration > 0.0).then(|| ElementAnimateConfig {
        duration: Some(duration),
        delay: stateAnimationModel.get("delay").as_f64(),
        easing: parseEasing(&stateAnimationModel.get("easing")),
        ..Default::default()
    });
    view.eachRendered(&mut |el| {
        if !el.states.borrow().at("emphasis").truthy() {
            return false;
        }
        // Not applied on removed elements, it may still in fading.
        if isElementRemoved(el) {
            return false;
        }

        if el.asPath().is_some() {
            savePathStates(el);
        }

        // Only updated on changed element. In case element is incremental and don't want to rerender.
        // TODO, a more proper way?
        if el.__dirty.get() != 0 {
            let prevStates = el.prevStates.borrow().clone();
            // Restore states without animation
            if !prevStates.is_empty() {
                el.useStates(&prevStates, false, false);
            }
        }

        // Update state transition and enable animation again.
        if enableAnimation {
            el.stateTransition.replace(stateTransition.clone());
            // TODO Is it necessary to animate label?
            for attached in [el.getTextContent(), el.getTextGuideLine()].into_iter().flatten() {
                attached.stateTransition.replace(stateTransition.clone());
            }
        }

        // Use highlighted and selected flag to toggle states.
        if el.__dirty.get() != 0 {
            applyElementStates(el);
        }
        false
    });
}

// ------------------------------------------------------------------ upstream: `createExtensionAPI`

struct EChartsAPI {
    ecIns: Weak<ECharts>,
    inner: Inner,
}

impl EChartsAPI {
    fn ecIns(&self) -> Rc<ECharts> {
        self.ecIns.upgrade().expect("the chart exists while somebody works with it, see `isDisposed`")
    }
}

impl ExtensionAPI for EChartsAPI {
    fn getZr(&self) -> Rc<ZRender> {
        self.ecIns()._zr.clone()
    }
    fn getWidth(&self) -> f64 {
        self.ecIns().getWidth()
    }
    fn getHeight(&self) -> f64 {
        self.ecIns().getHeight()
    }
    fn getDevicePixelRatio(&self) -> f64 {
        self.ecIns().getDevicePixelRatio()
    }
    fn dispatchAction(&self, payload: Value) {
        if let Some(ecIns) = self.ecIns.upgrade() {
            ecIns.dispatchAction(payload, DispatchActionOpt::default());
        }
    }
    fn on(&self, eventName: &str, query: Value, handler: Rc<dyn Fn(&Value)>) -> HandlerId {
        self.ecIns().on(eventName, query, move |params| handler(params))
    }
    fn off(&self, eventName: Option<&str>, handler: Option<HandlerId>) {
        self.ecIns().off(eventName, handler);
    }
    fn getDataURL(&self, opts: &DataURLOpts, render: &dyn Fn(&ChartsImage)) {
        self.ecIns().getDataURL(opts, render);
    }
    fn getConnectedDataURL(&self, opts: &DataURLOpts, render: &dyn Fn(&ChartsImage)) {
        self.ecIns().getConnectedDataURL(opts, render);
    }
    fn getOption(&self) -> Value {
        self.ecIns().getOption()
    }
    fn getId(&self) -> Str {
        self.ecIns().id.clone()
    }
    fn isSSR(&self) -> bool {
        self.ecIns().isSSR()
    }
    fn isDisposed(&self) -> bool {
        self.ecIns.upgrade().is_none_or(|ecIns| ecIns.isDisposed())
    }
    fn updateLabelLayout(&self) {
        self.ecIns().updateLabelLayout();
    }
    fn getCoordinateSystems(&self) -> Vec<Rc<dyn CoordinateSystemMaster>> {
        self.ecIns()._coordSysMgr.getCoordinateSystems()
    }
    fn getComponentByElement(&self, el: &El) -> Option<Rc<ComponentModel>> {
        let mut el = Some(el.clone());
        while let Some(current) = el {
            let modelInfo = current.inner::<ViewRootGroup>().__ecComponentInfo.borrow().clone();
            if let Some((mainType, index)) = modelInfo {
                return self.getModel().getComponent(&mainType, Some(index));
            }
            el = current.parent();
        }
        None
    }
    fn enterEmphasis(&self, el: &El, highlightDigit: Option<u32>) {
        states::enterEmphasis(el, highlightDigit);
        self.ecIns().markStatusToUpdate();
    }
    fn leaveEmphasis(&self, el: &El, highlightDigit: Option<u32>) {
        states::leaveEmphasis(el, highlightDigit);
        self.ecIns().markStatusToUpdate();
    }
    fn enterBlur(&self, el: &El) {
        states::enterBlur(el);
        self.ecIns().markStatusToUpdate();
    }
    fn leaveBlur(&self, el: &El) {
        states::leaveBlur(el);
        self.ecIns().markStatusToUpdate();
    }
    fn enterSelect(&self, el: &El) {
        states::enterSelect(el);
        self.ecIns().markStatusToUpdate();
    }
    fn leaveSelect(&self, el: &El) {
        states::leaveSelect(el);
        self.ecIns().markStatusToUpdate();
    }
    fn getModel(&self) -> Rc<GlobalModel> {
        self.ecIns()._getModel()
    }
    fn getViewOfModel(&self, model: &ComponentModel) -> Option<Rc<View>> {
        self.ecIns()._viewOfModel(model)
    }
    fn getECUpdateCycleVersion(&self) -> u32 {
        self.ecIns().__mainProcessVersion.get()
    }
    fn usingTHL(&self) -> bool {
        self.ecIns()._usingTHL.get()
    }
    fn innerStore(&self) -> &Inner {
        &self.inner
    }
}

// ------------------------------------------------------------------ The functions of the namespace `echarts`

thread_local! {
    static themeStorage: RefCell<HashMap<Str, Value>> = RefCell::default();
    static loadingEffects: RefCell<HashMap<Str, LoadingEffectCreator>> = RefCell::default();
    static instances: RefCell<Vec<Weak<ECharts>>> = const { RefCell::new(Vec::new()) };
    static connectedGroups: RefCell<Vec<Str>> = const { RefCell::new(Vec::new()) };
    static idBase: Cell<f64> = const { Cell::new(0.0) };
}

fn nextId() -> f64 {
    if idBase.get() == 0.0 {
        idBase.set(platform::getTime());
    }
    idBase.replace(idBase.get() + 1.0)
}

fn imageType(opts: &DataURLOpts) -> String {
    if opts.type_.is_empty() { "png".into() } else { opts.type_.to_string() }
}

/// upstream shows this tooltip above the canvas, so it is in no image. Returns those that have to be shown again.
fn hideHTMLTooltips(zr: &ZRender) -> Vec<El> {
    let mut tooltips = zr.storage.getRoots();
    tooltips.retain(|el| el.tryInner::<IsHTMLTooltip>().is_some() && !el.ignore.replace(true));
    tooltips
}

fn getInstances() -> Vec<Rc<ECharts>> {
    instances.with_borrow(|all| all.iter().filter_map(Weak::upgrade).collect())
}

/// `painter`: what draws the elements. `theme`: a name or a theme
pub fn init(painter: Box<dyn PainterBase>, theme: &Value, opts: EChartsInitOpts) -> Rc<ECharts> {
    installBuiltins();
    let chart = ECharts::new(format!("ec_{}", nextId()).into(), painter, theme, &opts);
    instances.with_borrow_mut(|all| all.push(Rc::downgrade(&chart)));

    chart.enableConnect();

    triggerAfterInit(&chart);

    chart
}

/// The charts with this group follow the actions of each other.
///
/// ```js
/// chart1.group = 'xxx';
/// chart2.group = 'xxx';
/// echarts.connect('xxx');
/// ```
pub fn connect(groupId: &str) {
    connectedGroups.with_borrow_mut(|groups| {
        if !groups.iter().any(|group| **group == *groupId) {
            groups.push(Str::new(groupId));
        }
    });
}

/// @return The group of these charts, which is a new one if none of them has a group.
pub fn connectCharts(charts: &[Rc<ECharts>]) -> Str {
    // If any chart has group
    let groupId = charts.iter().filter_map(|chart| chart.group.borrow().clone()).next_back();
    let groupId = groupId.filter(|groupId| !groupId.is_empty());
    let groupId = groupId.unwrap_or_else(|| format!("g_{}", nextId()).into());
    for chart in charts {
        chart.group.replace(Some(groupId.clone()));
    }
    connect(&groupId);
    groupId
}

pub fn disconnect(groupId: &str) {
    connectedGroups.with_borrow_mut(|groups| groups.retain(|group| **group != *groupId));
}

pub fn getInstanceById(key: &str) -> Option<Rc<ECharts>> {
    getInstances().into_iter().find(|chart| *chart.id == *key)
}

/// Register theme
pub fn registerTheme(name: &str, theme: Value) {
    themeStorage.with_borrow_mut(|themes| themes.insert(Str::new(name), theme));
}

pub fn registerLoading(name: &str, loadingFx: LoadingEffectCreator) {
    loadingEffects.with_borrow_mut(|effects| effects.insert(Str::new(name), loadingFx));
}

/// The parameters and usage: see `geoSourceManager::registerMap`.
/// Compatible with previous `echarts.registerMap`.
pub fn registerMap(mapName: &str, geoJson: &Value, specialAreas: &Value) {
    geoSourceManager::registerMap(mapName, geoJson, specialAreas);
}

/// @return `{geoJson, geoJSON, specialAreas}`
pub fn getMap(mapName: &str) -> Option<Object> {
    geoSourceManager::getMapForUser(mapName)
}

/// Get dimensions of specified coordinate system.
/// @return Names, or `{name, type}` for the dimensions that have a type of their own
pub fn getCoordinateSystemDimensions(type_: &str) -> Option<Vec<Value>> {
    let coordSysCreator = CoordinateSystemManager::get(type_)?;
    let info = |name: &&'static str| {
        let type_ = coordSysCreator.dimensionTypes.iter().find(|(known, _)| known == name);
        type_.map_or(Value::str(name), |(_, type_)| obj! { name: *name, type: type_.as_str() }.into())
    };
    Some(coordSysCreator.dimensions.iter().map(info).collect())
}

pub use super::locale::registerLocale;

pub fn registerCoordinateSystem(type_: &'static str, coordSysCreator: CoordinateSystemCreator) {
    CoordinateSystemManager::register(type_, coordSysCreator);
}
