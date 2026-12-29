// Ported from echarts/src/visual/decal.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::core::{Api, StageHandler};
use crate::model::GlobalModel;
use crate::util::decal::createOrUpdatePatternFromDecal;

pub fn decalVisualStageHandler() -> StageHandler {
    StageHandler::overall(decalVisual)
}

fn decalVisual(ecModel: &Rc<GlobalModel>, api: &Api, _: &Value) {
    ecModel.eachSeries(|seriesModel, _| {
        let data = seriesModel.getData();

        if data.hasItemVisual() {
            for idx in 0..data.count() {
                let decal = data.getItemVisual(idx, "decal");
                if decal.truthy() {
                    let pattern = createOrUpdatePatternFromDecal(&decal, api);
                    data.updateItemVisual(idx, "style", |itemStyle| itemStyle.set("decal", pattern));
                }
            }
        }
        let decal = data.getVisual("decal");
        if decal.truthy() {
            let pattern = createOrUpdatePatternFromDecal(&decal, api);
            data.updateVisual("style", |style| style.set("decal", pattern));
        }
    });
}
