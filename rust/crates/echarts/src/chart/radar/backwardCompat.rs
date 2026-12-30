// Ported from echarts/src/chart/radar/backwardCompat.ts — keep in sync with upstream
// Backward compat for radar chart in 2

use jsvalue::{Object, Value};

use crate::util::model::normalizeToArray;

pub fn radarBackwardCompat(option: &mut Object) {
    let polarOptArr = option.at("polar").clone();
    if polarOptArr.truthy() {
        let mut polarNotRadar: Vec<Value> = Vec::new();
        for mut polarOpt in normalizeToArray(&polarOptArr) {
            if polarOpt.get("indicator").truthy() {
                let type_ = polarOpt.get("type").clone();
                if let Some(polarOpt) = polarOpt.object_mut().filter(|opt| type_.truthy() && !opt.at("shape").truthy()) {
                    polarOpt.set("shape", type_);
                }
                let mut radar = normalizeToArray(option.at("radar"));
                radar.push(polarOpt);
                option.set("radar", radar);
            } else {
                polarNotRadar.push(polarOpt);
            }
        }
        option.set("polar", polarNotRadar);
    }
    let Some(series) = option.get_mut("series").and_then(Value::array_mut) else { return };
    for seriesOpt in series {
        let polarIndex = seriesOpt.get("polarIndex").clone();
        if seriesOpt.get("type").is("radar") && polarIndex.truthy() {
            if let Some(seriesOpt) = seriesOpt.object_mut() {
                seriesOpt.set("radarIndex", polarIndex);
            }
        }
    }
}
