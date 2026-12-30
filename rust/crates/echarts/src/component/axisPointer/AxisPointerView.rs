// Ported from echarts/src/component/axisPointer/AxisPointerView.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Value};

use super::globalListener;
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::view::{View, ViewHooks};

pub struct AxisPointerView;

impl ViewHooks for AxisPointerView {
    fn render(
        &self,
        _this: &Rc<View>,
        globalAxisPointerModel: &Rc<ComponentModel>,
        ecModel: &Rc<GlobalModel>,
        api: &Api,
        _payload: &Value,
    ) {
        let globalTooltipModel = ecModel.getComponent("tooltip", None);
        let triggerOn = globalAxisPointerModel
            .get("triggerOn")
            // mousewheel can change view by dataZoom.
            .or_falsy(
                globalTooltipModel
                    .map_or(Value::Undefined, |globalTooltipModel| globalTooltipModel.get("triggerOn"))
                    .or_falsy("mousemove|click|mousewheel"),
            )
            .to_js_string();

        // Register global listener in AxisPointerView to enable
        // AxisPointerView to be independent to Tooltip.
        globalListener::register(
            "axisPointer",
            api,
            Some(Rc::new(move |currTrigger: &str, e, dispatchAction: &Value| {
                // If 'none', it is not controlled by mouse totally.
                if triggerOn != "none" && (currTrigger == "leave" || triggerOn.contains(currTrigger)) {
                    if let Value::Func(dispatchAction) = dispatchAction {
                        (dispatchAction.0)(&[obj! {
                            type: "updateAxisPointer",
                            currTrigger: currTrigger.to_owned(),
                            x: e.map(|e: &zrender::ElementEvent| e.offsetX),
                            y: e.map(|e: &zrender::ElementEvent| e.offsetY)
                        }
                        .into()]);
                    }
                }
            })),
        );
    }

    fn remove(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, api: &Api) {
        globalListener::unregister("axisPointer", api);
    }

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, api: &Api) {
        globalListener::unregister("axisPointer", api);
    }
}
