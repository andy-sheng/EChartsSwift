// Ported from echarts/src/component/dataZoom/dataZoomAction.ts — keep in sync with upstream

use jsvalue::Object;

use crate::core::{registerAction, ActionInfo};

use super::dataZoomModel;
use super::helper::findEffectedDataZooms;

pub fn installDataZoomAction() {
    registerAction(ActionInfo::new("dataZoom", |payload, ecModel, _api| {
        let effectedModels = findEffectedDataZooms(ecModel, payload);

        for dataZoomModel in effectedModels {
            let mut opt = Object::new();
            opt.set("start", payload.get("start").clone());
            opt.set("end", payload.get("end").clone());
            opt.set("startValue", payload.get("startValue").clone());
            opt.set("endValue", payload.get("endValue").clone());
            dataZoomModel::setRawRange(&dataZoomModel, &opt);
        }

        None
    }));
}
