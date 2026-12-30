// Ported from echarts/src/component/visualMap/preprocessor.ts — keep in sync with upstream

use jsvalue::{Object, Value};

pub fn visualMapPreprocessor(option: &mut Object) {
    let visualMap = option.get_mut("visualMap");
    let Some(visualMap) = visualMap else { return };

    // upstream wraps a single visualMap object into an array; here single
    // objects are edited in place, which is the same for the steps below.
    let eachOpt = |opt: &mut Value| {
        let Some(opt) = opt.object_mut() else { return };

        // rename splitList to pieces
        if opt.contains_key("splitList") && !opt.contains_key("pieces") {
            let splitList = opt.remove("splitList");
            opt.set("pieces", splitList);
        }

        if let Some(pieces) = opt.get_mut("pieces").and_then(Value::array_mut) {
            for piece in pieces {
                if let Some(piece) = piece.object_mut() {
                    if piece.contains_key("start") && !piece.contains_key("min") {
                        let start = piece.at("start").clone();
                        piece.set("min", start);
                    }
                    if piece.contains_key("end") && !piece.contains_key("max") {
                        let end = piece.at("end").clone();
                        piece.set("max", end);
                    }
                }
            }
        }

        // TODO: the `__DEV__` seriesTargets validation warnings are not ported.
    };

    if let Some(list) = visualMap.array_mut() {
        for opt in list {
            eachOpt(opt);
        }
    } else {
        eachOpt(visualMap);
    }
}
