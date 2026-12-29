// Ported from echarts/src/component/brush/BrushView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Value};

use super::visualEncoding::layoutCovers;
use super::BrushModelProps;
use crate::component::helper::{BrushController, BrushControllerEvent, BrushMountOpt};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::view::{View, ViewHooks};

#[derive(Default)]
pub struct BrushView {
    _brushController: RefCell<Option<Rc<BrushController>>>,
}

impl ViewHooks for BrushView {
    fn init(&self, this: &Rc<View>, _ecModel: &Rc<GlobalModel>, api: &Api) {
        let brushController = BrushController::new(&api.getZr());
        let (view, api): (Weak<View>, _) = (Rc::downgrade(this), Rc::downgrade(api));
        brushController.events.on("brush", move |eventParam: &BrushControllerEvent| {
            let (Some(model), Some(api)) = (view.upgrade().and_then(|view| view.model()), api.upgrade()) else { return };
            _onBrush(&model, &api, eventParam);
        });
        brushController.mount(&BrushMountOpt::default());
        self._brushController.replace(Some(brushController));
    }

    fn render(
        &self, _this: &Rc<View>, brushModel: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        self._updateController(brushModel, api, payload);
    }

    fn updateTransform(
        &self, _this: &Rc<View>, brushModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) -> Option<bool> {
        // PENDING: `updateTransform` is a little tricky, whose layout need
        // to be calculate mandatorily and other stages will not be performed.
        // Take care the correctness of the logic. See #11754 .
        layoutCovers(ecModel);
        self._updateController(brushModel, api, payload);
        Some(false)
    }

    fn updateVisual(
        &self, this: &Rc<View>, brushModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        self.updateTransform(this, brushModel, ecModel, api, payload);
    }

    fn updateView(
        &self, _this: &Rc<View>, brushModel: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        self._updateController(brushModel, api, payload);
    }

    // updateLayout: updateController,

    // updateVisual: updateController,

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        if let Some(brushController) = &*self._brushController.borrow() {
            brushController.dispose();
        }
    }
}

impl BrushView {
    fn _updateController(&self, brushModel: &Rc<ComponentModel>, api: &Api, payload: &Value) {
        // Do not update controller when drawing.
        if payload.get("$from").is(&brushModel.id) {
            return;
        }
        let props = brushModel.inner::<BrushModelProps>();
        let brushTargetManager = props.brushTargetManager.borrow().clone();
        if let (Some(brushController), Some(brushTargetManager)) = (&*self._brushController.borrow(), brushTargetManager) {
            let brushOption = props.brushOption.borrow().clone();
            let areas = props.areas.borrow().clone();
            brushController
                .setPanels(brushTargetManager.makePanelOpts(api, None))
                .enableBrush(Some(&brushOption))
                .updateCovers(&areas);
        }
    }
}

fn _onBrush(model: &Rc<ComponentModel>, api: &Api, eventParam: &BrushControllerEvent) {
    let modelId = &model.id;

    let brushTargetManager = model.inner::<BrushModelProps>().brushTargetManager.borrow().clone();
    let mut areas = eventParam.areas.clone();
    if let Some(brushTargetManager) = brushTargetManager {
        brushTargetManager.setOutputRanges(&mut areas, &model.ecModel());
    }
    let areas: Vec<Value> = areas.into_iter().map(Value::from).collect();

    let dispatch = |type_: &'static str| {
        let mut payload = obj! { type: type_, brushId: modelId.clone(), areas: areas.clone() };
        payload.set("$from", modelId.clone());
        api.dispatchAction(payload.into());
    };
    // Action is not dispatched on drag end, because the drag end
    // emits the same params with the last drag move event, and
    // may have some delay when using touch pad, which makes
    // animation not smooth (when using debounce).
    if !eventParam.isEnd || eventParam.removeOnClick {
        dispatch("brush");
    }
    if eventParam.isEnd {
        dispatch("brushEnd");
    }
}
