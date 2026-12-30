// Ported from echarts/src/component/dataZoom/InsideZoomView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::Value;
use zrender::core::jsMath;

use crate::component::helper::sliderMove::{sliderMove, SliderHandleIndex};
use crate::component::helper::{RoamController, RoamEventParams};
use crate::coord::cartesian::gridOfModel;
use crate::coord::polar::polarOf;
use crate::coord::single::singleOf;
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::layout::LayoutOrient;
use crate::view::{View, ViewHooks};

use super::dataZoomModel;
use super::helper::DataZoomReferCoordSysInfo;
use super::roams;
use super::DataZoomView;

pub struct InsideZoomView {
    state: Rc<InsideZoomViewState>,
}

pub struct InsideZoomViewState {
    base: DataZoomView,

    /// 'throttle' is used in this.dispatchAction, so we save range
    /// to avoid missing some 'pan' info.
    range: RefCell<Option<[f64; 2]>>,
}

impl InsideZoomView {
    #[allow(clippy::new_without_default)]
    pub fn new() -> InsideZoomView {
        InsideZoomView { state: Rc::new(InsideZoomViewState { base: DataZoomView::default(), range: RefCell::new(None) }) }
    }
}

impl ViewHooks for InsideZoomView {
    fn render(&self, _this: &Rc<View>, model: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
        self.state.base.render(model, ecModel, api, payload);

        if dataZoomModel::noTarget(model) {
            self.state._clear();
            return;
        }

        // Hence the `throttle` util ensures to preserve command order,
        // here simply updating range all the time will not cause missing
        // any of the the roam change.
        self.state.range.replace(dataZoomModel::getPercentRange(model));

        // Reset controllers.
        roams::setViewInfoToCoordSysRecord(
            api,
            model,
            DataZoomGetRangeHandlers {
                pan: makeHandler(&self.state, getRangeHandlerPan),
                zoom: makeHandler(&self.state, getRangeHandlerZoom),
                scrollMove: makeHandler(&self.state, getRangeHandlerScrollMove),
            },
        );
    }

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        self.state._clear();
    }
}

impl InsideZoomViewState {
    fn _clear(&self) {
        let api = self.base.api.borrow().as_ref().and_then(Weak::upgrade);
        let dataZoomModel = self.base.dataZoomModel.borrow().clone();
        if let (Some(api), Some(dataZoomModel)) = (api, dataZoomModel) {
            roams::disposeCoordSysRecordIfNeeded(&api, &dataZoomModel);
        }
        self.range.replace(None);
    }
}

/// upstream: `bind(getRangeHandlers.<name>, this)`
fn makeHandler(
    state: &Rc<InsideZoomViewState>,
    handler: fn(
        &InsideZoomViewState,
        &DataZoomReferCoordSysInfo,
        &str,
        &Rc<RoamController>,
        &RoamEventParams,
    ) -> Option<[f64; 2]>,
) -> DataZoomGetRangeHandler {
    let state = Rc::downgrade(state);
    Rc::new(move |coordSysInfo, coordSysMainType, controller, e| {
        let state = state.upgrade()?;
        handler(&state, coordSysInfo, coordSysMainType, controller, e)
    })
}

/// upstream: `getRangeHandlers.zoom`
fn getRangeHandlerZoom(
    this: &InsideZoomViewState,
    coordSysInfo: &DataZoomReferCoordSysInfo,
    coordSysMainType: &str,
    controller: &Rc<RoamController>,
    e: &RoamEventParams,
) -> Option<[f64; 2]> {
    let lastRange = (*this.range.borrow())?;
    let mut range = lastRange;

    // Calculate transform by the first axis.
    let axisModels = coordSysInfo.axisModels.borrow();
    let axisModel = axisModels.first()?;

    let directionInfo =
        getDirectionInfo(coordSysMainType, None, [e.originX, e.originY], axisModel, controller, coordSysInfo)?;
    let percentPoint = (if directionInfo.signal > 0.0 {
        directionInfo.pixelStart + directionInfo.pixelLength - directionInfo.pixel
    } else {
        directionInfo.pixel - directionInfo.pixelStart
    }) / directionInfo.pixelLength
        * (range[1] - range[0])
        + range[0];

    let scale = jsMath::max(1.0 / e.scale, 0.0);
    range[0] = (range[0] - percentPoint) * scale + percentPoint;
    range[1] = (range[1] - percentPoint) * scale + percentPoint;

    // Restrict range.
    let dataZoomModel = this.base.dataZoomModel.borrow().clone()?;
    let minMaxSpan = dataZoomModel::findRepresentativeAxisProxy(&dataZoomModel, None)?.getMinMaxSpan();

    sliderMove(0.0, &mut range, [0.0, 100.0], SliderHandleIndex::Handle(0), minMaxSpan.minSpan, minMaxSpan.maxSpan);

    this.range.replace(Some(range));

    if lastRange[0] != range[0] || lastRange[1] != range[1] {
        return Some(range);
    }
    None
}

/// upstream: `getRangeHandlers.pan`, via `makeMover`
fn getRangeHandlerPan(
    this: &InsideZoomViewState,
    coordSysInfo: &DataZoomReferCoordSysInfo,
    coordSysMainType: &str,
    controller: &Rc<RoamController>,
    e: &RoamEventParams,
) -> Option<[f64; 2]> {
    makeMover(this, coordSysInfo, |range, axisModel| {
        let directionInfo = getDirectionInfo(
            coordSysMainType,
            Some([e.oldX, e.oldY]),
            [e.newX, e.newY],
            axisModel,
            controller,
            coordSysInfo,
        )?;

        Some(directionInfo.signal * (range[1] - range[0]) * directionInfo.pixel / directionInfo.pixelLength)
    })
}

/// upstream: `getRangeHandlers.scrollMove`, via `makeMover`
fn getRangeHandlerScrollMove(
    this: &InsideZoomViewState,
    coordSysInfo: &DataZoomReferCoordSysInfo,
    coordSysMainType: &str,
    controller: &Rc<RoamController>,
    e: &RoamEventParams,
) -> Option<[f64; 2]> {
    makeMover(this, coordSysInfo, |range, axisModel| {
        let directionInfo = getDirectionInfo(
            coordSysMainType,
            Some([0.0, 0.0]),
            [e.scrollDelta, e.scrollDelta],
            axisModel,
            controller,
            coordSysInfo,
        )?;
        Some(directionInfo.signal * (range[1] - range[0]) * e.scrollDelta)
    })
}

fn makeMover(
    this: &InsideZoomViewState,
    coordSysInfo: &DataZoomReferCoordSysInfo,
    getPercentDelta: impl FnOnce([f64; 2], &Rc<ComponentModel>) -> Option<f64>,
) -> Option<[f64; 2]> {
    let lastRange = (*this.range.borrow())?;
    let mut range = lastRange;

    // Calculate transform by the first axis.
    let axisModels = coordSysInfo.axisModels.borrow();
    let axisModel = axisModels.first()?;

    let percentDelta = getPercentDelta(range, axisModel)?;

    sliderMove(percentDelta, &mut range, [0.0, 100.0], SliderHandleIndex::All, None, None);

    this.range.replace(Some(range));

    if lastRange[0] != range[0] || lastRange[1] != range[1] {
        return Some(range);
    }
    None
}

struct DirectionInfo {
    pixel: f64,
    pixelLength: f64,
    pixelStart: f64,
    signal: f64,
}

fn getDirectionInfo(
    coordSysMainType: &str,
    oldPoint: Option<[f64; 2]>,
    newPoint: [f64; 2],
    axisModel: &Rc<ComponentModel>,
    _controller: &Rc<RoamController>,
    coordSysInfo: &DataZoomReferCoordSysInfo,
) -> Option<DirectionInfo> {
    match coordSysMainType {
        "grid" => {
            let axis = axisModel.axis()?;
            let rect = gridOfModel(&coordSysInfo.model)?.getRect();
            let oldPoint = oldPoint.unwrap_or([0.0, 0.0]);

            if &*axis.dim == "x" {
                Some(DirectionInfo {
                    pixel: newPoint[0] - oldPoint[0],
                    pixelLength: rect.width,
                    pixelStart: rect.x,
                    signal: if axis.inverse.get() { 1.0 } else { -1.0 },
                })
            } else {
                // axis.dim === 'y'
                Some(DirectionInfo {
                    pixel: newPoint[1] - oldPoint[1],
                    pixelLength: rect.height,
                    pixelStart: rect.y,
                    signal: if axis.inverse.get() { -1.0 } else { 1.0 },
                })
            }
        }
        "polar" => {
            let axis = axisModel.axis()?;
            let polar = polarOf(&coordSysInfo.model)?;
            let radiusExtent = polar.getRadiusAxis().getExtent();
            let angleExtent = polar.getAngleAxis().getExtent();

            let oldPoint = oldPoint.map_or([0.0, 0.0], |oldPoint| polar.pointToCoord(oldPoint));
            let newPoint = polar.pointToCoord(newPoint);

            if axisModel.mainType == "radiusAxis" {
                Some(DirectionInfo {
                    pixel: newPoint[0] - oldPoint[0],
                    pixelLength: radiusExtent[1] - radiusExtent[0],
                    pixelStart: radiusExtent[0],
                    signal: if axis.inverse.get() { 1.0 } else { -1.0 },
                })
            } else {
                // 'angleAxis'
                Some(DirectionInfo {
                    pixel: newPoint[1] - oldPoint[1],
                    pixelLength: angleExtent[1] - angleExtent[0],
                    pixelStart: angleExtent[0],
                    signal: if axis.inverse.get() { -1.0 } else { 1.0 },
                })
            }
        }
        "singleAxis" => {
            let axis = axisModel.axis()?;
            let rect = singleOf(&coordSysInfo.model)?.getRect();
            let oldPoint = oldPoint.unwrap_or([0.0, 0.0]);

            if axis.orient.get() == LayoutOrient::Horizontal {
                Some(DirectionInfo {
                    pixel: newPoint[0] - oldPoint[0],
                    pixelLength: rect.width,
                    pixelStart: rect.x,
                    signal: if axis.inverse.get() { 1.0 } else { -1.0 },
                })
            } else {
                // 'vertical'
                Some(DirectionInfo {
                    pixel: newPoint[1] - oldPoint[1],
                    pixelLength: rect.height,
                    pixelStart: rect.y,
                    signal: if axis.inverse.get() { -1.0 } else { 1.0 },
                })
            }
        }
        _ => None,
    }
}

/// upstream: the type of `getRangeHandlers`
pub type DataZoomGetRangeHandler =
    Rc<dyn Fn(&DataZoomReferCoordSysInfo, &str, &Rc<RoamController>, &RoamEventParams) -> Option<[f64; 2]>>;

#[derive(Clone)]
pub struct DataZoomGetRangeHandlers {
    pub pan: DataZoomGetRangeHandler,
    pub zoom: DataZoomGetRangeHandler,
    pub scrollMove: DataZoomGetRangeHandler,
}
