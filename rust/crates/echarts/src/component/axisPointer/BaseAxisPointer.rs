// Ported from echarts/src/component/axisPointer/BaseAxisPointer.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Value};
use zrender::graphic::shape::{CircleShape, LineShape, RectShape, SectorShape};
use zrender::graphic::{Group, Path, ZRText};
use zrender::El;

use super::modelHelper as axisPointerModelHelper;
use super::AxisPointer;
use crate::animation::basicTransition;
use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt};
use crate::coord::Axis;
use crate::core::{Api, ExtensionAPI};
use crate::model::{ComponentModel, Model};
use crate::util::graphic::createIcon;
use crate::util::throttle::{self as throttleUtil, ThrottleType, ThrottledFunction};

/// upstream: `inner` on the elements
#[derive(Default)]
struct ElStore {
    lastProp: RefCell<Option<Object>>,
    labelEl: RefCell<Option<El>>,
    pointerEl: RefCell<Option<El>>,
}

/// The differences of the sub-classes, like `CartesianAxisPointer`.
#[allow(unused_variables)]
pub trait BaseAxisPointerHooks {
    /// add {pointer, label, graphicKey} to elOption
    fn makeElOption(
        &self,
        elOption: &mut Object,
        value: &Value,
        axisModel: &Rc<ComponentModel>,
        axisPointerModel: &Model,
        api: &Api,
    ) {
        // Should be implemented by sub-class.
    }

    /// In px, arbitrary value. Do not set too small,
    /// no animation is ok for most cases.
    fn animationThreshold(&self, axis: &Axis) -> f64 {
        15.0
    }

    /// Whether the sub-class supports `handle`. (upstream checks whether the sub-class
    /// implements `updateHandleTransform` instead.)
    fn supportsHandle(&self) -> bool {
        false
    }

    /// Should be implemenented by sub-class if support `handle`.
    ///
    /// @return {x, y, rotation}
    fn getHandleTransform(
        &self,
        value: &Value,
        axisModel: &Rc<ComponentModel>,
        axisPointerModel: &Model,
    ) -> Object {
        Object::new()
    }

    /// Should be implemenented by sub-class if support `handle`.
    ///
    /// @return {x, y, rotation, cursorPoint, tooltipOption}
    fn updateHandleTransform(
        &self,
        transform: Object,
        delta: [f64; 2],
        axisModel: &Rc<ComponentModel>,
        axisPointerModel: &Model,
    ) -> Object {
        transform
    }

    /// Implemented by sub-class if necessary. (Not called by the base class of upstream either.)
    fn doClear(&self) {}
}

/// Base axis pointer class in 2D.
pub struct BaseAxisPointer {
    pub hooks: Box<dyn BaseAxisPointerHooks>,
    /// The pointer knows itself for its bound and throttled methods.
    this: RefCell<Weak<BaseAxisPointer>>,

    _group: RefCell<Option<El>>,

    _lastGraphicKey: RefCell<Value>,

    _handle: RefCell<Option<El>>,

    _dragging: Cell<bool>,

    _lastValue: RefCell<Value>,

    _lastStatus: RefCell<Value>,

    _payloadInfo: RefCell<Option<Object>>,

    /// If have transition animation
    _moveAnimation: Cell<bool>,

    _axisModel: RefCell<Option<Rc<ComponentModel>>>,
    _axisPointerModel: RefCell<Option<Model>>,
    _api: RefCell<Option<Weak<dyn ExtensionAPI>>>,

    /// The throttled `_doDispatchAxisPointer` that `throttleUtil::createOrUpdate` manages.
    _doDispatchAxisPointerThrottled: RefCell<Option<Rc<ThrottledFunction>>>,
}

impl BaseAxisPointer {
    pub fn new(hooks: Box<dyn BaseAxisPointerHooks>) -> Rc<BaseAxisPointer> {
        let pointer = Rc::new(BaseAxisPointer {
            hooks,
            this: RefCell::new(Weak::new()),
            _group: RefCell::default(),
            _lastGraphicKey: RefCell::default(),
            _handle: RefCell::default(),
            _dragging: Cell::new(false),
            _lastValue: RefCell::default(),
            _lastStatus: RefCell::default(),
            _payloadInfo: RefCell::default(),
            _moveAnimation: Cell::new(false),
            _axisModel: RefCell::default(),
            _axisPointerModel: RefCell::default(),
            _api: RefCell::default(),
            _doDispatchAxisPointerThrottled: RefCell::default(),
        });
        pointer.this.replace(Rc::downgrade(&pointer));
        pointer
    }

    /// @protected
    fn determineAnimation(&self, axisModel: &Rc<ComponentModel>, axisPointerModel: &Model) -> bool {
        let animation = axisPointerModel.get("animation");
        let Some(axis) = axisModel.axis() else { return false };
        let isCategoryAxis = axis.type_ == "category";
        let useSnap = axisPointerModel.get("snap").truthy();

        // Value axis without snap always do not snap.
        if !useSnap && !isCategoryAxis {
            return false;
        }

        if animation.is("auto") || animation.is_nullish() {
            let animationThreshold = self.hooks.animationThreshold(&axis);
            if isCategoryAxis && calcBandWidth(&axis, CalculateBandWidthOpt::default()).w > animationThreshold {
                return true;
            }

            // It is important to auto animation when snap used. Consider if there is
            // a dataZoom, animation will be disabled when too many points exist, while
            // it will be enabled for better visual effect when little points exist.
            if useSnap {
                let seriesDataCount = axisPointerModelHelper::getAxisInfo(axisModel)
                    .and_then(|axisInfo| axisInfo.seriesDataCount.get())
                    .unwrap_or(f64::NAN);
                let axisExtent = axis.getExtent();
                // Approximate band width
                return (axisExtent[0] - axisExtent[1]).abs() / seriesDataCount > animationThreshold;
            }

            return false;
        }

        animation.as_bool() == Some(true)
    }

    /// @protected
    fn createPointerEl(
        &self,
        group: &El,
        elOption: &Object,
        _axisModel: &Rc<ComponentModel>,
        _axisPointerModel: &Model,
    ) {
        let pointerOption = elOption.at("pointer");
        if pointerOption.truthy() {
            let pointerEl = match pointerOption.get("type").as_str() {
                Some("Line") => Path::new(LineShape::default()),
                Some("Rect") => Path::new(RectShape::default()),
                Some("Circle") => Path::new(CircleShape::default()),
                Some("Sector") => Path::new(SectorShape::default()),
                _ => return,
            };
            if let Some(path) = pointerEl.asPath() {
                path.subPixelOptimize.set(pointerOption.get("subPixelOptimize").truthy());
            }
            if let Some(shape) = pointerOption.get("shape").as_object() {
                pointerEl.setShape(shape);
            }
            if let Some(style) = pointerOption.get("style").as_object() {
                pointerEl.setStyle(style);
            }
            group.inner::<ElStore>().pointerEl.replace(Some(pointerEl.clone()));
            group.add(&pointerEl);
        }
    }

    /// @protected
    fn createLabelEl(
        &self,
        group: &El,
        elOption: &Object,
        _axisModel: &Rc<ComponentModel>,
        axisPointerModel: &Model,
    ) {
        if let Some(labelOption) = elOption.at("label").as_object() {
            let labelEl = ZRText::new(Object::new());
            labelEl.attr(labelOption);

            group.inner::<ElStore>().labelEl.replace(Some(labelEl.clone()));
            group.add(&labelEl);
            updateLabelShowHide(&labelEl, axisPointerModel);
        }
    }

    /// @protected
    fn updatePointerEl(&self, group: &El, elOption: &Object, updateProps_: &dyn Fn(&El, &Object)) {
        let pointerEl = group.inner::<ElStore>().pointerEl.borrow().clone();
        let pointerOption = elOption.at("pointer");
        if let Some(pointerEl) = pointerEl {
            if pointerOption.truthy() {
                pointerEl.setStyle(pointerOption.get("style").as_object().unwrap_or(&Object::new()));
                updateProps_(&pointerEl, &obj! { shape: pointerOption.get("shape").clone() });
            }
        }
    }

    /// @protected
    fn updateLabelEl(
        &self,
        group: &El,
        elOption: &Object,
        updateProps_: &dyn Fn(&El, &Object),
        axisPointerModel: &Model,
    ) {
        let labelEl = group.inner::<ElStore>().labelEl.borrow().clone();
        if let Some(labelEl) = labelEl {
            let labelOption = elOption.at("label");
            labelEl.setStyle(labelOption.get("style").as_object().unwrap_or(&Object::new()));
            updateProps_(
                &labelEl,
                &obj! {
                    // Consider text length change in vertical axis, animation should
                    // be used on shape, otherwise the effect will be weird.
                    // TODOTODO
                    // shape: elOption.label.shape,
                    x: labelOption.get("x").clone(),
                    y: labelOption.get("y").clone()
                },
            );

            updateLabelShowHide(&labelEl, axisPointerModel);
        }
    }

    /// @private
    fn _renderHandle(&self, value: &Value) {
        if self._dragging.get() || !self.hooks.supportsHandle() {
            return;
        }

        let axisPointerModel = self._axisPointerModel.borrow().clone().expect("`render` set it");
        let Some(api) = self._api.borrow().as_ref().and_then(Weak::upgrade) else { return };
        let zr = api.getZr();
        let handleModel = axisPointerModel.getModel("handle");

        let status = axisPointerModel.get("status");
        if !handleModel.get("show").truthy() || !status.truthy() || status.is("hide") {
            if let Some(handle) = self._handle.take() {
                zr.remove(&handle);
            }
            return;
        }

        let mut isInit = false;
        if self._handle.borrow().is_none() {
            isInit = true;
            let this = self.this.borrow().clone();
            let handle = createIcon(
                &handleModel.get("icon").to_js_string(),
                &obj! {
                    cursor: "move",
                    draggable: true
                },
                None,
            );
            let Some(handle) = handle else { return };
            // upstream `onmousemove` stops the raw event, which only concerns a browser:
            // "For mobile device, prevent screen slider on the button."
            handle.events.on("mousedown", {
                let this = this.clone();
                move |_| {
                    if let Some(this) = this.upgrade() {
                        this._onHandleDragMove(0.0, 0.0);
                    }
                }
            });
            handle.onDrift.replace(Some(Rc::new({
                let this = this.clone();
                move |_el, dx, dy| {
                    if let Some(this) = this.upgrade() {
                        this._onHandleDragMove(dx, dy);
                    }
                }
            })));
            handle.events.on("dragend", {
                let this = this.clone();
                move |_| {
                    if let Some(this) = this.upgrade() {
                        this._onHandleDragEnd();
                    }
                }
            });
            zr.add(&handle);
            self._handle.replace(Some(handle));
        }
        let handle = self._handle.borrow().clone().expect("created above");

        updateMandatoryProps(Some(&handle), &axisPointerModel, false);

        // update style
        handle.setStyle(&handleModel.getItemStyle(
            &[],
            Some(&[
                "color", "borderColor", "borderWidth", "opacity",
                "shadowColor", "shadowBlur", "shadowOffsetX", "shadowOffsetY",
            ]),
        ));

        // update position
        let handleSize = handleModel.get("size");
        let handleSize: [f64; 2] = match handleSize.as_array() {
            Some(list) => [list.first().map_or(0.0, Value::to_number), list.get(1).map_or(0.0, Value::to_number)],
            None => [handleSize.to_number(), handleSize.to_number()],
        };
        handle.setProp("scaleX", (handleSize[0] / 2.0).into());
        handle.setProp("scaleY", (handleSize[1] / 2.0).into());

        let updated = throttleUtil::createOrUpdate(
            self._doDispatchAxisPointerThrottled.borrow().as_ref(),
            {
                let this = self.this.borrow().clone();
                Rc::new(move || {
                    if let Some(this) = this.upgrade() {
                        this._doDispatchAxisPointer();
                    }
                })
            },
            Some(handleModel.get("throttle").or_falsy(0.0).to_number()),
            ThrottleType::FixRate,
        );
        self._doDispatchAxisPointerThrottled.replace(updated);

        self._moveHandleToValue(value, isInit);
    }

    fn _moveHandleToValue(&self, value: &Value, isInit: bool) {
        let axisModel = self._axisModel.borrow().clone().expect("`render` set it");
        let axisPointerModel = self._axisPointerModel.borrow().clone().expect("`render` set it");
        if let Some(handle) = self._handle.borrow().clone() {
            updateProps(
                &axisPointerModel,
                !isInit && self._moveAnimation.get(),
                &handle,
                &getHandleTransProps(&self.hooks.getHandleTransform(value, &axisModel, &axisPointerModel)),
            );
        }
    }

    fn _onHandleDragMove(&self, dx: f64, dy: f64) {
        let Some(handle) = self._handle.borrow().clone() else {
            return;
        };

        self._dragging.set(true);

        // Persistent for throttle.
        let axisModel = self._axisModel.borrow().clone().expect("`render` set it");
        let axisPointerModel = self._axisPointerModel.borrow().clone().expect("`render` set it");
        let trans = self.hooks.updateHandleTransform(
            getHandleTransProps(&obj! {
                x: handle.getProp("x"),
                y: handle.getProp("y"),
                rotation: handle.getProp("rotation")
            }),
            [dx, dy],
            &axisModel,
            &axisPointerModel,
        );
        self._payloadInfo.replace(Some(trans.clone()));

        handle.stopAnimation(None, false);
        handle.attr(&getHandleTransProps(&trans));
        handle.inner::<ElStore>().lastProp.replace(None);

        // (The call goes through the throttling of `createOrUpdate`.)
        let throttled = self._doDispatchAxisPointerThrottled.borrow().clone();
        match throttled {
            Some(throttled) => throttled.call(),
            None => self._doDispatchAxisPointer(),
        }
    }

    /// Throttled method.
    fn _doDispatchAxisPointer(&self) {
        if self._handle.borrow().is_none() {
            return;
        }

        let Some(payloadInfo) = self._payloadInfo.borrow().clone() else { return };
        let axisModel = self._axisModel.borrow().clone().expect("`render` set it");
        let Some(api) = self._api.borrow().as_ref().and_then(Weak::upgrade) else { return };
        let Some(axis) = axisModel.axis() else { return };
        api.dispatchAction(
            obj! {
                type: "updateAxisPointer",
                x: payloadInfo.at("cursorPoint").at(0).clone(),
                y: payloadInfo.at("cursorPoint").at(1).clone(),
                tooltipOption: payloadInfo.at("tooltipOption").clone(),
                axesInfo: vec![Value::from(obj! {
                    axisDim: axis.dim.clone(),
                    axisIndex: axisModel.componentIndex
                })]
            }
            .into(),
        );
    }

    fn _onHandleDragEnd(&self) {
        self._dragging.set(false);
        if self._handle.borrow().is_none() {
            return;
        }

        let value = self._axisPointerModel.borrow().clone().expect("`render` set it").get("value");
        // Consider snap or categroy axis, handle may be not consistent with
        // axisPointer. So move handle to align the exact value position when
        // drag ended.
        self._moveHandleToValue(&value, false);

        // For the effect: tooltip will be shown when finger holding on handle
        // button, and will be hidden after finger left handle button.
        if let Some(api) = self._api.borrow().as_ref().and_then(Weak::upgrade) {
            api.dispatchAction(obj! { type: "hideTip" }.into());
        }
    }

    /// @private
    fn clear(&self, api: &Api) {
        self._lastValue.replace(Value::Null);
        self._lastStatus.replace(Value::Null);

        let zr = api.getZr();
        let group = self._group.borrow().clone();
        let handle = self._handle.borrow().clone();
        if let Some(group) = group {
            self._lastGraphicKey.replace(Value::Null);
            zr.remove(&group);
            if let Some(handle) = handle {
                zr.remove(&handle);
            }
            self._group.replace(None);
            self._handle.replace(None);
            self._payloadInfo.replace(None);
        }

        throttleUtil::clear(self._doDispatchAxisPointerThrottled.take().as_ref());
    }

    pub fn buildLabel(&self, xy: [f64; 2], wh: [f64; 2], xDimIndex: usize) -> Object {
        obj! {
            x: xy[xDimIndex],
            y: xy[1 - xDimIndex],
            width: wh[xDimIndex],
            height: wh[1 - xDimIndex]
        }
    }
}

impl AxisPointer for BaseAxisPointer {
    /// @implement
    fn render(&self, axisModel: &Rc<ComponentModel>, axisPointerModel: &Model, api: &Api, forceRender: bool) {
        let value = axisPointerModel.get("value");
        let status = axisPointerModel.get("status");

        // Bind them to `this`, not in closure, otherwise they will not
        // be replaced when user calling setOption in not merge mode.
        self._axisModel.replace(Some(axisModel.clone()));
        self._axisPointerModel.replace(Some(axisPointerModel.clone()));
        self._api.replace(Some(Rc::downgrade(api)));

        // Optimize: `render` will be called repeatedly during mouse move.
        // So it is power consuming if performing `render` each time,
        // especially on mobile device.
        if !forceRender && *self._lastValue.borrow() == value && *self._lastStatus.borrow() == status {
            return;
        }
        self._lastValue.replace(value.clone());
        self._lastStatus.replace(status.clone());

        let group = self._group.borrow().clone();
        let handle = self._handle.borrow().clone();

        if !status.truthy() || status.is("hide") {
            // Do not clear here, for animation better.
            if let Some(group) = &group {
                group.hide();
            }
            if let Some(handle) = &handle {
                handle.hide();
            }
            return;
        }
        if let Some(group) = &group {
            group.show();
        }
        if let Some(handle) = &handle {
            handle.show();
        }

        // Otherwise status is 'show'
        let mut elOption = Object::new();
        self.hooks.makeElOption(&mut elOption, &value, axisModel, axisPointerModel, api);

        // Enable change axis pointer type.
        let graphicKey = elOption.at("graphicKey").clone();
        if graphicKey != *self._lastGraphicKey.borrow() {
            self.clear(api);
        }
        self._lastGraphicKey.replace(graphicKey);

        let moveAnimation = self.determineAnimation(axisModel, axisPointerModel);
        self._moveAnimation.set(moveAnimation);

        let group = match group {
            None => {
                let group = Group::new();
                self._group.replace(Some(group.clone()));
                self.createPointerEl(&group, &elOption, axisModel, axisPointerModel);
                self.createLabelEl(&group, &elOption, axisModel, axisPointerModel);
                api.getZr().add(&group);
                group
            }
            Some(group) => {
                let doUpdateProps =
                    |el: &El, props: &Object| updateProps(axisPointerModel, moveAnimation, el, props);
                self.updatePointerEl(&group, &elOption, &doUpdateProps);
                self.updateLabelEl(&group, &elOption, &doUpdateProps, axisPointerModel);
                group
            }
        };

        updateMandatoryProps(Some(&group), axisPointerModel, true);

        self._renderHandle(&value);
    }

    /// @implement
    fn remove(&self, api: &Api) {
        self.clear(api);
    }

    /// @implement
    fn dispose(&self, api: &Api) {
        self.clear(api);
    }
}

fn updateProps(animationModel: &Model, moveAnimation: bool, el: &El, props: &Object) {
    // Animation optimize.
    let store = el.inner::<ElStore>();
    let lastProp = store.lastProp.borrow().clone();
    if !propsEqual(&lastProp.map(Value::from).unwrap_or_default(), &props.clone().into()) {
        store.lastProp.replace(Some(props.clone()));
        if moveAnimation {
            // Ignore animation property (the model provides `animationDurationUpdate` and `animationEasingUpdate`)
            basicTransition::updateProps(el, props, animationModel, basicTransition::AnimateOrSetPropsOption::default());
        } else {
            el.stopAnimation(None, false);
            el.attr(props);
        }
    }
}

fn propsEqual(lastProps: &Value, newProps: &Value) -> bool {
    if let (Some(lastProps), Some(newProps)) = (lastProps.as_object(), newProps.as_object()) {
        newProps.iter().all(|(key, item)| propsEqual(lastProps.at(key), item))
    } else {
        lastProps == newProps
    }
}

fn updateLabelShowHide(labelEl: &El, axisPointerModel: &Model) {
    if axisPointerModel.get(["label", "show"]).truthy() {
        labelEl.show();
    } else {
        labelEl.hide();
    }
}

fn getHandleTransProps(trans: &Object) -> Object {
    obj! {
        x: trans.at("x").clone().or_falsy(0.0),
        y: trans.at("y").clone().or_falsy(0.0),
        rotation: trans.at("rotation").clone().or_falsy(0.0)
    }
}

fn updateMandatoryProps(group: Option<&El>, axisPointerModel: &Model, silent: bool) {
    let z = axisPointerModel.get("z");
    let zlevel = axisPointerModel.get("zlevel");

    if let Some(group) = group {
        group.traverse(&mut |el| {
            if !el.isGroup() {
                if !z.is_nullish() {
                    el.z.set(z.to_number());
                }
                if !zlevel.is_nullish() {
                    el.zlevel.set(zlevel.to_number());
                }
                el.silent.set(silent);
            }
            false
        });
    }
}
