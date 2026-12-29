// Ported from echarts/src/component/dataZoom/SliderZoomView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{num_to_string, obj, Object, Str, Value};
use zrender::core::jsMath;
use zrender::core::{platform, BoundingRect, HandlerId};
use zrender::element::Draggable;
use zrender::graphic::groupBoundingRect;
use zrender::graphic::shape::{Points, PolygonShape, PolylineShape, RectShape};
use zrender::graphic::{Group, Path, ZRText};
use zrender::{El, ElementEvent};

use super::axis_proxy::AxisProxyWindow;
use super::dataZoomModel;
use super::helper::{collectReferCoordSysModelInfo, coordSysOfModel, getAlignTo, getAxisMainType};
use super::DataZoomView;
use crate::component::helper::sliderMove::{sliderMove, SliderHandleIndex};
use crate::coord::Axis;
use crate::core::Api;
use crate::data::SeriesData;
use crate::label::labelStyle::createTextStyle;
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::scale::helper::{isOrdinalScale, isTimeScale};
use crate::scale::{Scale, ScaleTick};
use crate::util::graphic;
use crate::util::layout::{self, LayoutOrient};
use crate::util::number::{asc, linearMap, parsePercent, roundToString};
use crate::util::states::enableHoverEmphasis;
use crate::util::symbol::{createSymbol, isSymbolBuildProxy};
use crate::util::throttle;
use crate::view::{View, ViewHooks};
use crate::visual::tokens;

// Constants
const DEFAULT_FRAME_BORDER_WIDTH: f64 = 1.0;
const DEFAULT_FILLER_SIZE: f64 = 30.0;
const DEFAULT_MOVE_HANDLE_SIZE: f64 = 7.0;
const HORIZONTAL: LayoutOrient = LayoutOrient::Horizontal;
const VERTICAL: LayoutOrient = LayoutOrient::Vertical;
const LABEL_GAP: f64 = 5.0;
const SHOW_DATA_SHADOW_SERIES_TYPE: [&str; 4] = ["line", "bar", "candlestick", "scatter"];

/// upstream: `REALTIME_ANIMATION_CONFIG`
fn realtimeAnimationConfig() -> Object {
    obj! {
        easing: "cubicOut",
        duration: 100,
        delay: 0
    }
}

// const NORMAL_ANIMATION_CONFIG = {
//     easing: 'cubicInOut',
//     duration: 200
// } as const;

#[derive(Default)]
struct Displayables {
    sliderGroup: RefCell<Option<El>>,
    handles: RefCell<Vec<El>>,
    handleLabels: RefCell<Vec<El>>,
    dataShadowSegs: RefCell<Vec<El>>,
    filler: RefCell<Option<El>>,

    brushRect: RefCell<Option<El>>,

    moveHandle: RefCell<Option<El>>,
    moveHandleIcon: RefCell<Option<El>>,
    /// invisible move zone.
    moveZone: RefCell<Option<El>>,
}

struct DataShadowInfo {
    thisAxis: Rc<Axis>,
    series: Rc<SeriesModel>,
    thisDim: Option<Str>,
    otherDim: Option<Str>,
    otherAxisInverse: bool,
}

pub struct SliderZoomView {
    state: Rc<SliderZoomViewState>,
}

struct SliderZoomViewState {
    /// The view knows itself for its listeners.
    this: Weak<SliderZoomViewState>,
    base: DataZoomView,
    /// upstream: `this.group` and `this.uid` of the view
    group: RefCell<Option<El>>,
    uid: RefCell<Str>,

    _displayables: Displayables,

    _orient: Cell<LayoutOrient>,

    _range: Cell<Option<[f64; 2]>>,

    /// [coord of the first handle, coord of the second handle]
    _handleEnds: Cell<[f64; 2]>,

    /// [length, thick]
    _size: Cell<[f64; 2]>,

    _handleWidth: Cell<f64>,

    _handleHeight: Cell<f64>,

    _location: Cell<[f64; 2]>,

    _brushStart: Cell<[f64; 2]>,
    _brushStartTime: Cell<f64>,

    _dragging: Cell<bool>,

    _brushing: Cell<bool>,

    _isOverDataInfoTriggerArea: Cell<bool>,

    _dataShadowInfo: RefCell<Option<DataShadowInfo>>,

    // Cached raw data. Avoid rendering data shadow multiple times.
    _shadowData: RefCell<Weak<SeriesData>>,
    _shadowDim: RefCell<Str>,
    _shadowSize: Cell<Option<[f64; 2]>>,
    _shadowPolygonPts: RefCell<Points>,
    _shadowPolylinePts: RefCell<Points>,

    /// The listeners of `mousemove` and `mouseup` on zr, while they are on it
    _onBrushIds: Cell<Option<[HandlerId; 2]>>,

    /// upstream: the method `_dispatchZoomAction` that `throttle.createOrUpdate` has replaced
    _dispatchZoomActionThrottled: RefCell<Option<Rc<throttle::ThrottledFunction>>>,
    /// The argument of the last call of it
    _dispatchRealtime: Cell<bool>,
}

impl SliderZoomView {
    #[allow(clippy::new_without_default)]
    pub fn new() -> SliderZoomView {
        SliderZoomView {
            state: Rc::new_cyclic(|this| SliderZoomViewState {
                this: this.clone(),
                base: DataZoomView::default(),
                group: RefCell::default(),
                uid: RefCell::default(),
                _displayables: Displayables::default(),
                _orient: Cell::new(HORIZONTAL),
                _range: Cell::new(None),
                _handleEnds: Cell::new([f64::NAN; 2]),
                _size: Cell::new([f64::NAN; 2]),
                _handleWidth: Cell::new(f64::NAN),
                _handleHeight: Cell::new(f64::NAN),
                _location: Cell::new([f64::NAN; 2]),
                _brushStart: Cell::new([f64::NAN; 2]),
                _brushStartTime: Cell::new(0.0),
                _dragging: Cell::new(false),
                _brushing: Cell::new(false),
                _isOverDataInfoTriggerArea: Cell::new(false),
                _dataShadowInfo: RefCell::default(),
                _shadowData: RefCell::default(),
                _shadowDim: RefCell::default(),
                _shadowSize: Cell::new(None),
                _shadowPolygonPts: RefCell::default(),
                _shadowPolylinePts: RefCell::default(),
                _onBrushIds: Cell::new(None),
                _dispatchZoomActionThrottled: RefCell::default(),
                _dispatchRealtime: Cell::new(false),
            }),
        }
    }
}

impl ViewHooks for SliderZoomView {
    fn init(&self, this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        self.state.group.replace(Some(this.group.clone()));
        self.state.uid.replace(this.uid.clone());
    }

    fn render(
        &self, this: &Rc<View>, dataZoomModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        let state = &self.state;
        state.base.render(dataZoomModel, ecModel, api, payload);

        let throttled = throttle::createOrUpdate(
            state._dispatchZoomActionThrottled.borrow().as_ref(),
            state.bind(|state| state._doDispatchZoomAction(state._dispatchRealtime.get())),
            dataZoomModel.get("throttle").to_number(),
            throttle::ThrottleType::FixRate,
        );
        state._dispatchZoomActionThrottled.replace(throttled);

        state._orient.set(LayoutOrient::parse(&dataZoomModel::getOrient(dataZoomModel).into()));

        if dataZoomModel.get("show") == Value::Bool(false) {
            this.group.removeAll();
            return;
        }

        if dataZoomModel::noTarget(dataZoomModel) {
            state._clear();
            this.group.removeAll();
            return;
        }

        // Notice: this._resetInterval() should not be executed when payload.type
        // is 'dataZoom', origin this._range should be maintained, otherwise 'pan'
        // or 'zoom' info will be missed because of 'throttle' of this.dispatchAction,
        if !payload.get("type").is("dataZoom") || !payload.get("from").is(&this.uid) {
            state._buildView();
        }

        state._updateView(false);
    }

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        self.state._clear();
    }
}

impl SliderZoomViewState {
    fn dataZoomModel(&self) -> Rc<ComponentModel> {
        self.base.dataZoomModel.borrow().clone().expect("`render` set it")
    }

    fn api(&self) -> Api {
        self.base.api.borrow().as_ref().and_then(Weak::upgrade).expect("the chart outlives its views")
    }

    fn sliderGroup(&self) -> El {
        self._displayables.sliderGroup.borrow().clone().expect("`_buildView` created it")
    }

    /// upstream: `bind(this.method, this)`
    fn bind(&self, method: impl Fn(&SliderZoomViewState) + 'static) -> Rc<dyn Fn()> {
        let this = self.this.clone();
        Rc::new(move || {
            if let Some(this) = this.upgrade() {
                method(&this);
            }
        })
    }

    /// `bind` for a listener
    fn bindEvent(&self, method: impl Fn(&SliderZoomViewState, &ElementEvent) + 'static) -> impl Fn(&ElementEvent) + 'static {
        let this = self.this.clone();
        move |event| {
            if let Some(this) = this.upgrade() {
                method(&this, event);
            }
        }
    }

    fn _clear(&self) {
        throttle::clear(self._dispatchZoomActionThrottled.take().as_ref());

        self._offBrush();
    }

    /// upstream: `zr.off('mousemove', this._onBrush); zr.off('mouseup', this._onBrushEnd);`
    fn _offBrush(&self) {
        if let Some([onBrush, onBrushEnd]) = self._onBrushIds.take() {
            let zr = self.api().getZr();
            zr.handler.events.off(Some("mousemove"), Some(onBrush));
            zr.handler.events.off(Some("mouseup"), Some(onBrushEnd));
        }
    }

    fn _buildView(&self) {
        let thisGroup = self.group.borrow().clone().expect("`init` set it");

        thisGroup.removeAll();

        self._brushing.set(false);
        self._displayables.brushRect.replace(None);

        self._resetLocation();
        self._resetInterval();

        let barGroup = Group::new();
        self._displayables.sliderGroup.replace(Some(barGroup.clone()));

        self._renderBackground();

        self._renderHandle();

        self._renderDataShadow();

        thisGroup.add(&barGroup);

        self._positionGroup();
    }

    fn _resetLocation(&self) {
        let dataZoomModel = self.dataZoomModel();
        let api = self.api();
        let showMoveHandle = dataZoomModel.get("brushSelect").truthy();
        let moveHandleSize = if showMoveHandle { DEFAULT_MOVE_HANDLE_SIZE } else { 0.0 };

        let refContainer = layout::getRefContainer(&dataZoomModel, &api);

        // If some of x/y/width/height are not specified,
        // auto-adapt according to target grid.
        let coordRect = self._findCoordRect();
        let edgeGap = dataZoomModel.getIgnoreParent("defaultLocationEdgeGap").or_falsy(0.0).to_number();
        // Default align by coordinate system rect.
        let positionInfo = if self._orient.get() == HORIZONTAL {
            obj! {
                // Why using 'right', because right should be used in vertical,
                // and it is better to be consistent for dealing with position param merge.
                right: refContainer.width - coordRect.x - coordRect.width,
                top: refContainer.height - DEFAULT_FILLER_SIZE - edgeGap - moveHandleSize,
                width: coordRect.width,
                height: DEFAULT_FILLER_SIZE
            }
        } else {
            // vertical
            obj! {
                right: edgeGap,
                top: coordRect.y,
                width: DEFAULT_FILLER_SIZE,
                height: coordRect.height
            }
        };

        // Do not write back to option and replace value 'ph', because
        // the 'ph' value should be recalculated when resize.
        let mut layoutParams = layout::getLayoutParams(&dataZoomModel.option());

        // Replace the placeholder value.
        for name in ["right", "top", "width", "height"] {
            if layoutParams.at(name).is("ph") {
                layoutParams.set(name, positionInfo.at(name).clone());
            }
        }

        let layoutRect = layout::getLayoutRect(&layoutParams, &refContainer, &Value::Undefined);

        self._location.set([layoutRect.x, layoutRect.y]);
        let mut size = [layoutRect.width, layoutRect.height];
        if self._orient.get() == VERTICAL {
            size.reverse();
        }
        self._size.set(size);
    }

    fn _positionGroup(&self) {
        let thisGroup = self.group.borrow().clone().expect("`init` set it");
        let location = self._location.get();
        let orient = self._orient.get();

        // Just use the first axis to determine mapping.
        let targetAxisModel = dataZoomModel::getFirstTargetAxisModel(&self.dataZoomModel());
        let inverse = targetAxisModel.is_some_and(|targetAxisModel| targetAxisModel.get("inverse").truthy());

        let sliderGroup = self.sliderGroup();
        let otherAxisInverse = self._dataShadowInfo.borrow().as_ref().is_some_and(|info| info.otherAxisInverse);

        // Transform barGroup.
        sliderGroup.attr(&match (orient, inverse) {
            (LayoutOrient::Horizontal, false) => obj! { scaleY: if otherAxisInverse { 1 } else { -1 }, scaleX: 1 },
            (LayoutOrient::Horizontal, true) => obj! { scaleY: if otherAxisInverse { 1 } else { -1 }, scaleX: -1 },
            (LayoutOrient::Vertical, false) => obj! {
                scaleY: if otherAxisInverse { -1 } else { 1 }, scaleX: 1, rotation: std::f64::consts::FRAC_PI_2
            },
            // Don't use Math.PI, considering shadow direction.
            (LayoutOrient::Vertical, true) => obj! {
                scaleY: if otherAxisInverse { -1 } else { 1 }, scaleX: -1, rotation: std::f64::consts::FRAC_PI_2
            },
        });

        // Position barGroup
        let rect = groupBoundingRect(&[sliderGroup]);
        let rectX = if rect.x.is_nan() { 0.0 } else { rect.x };
        let rectY = if rect.y.is_nan() { 0.0 } else { rect.y };

        thisGroup.setPosition(location[0] - rectX, location[1] - rectY);
        thisGroup.markRedraw();
    }

    fn _getViewExtent(&self) -> [f64; 2] {
        [0.0, self._size.get()[0]]
    }

    fn _renderBackground(&self) {
        let dataZoomModel = self.dataZoomModel();
        let size = self._size.get();
        let barGroup = self.sliderGroup();
        let brushSelect = dataZoomModel.get("brushSelect").truthy();

        let shape = RectShape { x: 0.0, y: 0.0, width: size[0], height: size[1], ..Default::default() };
        let background = Path::new(shape.clone());
        background.silent.set(true);
        background.setStyle(&obj! { fill: dataZoomModel.get("backgroundColor") });
        background.z2.set(-40.0);
        barGroup.add(&background);

        // Click panel, over shadow, below handles.
        let clickPanel = Path::new(shape);
        clickPanel.setStyle(&obj! { fill: "transparent" });
        clickPanel.z2.set(0.0);
        clickPanel.events.on("click", self.bindEvent(SliderZoomViewState::_onClickPanel));

        if brushSelect {
            clickPanel.events.on("mousedown", self.bindEvent(SliderZoomViewState::_onBrushStart));
            clickPanel.cursor.replace("crosshair".into());

            // (`zr.on` of upstream does not add the same listener twice.)
            if self._onBrushIds.get().is_none() {
                let events = &self.api().getZr().handler.events;
                self._onBrushIds.set(Some([
                    events.on("mousemove", self.bindEvent(SliderZoomViewState::_onBrush)),
                    events.on("mouseup", self.bindEvent(|this, _| this._onBrushEnd())),
                ]));
            }
        } else {
            self._offBrush();
        }

        barGroup.add(&clickPanel);
    }

    fn _renderDataShadow(&self) {
        self._dataShadowInfo.replace(self._prepareDataShadowInfo());

        self._displayables.dataShadowSegs.take();

        let info = self._dataShadowInfo.borrow();
        let Some(info) = &*info else {
            return;
        };

        let size = self._size.get();
        let oldSize = self._shadowSize.get();
        let seriesModel = &info.series;
        let data = seriesModel.getRawData();
        let candlestickDim = seriesModel.hooks.getShadowDim(seriesModel);
        let otherDim = candlestickDim
            .filter(|candlestickDim| data.getDimensionInfo(candlestickDim.clone()).is_some()) // @see candlestick
            .or_else(|| info.otherDim.clone());

        let (Some(otherDim), Some(thisDim)) = (otherDim, info.thisDim.clone()) else {
            return;
        };

        // Not re-render if data doesn't change.
        if !self._shadowData.borrow().upgrade().is_some_and(|shadowData| Rc::ptr_eq(&shadowData, &data))
            || otherDim != *self._shadowDim.borrow()
            || oldSize != Some(size)
        {
            let thisDataExtent = data.getDataExtent(thisDim.clone());
            let mut otherDataExtent = data.getDataExtent(otherDim.clone());
            // Nice extent.
            let otherOffset = (otherDataExtent[1] - otherDataExtent[0]) * 0.3;
            otherDataExtent = [otherDataExtent[0] - otherOffset, otherDataExtent[1] + otherOffset];
            let otherShadowExtent = [0.0, size[1]];
            let thisShadowExtent = [0.0, size[0]];

            let mut areaPoints = vec![[size[0], 0.0], [0.0, 0.0]];
            let mut linePoints: Vec<[f64; 2]> = Vec::new();
            let step = thisShadowExtent[1] / jsMath::max(1.0, data.count() as f64 - 1.0);
            let normalizationConstant = size[0] / (thisDataExtent[1] - thisDataExtent[0]);
            let isTimeAxis = info.thisAxis.scale.time().is_some();
            let mut thisCoord = -step;

            // Optimize for large data shadow
            let stride = jsMath::round(data.count() as f64 / size[0]);
            let mut lastIsEmpty = false;

            data.each(&[thisDim, otherDim.clone()], |values, index| {
                let [thisValue, otherValue] = [values[0], values[1]];
                if stride > 0.0 && index as f64 % stride != 0.0 {
                    if !isTimeAxis {
                        thisCoord += step;
                    }
                    return;
                }

                thisCoord =
                    if isTimeAxis { (thisValue - thisDataExtent[0]) * normalizationConstant } else { thisCoord + step };

                // FIXME
                // Should consider axis.min/axis.max when drawing dataShadow.

                // FIXME
                // 应该使用统一的空判断？还是在list里进行空判断？
                let isEmpty = otherValue.is_nan();
                // See #4235.
                let otherCoord =
                    if isEmpty { 0.0 } else { linearMap(otherValue, otherDataExtent, otherShadowExtent, true) };

                // Attempt to draw data shadow precisely when there are empty value.
                if isEmpty && !lastIsEmpty && index > 0 {
                    areaPoints.push([areaPoints[areaPoints.len() - 1][0], 0.0]);
                    linePoints.push([linePoints[linePoints.len() - 1][0], 0.0]);
                } else if !isEmpty && lastIsEmpty {
                    areaPoints.push([thisCoord, 0.0]);
                    linePoints.push([thisCoord, 0.0]);
                }

                if !isEmpty {
                    areaPoints.push([thisCoord, otherCoord]);
                    linePoints.push([thisCoord, otherCoord]);
                }

                lastIsEmpty = isEmpty;
            });

            self._shadowPolygonPts.replace(Rc::new(areaPoints));
            self._shadowPolylinePts.replace(Rc::new(linePoints));
        }
        self._shadowData.replace(Rc::downgrade(&data));
        self._shadowDim.replace(otherDim);
        self._shadowSize.set(Some(size));

        let dataZoomModel = self.dataZoomModel();

        let createDataShadowGroup = |isSelectedArea: bool| {
            let model = dataZoomModel.getModel(if isSelectedArea { "selectedDataBackground" } else { "dataBackground" });
            let group = Group::new();
            let polygon = Path::new(PolygonShape {
                points: Some(self._shadowPolygonPts.borrow().clone()),
                ..Default::default()
            });
            polygon.asPath().expect("a path").segmentIgnoreThreshold.set(1.0);
            polygon.setStyle(&model.getModel("areaStyle").getAreaStyle(&[], None));
            polygon.silent.set(true);
            polygon.z2.set(-20.0);
            let polyline = Path::new(PolylineShape {
                points: Some(self._shadowPolylinePts.borrow().clone()),
                ..Default::default()
            });
            polyline.asPath().expect("a path").segmentIgnoreThreshold.set(1.0);
            polyline.setStyle(&model.getModel("lineStyle").getLineStyle(&[]));
            polyline.silent.set(true);
            polyline.z2.set(-19.0);
            group.add(&polygon);
            group.add(&polyline);
            group
        };

        // let dataBackgroundModel = dataZoomModel.getModel('dataBackground');
        for i in 0..3 {
            let group = createDataShadowGroup(i == 1);
            self.sliderGroup().add(&group);
            self._displayables.dataShadowSegs.borrow_mut().push(group);
        }
    }

    fn _prepareDataShadowInfo(&self) -> Option<DataShadowInfo> {
        let dataZoomModel = self.dataZoomModel();
        let showDataShadow = dataZoomModel.get("showDataShadow");

        if showDataShadow == Value::Bool(false) {
            return None;
        }

        // Find a representative series.
        let mut result: Option<DataShadowInfo> = None;
        let ecModel = dataZoomModel.ecModel();

        dataZoomModel::eachTargetAxis(&dataZoomModel, |axisDim, axisIndex| {
            let seriesModels = dataZoomModel::getAxisProxy(&dataZoomModel, axisDim, axisIndex)
                .map(|axisProxy| axisProxy.getTargetSeriesModels())
                .unwrap_or_default();

            for seriesModel in seriesModels {
                if result.is_some() {
                    return;
                }

                if showDataShadow != Value::Bool(true)
                    && !seriesModel.get("type").as_str().is_some_and(|type_| SHOW_DATA_SHADOW_SERIES_TYPE.contains(&type_))
                {
                    continue;
                }

                let axisModel = ecModel.getComponent(&getAxisMainType(axisDim), Some(axisIndex));
                let Some(thisAxis) = axisModel.and_then(|axisModel| axisModel.axis()) else {
                    continue;
                };
                let otherDim = getOtherDim(axisDim);
                let mut otherAxisInverse = false;
                let coordSys = seriesModel.coordinateSystem();

                if let (Some(_), Some(coordSys)) = (otherDim, coordSys) {
                    otherAxisInverse = coordSys.getOtherAxis(&thisAxis).is_some_and(|axis| axis.inverse.get());
                }

                let data = seriesModel.getData();
                let otherDim = otherDim.and_then(|otherDim| data.mapDimension(otherDim));
                let thisDim = data.mapDimension(axisDim);

                result = Some(DataShadowInfo { thisAxis, series: seriesModel, thisDim, otherDim, otherAxisInverse });
            }
        });

        result
    }

    fn _renderHandle(&self) {
        let thisGroup = self.group.borrow().clone().expect("`init` set it");
        let displayables = &self._displayables;
        displayables.handles.take();
        displayables.handleLabels.take();
        let sliderGroup = self.sliderGroup();
        let size = self._size.get();
        let dataZoomModel = self.dataZoomModel();
        let api = self.api();

        let borderRadius = dataZoomModel.get("borderRadius").or_falsy(0.0);

        let brushSelect = dataZoomModel.get("brushSelect").truthy();

        let filler = Path::new(RectShape::default());
        filler.silent.set(brushSelect);
        filler.setStyle(&obj! { fill: dataZoomModel.get("fillerColor") });
        filler.setTextConfig(&obj! { position: "inside" });
        displayables.filler.replace(Some(filler.clone()));

        sliderGroup.add(&filler);

        // Frame border.
        let frame = Path::new(RectShape { x: 0.0, y: 0.0, width: size[0], height: size[1], r: borderRadius });
        frame.silent.set(true);
        frame.asPath().expect("a path").subPixelOptimize.set(true);
        frame.setStyle(&obj! {
            // deprecated option
            stroke: dataZoomModel.get("dataBackgroundColor").or_falsy(dataZoomModel.get("borderColor")),
            lineWidth: DEFAULT_FRAME_BORDER_WIDTH,
            fill: tokens::color::transparent
        });
        sliderGroup.add(&frame);

        // Left and right handle to resize
        for handleIndex in [0, 1] {
            let mut iconStr = dataZoomModel.get("handleIcon").to_js_string();
            if !isSymbolBuildProxy(&iconStr) && !iconStr.contains("path://") && !iconStr.contains("image://") {
                // Compatitable with the old icon parsers. Which can use a path string without path://
                iconStr = format!("path://{iconStr}");
                platform::log("DEPRECATED: handleIcon now needs 'path://' prefix when using a path string");
            }
            let path = createSymbol(&iconStr, -1.0, 0.0, 2.0, 2.0, &Value::Null, true);
            path.cursor.replace(getCursor(self._orient.get()).into());
            path.draggable.set(Draggable::Yes);
            self._setDrift(&path, move |this, dx, dy| this._onDragMove(SliderHandleIndex::Handle(handleIndex), dx, dy));
            path.events.on("dragend", self.bindEvent(|this, _| this._onDragEnd()));
            path.events.on("mouseover", self.bindEvent(|this, _| this._onOverDataInfoTriggerArea(true)));
            path.events.on("mouseout", self.bindEvent(|this, _| this._onOverDataInfoTriggerArea(false)));
            path.z2.set(5.0);

            let bRect = path.getBoundingRect();
            let handleSize = dataZoomModel.get("handleSize");

            self._handleHeight.set(parsePercent(&handleSize, size[1], 0.0));
            self._handleWidth.set(bRect.width / bRect.height * self._handleHeight.get());

            path.setStyle(&dataZoomModel.getModel("handleStyle").getItemStyle(&[], None));
            path.setStyleValue("strokeNoScale", true);
            path.rectHover.set(true);

            let emphasisStyle = dataZoomModel.getModel(["emphasis", "handleStyle"]).getItemStyle(&[], None);
            path.ensureState("emphasis", |state| state.set("style", emphasisStyle));
            enableHoverEmphasis(&path, &Value::Undefined, &Value::Undefined);

            let handleColor = dataZoomModel.get("handleColor"); // deprecated option
            // Compatitable with previous version
            if !handleColor.is_nullish() {
                path.setStyleValue("fill", handleColor);
            }

            sliderGroup.add(&path);
            displayables.handles.borrow_mut().push(path);

            let textStyleModel = dataZoomModel.getModel("textStyle");
            let handleLabelShow = dataZoomModel.get("handleLabel").get("show").truthy();

            let handleLabel = ZRText::new(createTextStyle(
                &textStyleModel,
                Some(&obj! {
                    x: 0, y: 0, text: "",
                    verticalAlign: "middle",
                    align: "center",
                    fill: textStyleModel.getTextColor(false),
                    font: textStyleModel.getFont()
                }),
                &Default::default(),
                false,
                false,
            ));
            handleLabel.silent.set(true);
            handleLabel.invisible.set(!handleLabelShow);
            handleLabel.z2.set(10.0);
            thisGroup.add(&handleLabel);
            displayables.handleLabels.borrow_mut().push(handleLabel);
        }

        // Handle to move. Only visible when brushSelect is set true.
        let mut actualMoveZone = filler;
        let mut moveHandle = None;
        if brushSelect {
            let moveHandleHeight = parsePercent(&dataZoomModel.get("moveHandleSize"), size[1], 0.0);
            let handle = Path::new(RectShape {
                r: vec![0.0, 0.0, 2.0, 2.0].into(),
                y: size[1] - 0.5,
                height: moveHandleHeight,
                ..Default::default()
            });
            handle.setStyle(&dataZoomModel.getModel("moveHandleStyle").getItemStyle(&[], None));
            handle.silent.set(true);
            displayables.moveHandle.replace(Some(handle.clone()));
            let iconSize = moveHandleHeight * 0.8;
            let moveHandleIcon = createSymbol(
                &dataZoomModel.get("moveHandleIcon").to_js_string(),
                -iconSize / 2.0,
                -iconSize / 2.0,
                iconSize,
                iconSize,
                &tokens::color::neutral00.into(),
                true,
            );
            moveHandleIcon.silent.set(true);
            moveHandleIcon.tfMut().y = size[1] + moveHandleHeight / 2.0 - 0.5;
            displayables.moveHandleIcon.replace(Some(moveHandleIcon.clone()));

            let emphasisStyle = dataZoomModel.getModel(["emphasis", "moveHandleStyle"]).getItemStyle(&[], None);
            handle.ensureState("emphasis", |state| state.set("style", emphasisStyle));

            let moveZoneExpandSize = jsMath::min(size[1] / 2.0, jsMath::max(moveHandleHeight, 10.0));
            actualMoveZone = Path::new(RectShape {
                y: size[1] - moveZoneExpandSize,
                height: moveHandleHeight + moveZoneExpandSize,
                ..Default::default()
            });
            actualMoveZone.invisible.set(true);
            displayables.moveZone.replace(Some(actualMoveZone.clone()));

            sliderGroup.add(&handle);
            sliderGroup.add(&moveHandleIcon);
            sliderGroup.add(&actualMoveZone);
            moveHandle = Some(handle);
        }

        actualMoveZone.draggable.set(Draggable::Yes);
        actualMoveZone.cursor.replace("grab".into());
        self._setDrift(&actualMoveZone, SliderZoomViewState::_onActualMoveZoneDrift);
        actualMoveZone.events.on("dragstart", self.bindEvent(SliderZoomViewState::_onActualMoveZoneDragStart));
        actualMoveZone.events.on("dragend", self.bindEvent(SliderZoomViewState::_onActualMoveZoneDragEnd));
        actualMoveZone.events.on("mouseover", self.bindEvent(|this, _| this._onOverDataInfoTriggerArea(true)));
        actualMoveZone.events.on("mouseout", self.bindEvent(|this, _| this._onOverDataInfoTriggerArea(false)));

        // (After the listeners above, which are members like `onmouseover` in upstream and called first.)
        if let Some(moveHandle) = moveHandle {
            let (el, hostApi) = (Rc::downgrade(&moveHandle), Rc::downgrade(&api));
            actualMoveZone.events.on("mouseover", move |_| {
                if let (Some(moveHandle), Some(api)) = (el.upgrade(), hostApi.upgrade()) {
                    api.enterEmphasis(&moveHandle, None);
                }
            });
            let (el, hostApi) = (Rc::downgrade(&moveHandle), Rc::downgrade(&api));
            actualMoveZone.events.on("mouseout", move |_| {
                if let (Some(moveHandle), Some(api)) = (el.upgrade(), hostApi.upgrade()) {
                    api.leaveEmphasis(&moveHandle, None);
                }
            });
        }
    }

    /// upstream: `el.attr({drift: bind(method, this)})`
    fn _setDrift(&self, el: &El, method: impl Fn(&SliderZoomViewState, f64, f64) + 'static) {
        let this = self.this.clone();
        el.onDrift.replace(Some(Rc::new(move |_el, dx, dy| {
            if let Some(this) = this.upgrade() {
                method(&this, dx, dy);
            }
        })));
        // For mobile device, prevent screen slider on the button.
        // (Upstream does it in `drift`, which gets the event there. `drag` comes with the same event.)
        el.events.on("drag", |event| event.stop());
    }

    fn _resetInterval(&self) {
        let range = dataZoomModel::getPercentRange(&self.dataZoomModel()).unwrap_or([f64::NAN; 2]);
        self._range.set(Some(range));
        let viewExtent = self._getViewExtent();

        self._handleEnds.set([
            linearMap(range[0], [0.0, 100.0], viewExtent, true),
            linearMap(range[1], [0.0, 100.0], viewExtent, true),
        ]);
    }

    /// The two spans in pixels, for `sliderMove`
    fn _minMaxSpan(&self, dataZoomModel: &Rc<ComponentModel>, viewExtend: [f64; 2]) -> [Option<f64>; 2] {
        let minMaxSpan = dataZoomModel::findRepresentativeAxisProxy(dataZoomModel, None)
            .map(|axisProxy| axisProxy.getMinMaxSpan())
            .unwrap_or_default();
        let percentExtent = [0.0, 100.0];
        [minMaxSpan.minSpan, minMaxSpan.maxSpan]
            .map(|span| span.map(|span| linearMap(span, percentExtent, viewExtend, true)))
    }

    fn _updateInterval(&self, handleIndex: SliderHandleIndex, delta: f64) -> bool {
        let dataZoomModel = self.dataZoomModel();
        let mut handleEnds = self._handleEnds.get();
        let viewExtend = self._getViewExtent();
        let [minSpan, maxSpan] = self._minMaxSpan(&dataZoomModel, viewExtend);
        let percentExtent = [0.0, 100.0];

        sliderMove(
            delta,
            &mut handleEnds,
            viewExtend,
            if dataZoomModel.get("zoomLock").truthy() { SliderHandleIndex::All } else { handleIndex },
            minSpan,
            maxSpan,
        );
        self._handleEnds.set(handleEnds);

        let lastRange = self._range.get();
        let mut range = [
            linearMap(handleEnds[0], viewExtend, percentExtent, true),
            linearMap(handleEnds[1], viewExtend, percentExtent, true),
        ];
        asc(&mut range);
        self._range.set(Some(range));

        lastRange != Some(range)
    }

    fn _updateView(&self, nonRealtime: bool) {
        let displaybles = &self._displayables;
        let handleEnds = self._handleEnds.get();
        let mut handleInterval = handleEnds;
        asc(&mut handleInterval);
        let size = self._size.get();

        for (handleIndex, handle) in displaybles.handles.borrow().iter().enumerate() {
            // Handles
            let handleHeight = self._handleHeight.get();
            handle.attr(&obj! {
                scaleX: handleHeight / 2.0,
                scaleY: handleHeight / 2.0,
                // This is a trick, by adding an extra tiny offset to let the default handle's end point align to the drag window.
                // NOTE: It may affect some custom shapes a bit. But we prefer to have better result by default.
                x: handleEnds[handleIndex] + if handleIndex == 1 { -1.0 } else { 1.0 },
                y: size[1] / 2.0 - handleHeight / 2.0
            });
        }

        // Filler
        if let Some(filler) = &*displaybles.filler.borrow() {
            filler.setShape(&obj! {
                x: handleInterval[0],
                y: 0,
                width: handleInterval[1] - handleInterval[0],
                height: size[1]
            });
        }

        let viewExtent = obj! {
            x: handleInterval[0],
            width: handleInterval[1] - handleInterval[0]
        };
        // Move handle
        if let Some(moveHandle) = &*displaybles.moveHandle.borrow() {
            moveHandle.setShape(&viewExtent);
            if let Some(moveZone) = &*displaybles.moveZone.borrow() {
                moveZone.setShape(&viewExtent);
                // Force update path on the invisible object
                moveZone.getBoundingRect();
            }
            if let Some(moveHandleIcon) = &*displaybles.moveHandleIcon.borrow() {
                moveHandleIcon.attr(&obj! { x: handleInterval[0] + (handleInterval[1] - handleInterval[0]) / 2.0 });
            }
        }

        // update clip path of shadow.
        let dataShadowSegs = displaybles.dataShadowSegs.borrow();
        let segIntervals = [0.0, handleInterval[0], handleInterval[1], size[0]];

        for (i, segGroup) in dataShadowSegs.iter().enumerate() {
            let clipPath = segGroup.getClipPath().unwrap_or_else(|| {
                let clipPath = Path::new(RectShape::default());
                segGroup.setClipPath(&clipPath);
                clipPath
            });
            clipPath.setShape(&obj! {
                x: segIntervals[i],
                y: 0,
                width: segIntervals[i + 1] - segIntervals[i],
                height: size[1]
            });
        }

        self._updateDataInfo(nonRealtime);
    }

    fn _updateDataInfo(&self, nonRealtime: bool) {
        let dataZoomModel = self.dataZoomModel();
        let displayables = &self._displayables;
        let orient = self._orient.get();
        let mut labelTexts = [Str::default(), Str::default()];

        if dataZoomModel.get("showDetail").truthy() {
            let axisProxy = dataZoomModel::findRepresentativeAxisProxy(&dataZoomModel, None);
            let axis = axisProxy.as_ref().and_then(|axisProxy| axisProxy.getAxisModel()?.axis());

            if let (Some(axisProxy), Some(axis)) = (axisProxy, axis) {
                let range = self._range.get().unwrap_or([f64::NAN; 2]);

                let window = if nonRealtime {
                    // See #4434, data and axis are not processed and reset yet in non-realtime mode.
                    let mut calcWinInput = obj! { start: range[0], end: range[1] };
                    if let Some(alignTo) = getAlignTo(&dataZoomModel, &axisProxy) {
                        let alignToWindow = alignTo.calculateDataWindow(&calcWinInput).percentInverted;
                        calcWinInput = obj! { start: alignToWindow[0], end: alignToWindow[1] };
                    }
                    axisProxy.calculateDataWindow(&calcWinInput)
                } else {
                    axisProxy.getWindow()
                };

                labelTexts = [0, 1].map(|extentIdx| formatLabel(&dataZoomModel, extentIdx, &window, &axis.scale));
            }
        }

        let mut orderedHandleEnds = self._handleEnds.get();
        asc(&mut orderedHandleEnds);

        let group = self.group.borrow().clone().expect("`init` set it");
        let handles = displayables.handles.borrow();
        let handleLabels = displayables.handleLabels.borrow();
        for (handleIndex, text) in labelTexts.into_iter().enumerate() {
            let (Some(handle), Some(handleLabel)) = (handles.get(handleIndex), handleLabels.get(handleIndex)) else {
                continue;
            };
            // Label
            // Text should not transform by barGroup.
            // Ignore handlers transform
            let barTransform = graphic::getTransform(&handle.parent().expect("the slider group"), Some(&group));
            let direction =
                graphic::transformDirection(if handleIndex == 0 { "right" } else { "left" }, &barTransform, false);
            let offset = self._handleWidth.get() / 2.0 + LABEL_GAP;
            let textPoint = graphic::applyTransform(
                [
                    orderedHandleEnds[handleIndex] + if handleIndex == 0 { -offset } else { offset },
                    self._size.get()[1] / 2.0,
                ],
                &barTransform,
                false,
            );
            handleLabel.setStyle(&obj! {
                x: textPoint[0],
                y: textPoint[1],
                verticalAlign: if orient == HORIZONTAL { "middle" } else { direction },
                align: if orient == HORIZONTAL { direction } else { "center" },
                text: text
            });
        }
    }

    fn _onOverDataInfoTriggerArea(&self, isOver: bool) {
        self._isOverDataInfoTriggerArea.set(isOver);
        self._showDataInfo(isOver);
    }

    /// @param isEmphasis true: show, false: hide
    fn _showDataInfo(&self, isEmphasis: bool) {
        let dataZoomModel = self.dataZoomModel();
        let normalShow = dataZoomModel.get("handleLabel").get("show").truthy();
        let emphasisHandleLabel = dataZoomModel.getModel(["emphasis", "handleLabel"]);
        let emphasisShow = emphasisHandleLabel.get("show").truthy();
        // Dragging is considered as emphasis, unless emphasisShow is false
        let toShow = if isEmphasis || self._dragging.get() { emphasisShow } else { normalShow };
        let displayables = &self._displayables;
        for handleLabel in displayables.handleLabels.borrow().iter() {
            handleLabel.attr(&obj! { invisible: !toShow });
        }

        // Highlight move handle
        if let Some(moveHandle) = &*displayables.moveHandle.borrow() {
            let api = self.api();
            if toShow {
                api.enterEmphasis(moveHandle, Some(1));
            } else {
                api.leaveEmphasis(moveHandle, Some(1));
            }
        }
    }

    fn _onActualMoveZoneDrift(&self, dx: f64, dy: f64) {
        self.api().getZr().setCursorStyle("grabbing");
        self._onDragMove(SliderHandleIndex::All, dx, dy);
    }

    fn _onActualMoveZoneDragStart(&self, event: &ElementEvent) {
        if let Some(target) = &event.target {
            target.attr(&obj! { cursor: "grabbing" });
        }
        self._showDataInfo(true);
    }

    fn _onActualMoveZoneDragEnd(&self, event: &ElementEvent) {
        if let Some(target) = &event.target {
            target.attr(&obj! { cursor: "grab" });
        }
        self._onDragEnd();
    }

    fn _onDragMove(&self, handleIndex: SliderHandleIndex, dx: f64, dy: f64) {
        self._dragging.set(true);

        // Transform dx, dy to bar coordination.
        let barTransform = self.sliderGroup().getLocalTransform();
        let vertex = graphic::applyTransform([dx, dy], &barTransform, true);

        let changed = self._updateInterval(handleIndex, vertex[0]);

        let realtime = self.dataZoomModel().get("realtime").truthy();

        self._updateView(!realtime);

        // Avoid dispatch dataZoom repeatly but range not changed,
        // which cause bad visual effect when progressive enabled.
        if changed && realtime {
            self._dispatchZoomAction(true);
        }
    }

    fn _onDragEnd(&self) {
        self._dragging.set(false);

        if !self._isOverDataInfoTriggerArea.get() {
            // Drag end may occur on draggable bars, where data info should be still shown.
            self._showDataInfo(false);
        }

        // While in realtime mode and stream mode, dispatch action when
        // drag end will cause the whole view rerender, which is unnecessary.
        let realtime = self.dataZoomModel().get("realtime").truthy();
        if !realtime {
            self._dispatchZoomAction(false);
        }
    }

    fn _onClickPanel(&self, e: &ElementEvent) {
        let size = self._size.get();
        let localPoint = self.sliderGroup().tf().transformCoordToLocal(e.offsetX, e.offsetY);

        if localPoint[0] < 0.0 || localPoint[0] > size[0] || localPoint[1] < 0.0 || localPoint[1] > size[1] {
            return;
        }

        let handleEnds = self._handleEnds.get();
        let center = (handleEnds[0] + handleEnds[1]) / 2.0;

        let changed = self._updateInterval(SliderHandleIndex::All, localPoint[0] - center);
        self._updateView(false);
        if changed {
            self._dispatchZoomAction(false);
        }
    }

    fn _onBrushStart(&self, e: &ElementEvent) {
        let x = e.offsetX;
        let y = e.offsetY;
        self._brushStart.set([x, y]);

        self._brushing.set(true);

        self._brushStartTime.set(platform::getTime());
        // this._updateBrushRect(x, y);
    }

    fn _onBrushEnd(&self) {
        if !self._brushing.get() {
            return;
        }

        let brushRect = self._displayables.brushRect.borrow().clone();
        self._brushing.set(false);

        let Some(brushRect) = brushRect else {
            return;
        };

        brushRect.attr(&obj! { ignore: true });

        let [brushX, brushWidth] = ["x", "width"].map(|key| brushRect.shapeValue(key).to_number());

        let brushEndTime = platform::getTime();
        // console.log(brushEndTime - this._brushStartTime);
        if brushEndTime - self._brushStartTime.get() < 200.0 && brushWidth.abs() < 5.0 {
            // Will treat it as a click
            return;
        }

        let viewExtend = self._getViewExtent();
        let percentExtent = [0.0, 100.0];

        let mut handleEnds = [brushX, brushX + brushWidth];
        let [minSpan, maxSpan] = self._minMaxSpan(&self.dataZoomModel(), viewExtend);
        // Restrict range.
        sliderMove(0.0, &mut handleEnds, viewExtend, SliderHandleIndex::Handle(0), minSpan, maxSpan);
        self._handleEnds.set(handleEnds);

        let mut range = [
            linearMap(handleEnds[0], viewExtend, percentExtent, true),
            linearMap(handleEnds[1], viewExtend, percentExtent, true),
        ];
        asc(&mut range);
        self._range.set(Some(range));

        self._updateView(false);

        self._dispatchZoomAction(false);
    }

    fn _onBrush(&self, e: &ElementEvent) {
        if self._brushing.get() {
            // For mobile device, prevent screen slider on the button.
            e.stop();

            self._updateBrushRect(e.offsetX, e.offsetY);
        }
    }

    fn _updateBrushRect(&self, mouseX: f64, mouseY: f64) {
        let displayables = &self._displayables;
        let dataZoomModel = self.dataZoomModel();
        let sliderGroup = self.sliderGroup();
        let brushRect = displayables.brushRect.borrow().clone().unwrap_or_else(|| {
            let brushRect = Path::new(RectShape::default());
            brushRect.silent.set(true);
            brushRect.setStyle(&dataZoomModel.getModel("brushStyle").getItemStyle(&[], None));
            sliderGroup.add(&brushRect);
            brushRect
        });
        displayables.brushRect.replace(Some(brushRect.clone()));

        brushRect.attr(&obj! { ignore: false });

        let brushStart = self._brushStart.get();

        let mut endPoint = sliderGroup.tf().transformCoordToLocal(mouseX, mouseY);
        let startPoint = sliderGroup.tf().transformCoordToLocal(brushStart[0], brushStart[1]);

        let size = self._size.get();

        endPoint[0] = jsMath::max(jsMath::min(size[0], endPoint[0]), 0.0);

        brushRect.setShape(&obj! {
            x: startPoint[0], y: 0,
            width: endPoint[0] - startPoint[0], height: size[1]
        });
    }

    /// This action will be throttled.
    fn _dispatchZoomAction(&self, realtime: bool) {
        self._dispatchRealtime.set(realtime);
        let throttled = self._dispatchZoomActionThrottled.borrow().clone();
        match throttled {
            Some(throttled) => throttled.call(),
            None => self._doDispatchZoomAction(realtime),
        }
    }

    fn _doDispatchZoomAction(&self, realtime: bool) {
        let range = self._range.get().unwrap_or([f64::NAN; 2]);
        let payload = obj! {
            type: "dataZoom",
            from: self.uid.borrow().clone(),
            dataZoomId: self.dataZoomModel().id.clone(),
            animation: if realtime { realtimeAnimationConfig().into() } else { Value::Null },
            start: range[0],
            end: range[1]
        };

        self.api().dispatchAction(payload.into());
    }

    fn _findCoordRect(&self) -> BoundingRect {
        // Find the grid corresponding to the first axis referred by dataZoom.
        let api = self.api();
        let coordSysInfoList = collectReferCoordSysModelInfo(&self.dataZoomModel()).infoList;

        let rect = coordSysInfoList.first().and_then(|info| coordSysOfModel(&api, &info.model)?.getRect());

        rect.unwrap_or_else(|| {
            let width = api.getWidth();
            let height = api.getHeight();
            BoundingRect { x: width * 0.2, y: height * 0.2, width: width * 0.6, height: height * 0.6 }
        })
    }
}

fn formatLabel(dataZoomModel: &ComponentModel, extentIdx: usize, window: &AxisProxyWindow, scale: &Scale) -> Str {
    let labelFormatter = dataZoomModel.get("labelFormatter");

    let labelPrecision = dataZoomModel.get("labelPrecision");
    let labelPrecision = if labelPrecision.is_nullish() || labelPrecision.is("auto") {
        window.valuePrecision
    } else {
        labelPrecision.to_number()
    };

    // Do not display values out of `SCALE_EXTENT_KIND_EFFECTIVE` - generally they are meaningless.
    // For example, `scaleExtent[0]` is often `0`, and negative values are unlikely to be meaningful.
    // That is, "nice" expansion and `SCALE_EXTENT_KIND_MAPPING` expansion are always not display in labels.
    let value = window.value[extentIdx];

    let valueStr: Str = if value.is_nan() {
        Str::default()
    } else if isOrdinalScale(scale) || isTimeScale(scale) {
        scale.getLabel(&ScaleTick::new(jsMath::round(value)))
    } else if labelPrecision.is_finite() {
        roundToString(value, labelPrecision).into()
    } else {
        num_to_string(value).into()
    };

    match &labelFormatter {
        Value::Func(labelFormatter) => (labelFormatter.0)(&[value.into(), valueStr.into()]).to_js_string().into(),
        Value::Str(labelFormatter) => labelFormatter.replacen("{value}", &valueStr, 1).into(),
        _ => valueStr,
    }
}

fn getOtherDim(thisDim: &str) -> Option<&'static str> {
    // FIXME
    // 这个逻辑和getOtherAxis里一致，但是写在这里是否不好
    match thisDim {
        "x" => Some("y"),
        "y" => Some("x"),
        "radius" => Some("angle"),
        "angle" => Some("radius"),
        _ => None,
    }
}

fn getCursor(orient: LayoutOrient) -> &'static str {
    if orient == VERTICAL { "ns-resize" } else { "ew-resize" }
}
