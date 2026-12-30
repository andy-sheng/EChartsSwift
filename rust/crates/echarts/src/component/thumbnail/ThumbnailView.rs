// Ported from echarts/src/component/thumbnail/ThumbnailView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str, Value};
use zrender::core::matrix::{self, MatrixArray};
use zrender::core::vector::applyTransform;
use zrender::core::BoundingRect;
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Group, Path};
use zrender::El;

use super::thumbnail_bridge_impl::ThumbnailBridgeRendered;
use super::thumbnail_model::{getTarget, shouldShow};
use crate::component::helper::thumbnailBridge::ThumbnailTargetTransformRawToViewport;
use crate::component::helper::{RoamController, RoamEventParams, RoamOption, RoamOptionTriggerInfo, RoamOptionZInfo};
use crate::coord::view::{
    viewCoordSysCopyOverallMatrix, viewCoordSysCopyTrans, viewCoordSysSetBoundingRect, viewCoordSysSetViewRect,
    View as ViewCoordSys, VIEW_COORD_SYS_TRANS_RAW,
};
use crate::core::{Api, ExtensionAPI};
use crate::model::{ComponentModel, GlobalModel};
use crate::util::graphic::{expandOrShrinkRect, retrieveZInfo, traverseUpdateZ};
use crate::util::layout::{getLayoutRect, getRefContainer};
use crate::view::{View, ViewHooks};

pub struct ThumbnailView;

/// upstream: the members of `ThumbnailView`
#[derive(Default)]
struct ThumbnailViewMembers {
    _api: RefCell<Option<Weak<dyn ExtensionAPI>>>,
    _model: RefCell<Weak<ComponentModel>>,
    _bgRect: RefCell<Option<El>>,
    _windowRect: RefCell<Option<El>>,
    _contentRect: Cell<BoundingRect>,
    _targetGroup: RefCell<Option<El>>,
    _transThisToTarget: Cell<Option<MatrixArray>>,
    _roamController: RefCell<Option<Rc<RoamController>>>,
    _coordSys: RefCell<Option<Rc<ViewCoordSys>>>,
    _bridgeRendered: RefCell<Option<ThumbnailBridgeRendered>>,

    // The version of rendering result.
    // `render`/`updateContent`/`updateWindow` can be called separatedly and the order
    // is not guaranteed. Use version to ensure the consistency.
    _renderVersion: Cell<Option<u32>>,
}

impl ViewHooks for ThumbnailView {
    fn render(
        &self, this: &Rc<View>, thumbnailModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, _: &Value,
    ) {
        let members = this.inner::<ThumbnailViewMembers>();
        members._api.replace(Some(Rc::downgrade(api)));
        members._model.replace(Rc::downgrade(thumbnailModel));
        members._coordSys.borrow_mut().get_or_insert_with(|| ViewCoordSys::new(false, None));

        if members._enabledModel().is_none() {
            _clear(this);
            return;
        }

        members._renderVersion.set(Some(api.getECUpdateCycleVersion()));
        let group = &this.group;

        group.removeAll();

        let itemStyleModel = thumbnailModel.getModel("itemStyle");
        let mut itemStyle = itemStyleModel.getItemStyle(&[], None);
        if itemStyle.at("fill").is_nullish() {
            // tokens.color.neutral00
            itemStyle.set("fill", ecModel.get("backgroundColor").or_falsy("#fff"));
        }

        let refContainer = getRefContainer(thumbnailModel, api);
        let boxRect = getLayoutRect(&thumbnailModel.getBoxLayoutParams(), &refContainer, &Value::Undefined).rect;
        let boxBorderWidth = itemStyle.at("lineWidth").clone().or_falsy(0.0).to_number();
        let mut contentRect = boxRect;
        expandOrShrinkRect(&mut contentRect, [boxBorderWidth / 2.0; 4], true, true, [0.0; 2]);
        members._contentRect.set(contentRect);

        let contentGroup = Group::new();
        group.add(&contentGroup);
        contentGroup.setClipPath(&createRect(&contentRect, Value::Undefined));

        let targetGroup = Group::new();
        contentGroup.add(&targetGroup);
        members._targetGroup.replace(Some(targetGroup));

        // Draw border and background and shadow of thumbnail box.
        let bgRect = createRect(&boxRect, itemStyleModel.getShallow("borderRadius"));
        bgRect.setStyle(&itemStyle);
        bgRect.silent.set(false); // Prevent from hovering on the lower elements.
        bgRect.cursor.replace("grab".into());
        group.add(&bgRect);
        members._bgRect.replace(Some(bgRect));

        let windowStyleModel = thumbnailModel.getModel("windowStyle");
        let windowRect =
            createRect(&BoundingRect::new(0.0, 0.0, 0.0, 0.0), windowStyleModel.getShallow("borderRadius"));
        windowRect.setStyle(&windowStyleModel.getItemStyle(&[], None));
        windowRect.silent.set(false); // Prevent from hovering on the lower elements.
        windowRect.cursor.replace("grab".into());
        contentGroup.add(&windowRect);
        members._windowRect.replace(Some(windowRect));

        members._dealRenderContent();
        members._dealUpdateWindow();

        updateZ(thumbnailModel, this);
    }

    fn remove(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        _clear(this);
    }

    fn dispose(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        _clear(this);
    }
}

/// Can be called asynchronously directly.
/// This method should be idempotent.
pub fn renderContent(this: &Rc<View>, bridgeRendered: ThumbnailBridgeRendered) {
    let members = this.inner::<ThumbnailViewMembers>();
    members._bridgeRendered.replace(Some(bridgeRendered));
    if let Some(model) = members._enabledModel() {
        members._dealRenderContent();
        members._dealUpdateWindow();
        updateZ(&model, this);
    }
}

/// Can be called from action handler directly.
/// This method should be idempotent.
pub fn updateWindow(this: &Rc<View>, targetTrans: ThumbnailTargetTransformRawToViewport, renderVersion: u32) {
    let members = this.inner::<ThumbnailViewMembers>();
    if let Some(bridgeRendered) = &mut *members._bridgeRendered.borrow_mut() {
        if bridgeRendered.renderVersion == renderVersion {
            bridgeRendered.targetTrans = targetTrans;
        }
    }
    if members._enabledModel().is_some() {
        members._dealUpdateWindow();
    }
}

impl ThumbnailViewMembers {
    fn api(&self) -> Option<Api> {
        self._api.borrow().as_ref()?.upgrade()
    }

    /// What the bridge has rendered for this version
    fn presentBridgeRendered(&self) -> Option<ThumbnailBridgeRendered> {
        let bridgeRendered = self._bridgeRendered.borrow().clone();
        bridgeRendered.filter(|bridgeRendered| Some(bridgeRendered.renderVersion) == self._renderVersion.get())
    }

    fn _dealRenderContent(self: &Rc<Self>) {
        let Some(bridgeRendered) = self.presentBridgeRendered() else { return };
        let Some(targetGroup) = self._targetGroup.borrow().clone() else { return };
        let Some(coordSys) = self._coordSys.borrow().clone() else { return };
        let contentRect = self._contentRect.get();

        targetGroup.removeAll();

        let bridgeGroup = &bridgeRendered.group;
        let bridgeRect = bridgeGroup.getBoundingRect();

        targetGroup.add(bridgeGroup);

        if let Some(bgRect) = &*self._bgRect.borrow() {
            bgRect.z2.set(bridgeRendered.z2Range[0] - 10.0);
        }

        viewCoordSysSetBoundingRect(&coordSys, bridgeRect.x, bridgeRect.y, bridgeRect.width, bridgeRect.height);
        // Use `getLayoutRect` is just to find an appropriate rect in thumbnail.
        let viewRect = getLayoutRect(
            &obj! { left: "center", top: "center", aspect: bridgeRect.width / bridgeRect.height },
            &contentRect,
            &Value::Undefined,
        );
        viewCoordSysSetViewRect(&coordSys, viewRect.x, viewRect.y, viewRect.width, viewRect.height);
        bridgeGroup.tfMut().copyTransform(&viewCoordSysCopyTrans(&coordSys, VIEW_COORD_SYS_TRANS_RAW));
        bridgeGroup.dirty();

        if let Some(windowRect) = &*self._windowRect.borrow() {
            windowRect.z2.set(bridgeRendered.z2Range[1] + 10.0);
        }

        self._resetRoamController(&bridgeRendered.roamType);
    }

    fn _dealUpdateWindow(&self) {
        let Some(bridgeRendered) = self.presentBridgeRendered() else { return };
        let Some(coordSys) = self._coordSys.borrow().clone() else { return };
        let Some(windowRect) = self._windowRect.borrow().clone() else { return };
        let Some(api) = self.api() else { return };

        // (Upstream throws an error if a matrix has no inverse.)
        let Some(invTargetTrans) = matrix::invert(&bridgeRendered.targetTrans) else { return };
        let transTargetToThis = matrix::mul(&viewCoordSysCopyOverallMatrix(&coordSys), &invTargetTrans);
        self._transThisToTarget.set(matrix::invert(&transTargetToThis));

        let mut viewportRect =
            bridgeRendered.viewportRect.unwrap_or_else(|| BoundingRect::new(0.0, 0.0, api.getWidth(), api.getHeight()));
        viewportRect.applyTransform(Some(&transTargetToThis));
        windowRect.setShape(&obj! {
            x: viewportRect.x,
            y: viewportRect.y,
            width: viewportRect.width,
            height: viewportRect.height
        });
    }

    fn _resetRoamController(self: &Rc<Self>, roamType: &Value) {
        let Some(api) = self.api() else { return };

        let roamController =
            self._roamController.borrow_mut().get_or_insert_with(|| RoamController::new(&api.getZr())).clone();

        let model = self._enabledModel().filter(|_| roamType.truthy());
        let Some(model) = model else {
            roamController.disable();
            return;
        };

        let weakThis = Rc::downgrade(self);
        let isInSelf = move |_: &zrender::ElementEvent, x: f64, y: f64| {
            weakThis.upgrade().is_some_and(|this| this._contentRect.get().contain(x, y))
        };
        roamController.enable(
            roamType.clone(),
            RoamOption::new(
                RoamOptionZInfo { component: model, z2: None },
                RoamOptionTriggerInfo { roamTrigger: Value::Null, isInSelf: Rc::new(isInSelf), isInClip: None },
                api,
            ),
        );
        roamController.events.off(Some("pan"), None);
        roamController.events.off(Some("zoom"), None);
        let weakThis = Rc::downgrade(self);
        roamController.events.on("pan", move |event| {
            if let Some(this) = weakThis.upgrade() {
                this._onPan(event);
            }
        });
        let weakThis = Rc::downgrade(self);
        roamController.events.on("zoom", move |event| {
            if let Some(this) = weakThis.upgrade() {
                this._onZoom(event);
            }
        });
        // PENDING: Currently roaming animation (when roaming args are changed;
        // e.g., `center` and `zoom` are changed) is not supported in thumbnail.
        // Animation should be able to be interrupted on pan and zoom, and synchronize
        // back to the target. See VIEW_COORD_SYS_ANIMATION.
    }

    fn _onPan(&self, event: &RoamEventParams) {
        let Some(model) = self._enabledModel() else { return };
        let Some(trans) = self._transThisToTarget.get() else { return };
        let oldOffset = applyTransform([event.oldX, event.oldY], &trans);
        let newOffset = applyTransform([event.oldX - event.dx, event.oldY - event.dy], &trans);

        self.dispatchRoam(&model, obj! { dx: newOffset[0] - oldOffset[0], dy: newOffset[1] - oldOffset[1] });
    }

    fn _onZoom(&self, event: &RoamEventParams) {
        let Some(model) = self._enabledModel() else { return };
        let Some(trans) = self._transThisToTarget.get() else { return };
        let offset = applyTransform([event.originX, event.originY], &trans);

        self.dispatchRoam(&model, obj! { zoom: 1.0 / event.scale, originX: offset[0], originY: offset[1] });
    }

    fn dispatchRoam(&self, model: &ComponentModel, params: Object) {
        if let (Some(api), Some(baseMapProvider)) = (self.api(), getTarget(model)) {
            api.dispatchAction(makeRoamPayload(&baseMapProvider, &params).into());
        }
    }

    /// This method is also responsible for check enable in asynchronous situation,
    /// e.g., in event listeners that is supposed to be outdated but not be removed.
    ///
    /// upstream: `_isEnabled`. The model of this view if the thumbnail is enabled.
    fn _enabledModel(&self) -> Option<Rc<ComponentModel>> {
        let thumbnailModel = self._model.borrow().upgrade()?;
        if !shouldShow(&thumbnailModel) {
            return None;
        }
        getTarget(&thumbnailModel).map(|_| thumbnailModel)
    }
}

fn _clear(this: &View) {
    let members = this.inner::<ThumbnailViewMembers>();
    this.group.removeAll();
    members._bridgeRendered.replace(None);
    let roamController = members._roamController.borrow().clone();
    if let Some(roamController) = roamController {
        roamController.disable();
    }
}

fn createRect(rect: &BoundingRect, r: Value) -> El {
    let &BoundingRect { x, y, width, height } = rect;
    Path::new(RectShape { x, y, width, height, r })
}

fn makeRoamPayload(baseMapProvider: &ComponentModel, params: &Object) -> Object {
    let mainType = &baseMapProvider.mainType;
    let type_ = if *mainType == "series" {
        format!("{}Roam", baseMapProvider.subType) // e.g. 'graphRoam'
    } else {
        format!("{mainType}Roam") // e.g., 'geoRoam'
    };
    let mut payload = obj! { type: type_ };
    payload.set(Str::from(format!("{mainType}Id")), baseMapProvider.id.clone());
    payload.extend(params);
    payload
}

fn updateZ(thumbnailModel: &ComponentModel, thumbnailView: &View) {
    let [z, zlevel] = retrieveZInfo(thumbnailModel);
    traverseUpdateZ(&thumbnailView.group, z, zlevel);
}
